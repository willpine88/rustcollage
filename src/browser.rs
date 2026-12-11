use crate::geometry::{Rect, cell_rect, cover_fit, export_size, js_round, quarter_turn};
use crate::policy::{MediaKind, js_whitespace, layout_caption, video_format};
use crate::print::with_print_density;
use js_sys::{Array, Promise, Uint8Array};
use std::rc::Rc;
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, Blob, BlobPropertyBag, CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement,
    HtmlImageElement, HtmlVideoElement, MediaRecorder, Url,
};

#[wasm_bindgen(module = "/src/browser.js")]
extern "C" {
    #[wasm_bindgen(js_name = saveDesktopExport)]
    pub fn save_desktop_export(blob: &Blob, extension: &str) -> Promise;
    fn abortable(promise: Promise, signal: &AbortSignal) -> Promise;
    #[wasm_bindgen(js_name = mediaReady)]
    fn media_ready(media: &HtmlElement, url: &str, name: &str, signal: &AbortSignal) -> Promise;
    fn graphemes(word: &str) -> Array;
    #[wasm_bindgen(js_name = englishNumber)]
    pub fn english_number(value: f64) -> String;
    fn png(canvas: &HtmlCanvasElement) -> Promise;
    fn timeout(milliseconds: u32) -> AbortSignal;
    #[wasm_bindgen(js_name = anySignal)]
    fn any_signal(a: &AbortSignal, b: &AbortSignal) -> AbortSignal;
    #[wasm_bindgen(js_name = browserAudio)]
    fn browser_audio() -> JsValue;
    #[wasm_bindgen(js_name = prepareAudio)]
    fn prepare_audio(audio: &JsValue, videos: &Array, signal: &AbortSignal) -> Promise;
    #[wasm_bindgen(js_name = closeAudio)]
    fn close_audio(audio: &JsValue);
    #[wasm_bindgen(js_name = closeMix)]
    fn close_mix(mix: &JsValue);
    #[wasm_bindgen(js_name = startClips)]
    fn start_clips(videos: &Array, signal: &AbortSignal) -> Promise;
    #[wasm_bindgen(js_name = canRecord)]
    fn can_record(canvas: &HtmlCanvasElement) -> bool;
    #[wasm_bindgen(js_name = recordCanvas)]
    fn record_canvas(
        canvas: &HtmlCanvasElement,
        mix: &JsValue,
        mime: &str,
        duration: f64,
        draw: &js_sys::Function,
        signal: &AbortSignal,
    ) -> Promise;
}

pub const FILTERS: [(&str, &str); 6] = [
    ("Original", "none"),
    ("Black & white", "grayscale(1)"),
    ("Sepia", "sepia(.8)"),
    ("Warm", "sepia(.32) saturate(1.35)"),
    ("Cool", "hue-rotate(16deg) saturate(.8)"),
    ("Vivid", "saturate(1.65) contrast(1.1)"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub kind: MediaKind,
    pub url: Rc<MediaUrl>,
    pub name: String,
    pub zoom: f64,
    pub pan: (f64, f64),
    pub filter: usize,
    pub rotation: u32,
    pub flipped: bool,
}

impl Tile {
    pub fn new(kind: MediaKind, url: String, name: String) -> Self {
        Self {
            kind,
            url: Rc::new(MediaUrl(url)),
            name,
            zoom: 1.,
            pan: (0., 0.),
            filter: 0,
            rotation: 0,
            flipped: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct MediaUrl(String);

impl MediaUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_blob(&self) -> bool {
        self.0.starts_with("blob:")
    }
}

impl Drop for MediaUrl {
    fn drop(&mut self) {
        if self.is_blob() {
            let _ = Url::revoke_object_url(&self.0);
        }
    }
}

pub struct Design {
    pub cells: Vec<Rect>,
    pub tiles: Vec<Option<Tile>>,
    pub size: (f64, f64),
    pub print: bool,
    pub gap: f64,
    pub radius: f64,
    pub color: String,
    pub caption: String,
    pub caption_color: String,
    pub caption_size: f64,
}

pub fn error_message(error: JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .unwrap_or_else(|| "Could not export the collage.".into())
}

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

fn is_timeout(error: &JsValue) -> bool {
    js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .as_deref()
        == Some("TimeoutError")
}

struct Media {
    node: HtmlElement,
    url: Rc<MediaUrl>,
}

struct AudioMix(JsValue);

impl Drop for AudioMix {
    fn drop(&mut self) {
        close_mix(&self.0);
    }
}

impl Media {
    fn new(tile: &Tile) -> Result<Self, JsValue> {
        let node = if tile.kind == MediaKind::Image {
            HtmlImageElement::new()?.unchecked_into()
        } else {
            let video: HtmlVideoElement = document().create_element("video")?.unchecked_into();
            video.set_preload("auto");
            video.set_muted(true);
            video.set_attribute("playsinline", "")?;
            video.unchecked_into()
        };
        Ok(Self {
            node,
            url: Rc::clone(&tile.url),
        })
    }

    fn ready(&self, name: &str, signal: &AbortSignal) -> Promise {
        media_ready(&self.node, self.url.as_str(), name, signal)
    }

    fn video(&self) -> Option<&HtmlVideoElement> {
        self.node.dyn_ref()
    }

    fn size(&self) -> (f64, f64) {
        if let Some(video) = self.video() {
            (video.video_width().into(), video.video_height().into())
        } else {
            let image: &HtmlImageElement = self.node.unchecked_ref();
            (image.natural_width().into(), image.natural_height().into())
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        release_media(&self.node);
    }
}

pub fn release_media(node: &HtmlElement) {
    let video = node.dyn_ref::<HtmlVideoElement>();
    if let Some(video) = video {
        let _ = video.pause();
    }
    let _ = node.remove_attribute("src");
    if let Some(video) = video {
        video.load();
    }
}

pub async fn validate_media(tile: &Tile) -> bool {
    let Ok(probe) = Media::new(tile) else {
        return false;
    };
    let signal = timeout(12000);
    if JsFuture::from(probe.ready(&tile.name, &signal))
        .await
        .is_err()
    {
        return false;
    }
    if let Some(image) = probe.node.dyn_ref::<HtmlImageElement>() {
        return JsFuture::from(abortable(image.decode(), &signal))
            .await
            .is_ok();
    }
    true
}

pub fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

pub fn context(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    canvas
        .get_context("2d")?
        .and_then(|ctx| ctx.dyn_into().ok())
        .ok_or_else(|| error("This browser does not support canvas."))
}

pub fn paint_caption(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    color: &str,
    size: f64,
    w: f64,
    h: f64,
) -> f64 {
    if text.trim_matches(js_whitespace).is_empty() {
        return h;
    }
    let font = |size| format!("800 {size}px system-ui, sans-serif");
    let factor = w.min(h) / 1000.;
    let caption = layout_caption(
        text,
        size * 10.,
        w * 0.9 / factor,
        |line, font_size| {
            ctx.set_font(&font(font_size));
            ctx.measure_text(line).map_or(0., |metrics| metrics.width())
        },
        |word| {
            graphemes(word)
                .iter()
                .filter_map(|s| s.as_string())
                .collect()
        },
    );
    let row = caption.line_height * factor;
    let bottom = h - 50. * factor;
    ctx.save();
    ctx.set_text_align("center");
    ctx.set_text_baseline("bottom");
    ctx.set_font(&font(caption.size * factor));
    ctx.set_shadow_color("#000c");
    ctx.set_shadow_blur(16. * factor);
    ctx.set_fill_style_str(color);
    for (index, line) in caption.lines.iter().enumerate() {
        let _ = ctx.fill_text(
            line,
            w / 2.,
            bottom - (caption.lines.len() - 1 - index) as f64 * row,
        );
    }
    ctx.restore();
    bottom - row * caption.lines.len() as f64
}

struct Canvas {
    node: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
}

impl Canvas {
    fn new(w: f64, h: f64) -> Result<Self, JsValue> {
        let node: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
        node.set_width(w as u32);
        node.set_height(h as u32);
        let ctx = context(&node)?;
        Ok(Self { node, ctx })
    }
}

fn draw_tile(
    ctx: &CanvasRenderingContext2d,
    source: &Media,
    tile: &Tile,
    bounds: Rect,
    radius: f64,
) -> Result<(), JsValue> {
    let (mut w, mut h) = source.size();
    if w == 0.
        || h == 0.
        || source
            .video()
            .is_some_and(|video| video.seeking() || video.ready_state() < 2)
    {
        return Ok(());
    }
    let turned = quarter_turn(tile.rotation.into());
    if turned {
        std::mem::swap(&mut w, &mut h);
    }
    let fit = cover_fit((w, h), (bounds.w, bounds.h), tile.zoom, tile.pan);
    ctx.save();
    let result = (|| {
        ctx.begin_path();
        ctx.round_rect_with_f64(bounds.x, bounds.y, bounds.w, bounds.h, radius)?;
        ctx.clip();
        ctx.fill_rect(bounds.x, bounds.y, bounds.w, bounds.h);
        ctx.set_filter(FILTERS[tile.filter].1);
        ctx.translate(bounds.x + fit.x + fit.w / 2., bounds.y + fit.y + fit.h / 2.)?;
        ctx.scale(if tile.flipped { -1. } else { 1. }, 1.)?;
        ctx.rotate(f64::from(tile.rotation).to_radians())?;
        let (dw, dh) = if turned {
            (fit.h, fit.w)
        } else {
            (fit.w, fit.h)
        };
        if let Some(video) = source.video() {
            ctx.draw_image_with_html_video_element_and_dw_and_dh(video, -dw / 2., -dh / 2., dw, dh)
        } else {
            ctx.draw_image_with_html_image_element_and_dw_and_dh(
                source.node.unchecked_ref(),
                -dw / 2.,
                -dh / 2.,
                dw,
                dh,
            )
        }
    })();
    ctx.restore();
    result
}

pub async fn export(
    design: Design,
    cancel: AbortSignal,
    progress: impl Fn(f64) + 'static,
) -> Result<(Blob, &'static str), JsValue> {
    let deadline = timeout(55000);
    let signal = any_signal(&cancel, &deadline);
    let has_video = design
        .tiles
        .iter()
        .flatten()
        .any(|tile| tile.kind == MediaKind::Video);
    let audio = if has_video {
        browser_audio()
    } else {
        JsValue::NULL
    };
    let result = export_inner(design, signal, &audio, progress).await;
    close_audio(&audio);
    result.map_err(|err| {
        if cancel.aborted() {
            cancel.reason()
        } else if deadline.aborted() || is_timeout(&err) {
            error("Export timed out. Try again or use a shorter video.")
        } else {
            err
        }
    })
}

async fn export_inner(
    design: Design,
    signal: AbortSignal,
    audio: &JsValue,
    progress: impl Fn(f64) + 'static,
) -> Result<(Blob, &'static str), JsValue> {
    let media: Vec<_> = design
        .tiles
        .iter()
        .map(|tile| tile.as_ref().map(Media::new).transpose())
        .collect::<Result<_, _>>()?;
    let videos: Array = media
        .iter()
        .flatten()
        .filter_map(Media::video)
        .map(JsValue::from)
        .collect();
    let has_video = videos.length() > 0;
    let (w, h) = export_size(design.size.0, design.size.1, has_video, design.print);
    let scale = w.min(h) / 100.;
    let output = Canvas::new(w, h)?;
    let layer = if has_video {
        Some(Canvas::new(w, h)?)
    } else {
        None
    };
    let overlay = if has_video && !design.caption.trim_matches(js_whitespace).is_empty() {
        let overlay = Canvas::new(w, h)?;
        paint_caption(
            &overlay.ctx,
            &design.caption,
            &design.caption_color,
            design.caption_size,
            w,
            h,
        );
        Some(overlay)
    } else {
        None
    };
    let base_ctx = &layer.as_ref().unwrap_or(&output).ctx;
    base_ctx.set_fill_style_str(&design.color);
    base_ctx.fill_rect(0., 0., w, h);

    let ready: Array = media
        .iter()
        .zip(&design.tiles)
        .filter_map(|(source, tile)| {
            let (source, tile) = (source.as_ref()?, tile.as_ref()?);
            Some(JsValue::from(source.ready(&tile.name, &signal)))
        })
        .collect();
    JsFuture::from(Promise::all(&ready)).await?;
    let output_node = output.node.clone();
    let draw = move || {
        let base_ctx = &layer.as_ref().unwrap_or(&output).ctx;
        for ((cell, source), tile) in design.cells.iter().zip(&media).zip(&design.tiles) {
            if let (Some(source), Some(tile)) = (source, tile) {
                draw_tile(
                    base_ctx,
                    source,
                    tile,
                    cell_rect(*cell, w, h, design.gap * scale),
                    design.radius * scale,
                )?;
            }
        }
        if let Some(layer) = &layer {
            output
                .ctx
                .draw_image_with_html_canvas_element(&layer.node, 0., 0.)?;
        }
        if let Some(overlay) = &overlay {
            output
                .ctx
                .draw_image_with_html_canvas_element(&overlay.node, 0., 0.)?;
        } else if !design.caption.is_empty() {
            paint_caption(
                &output.ctx,
                &design.caption,
                &design.caption_color,
                design.caption_size,
                w,
                h,
            );
        }
        Ok::<_, JsValue>(())
    };
    draw()?;
    if !has_video {
        let mut blob: Blob = JsFuture::from(abortable(png(&output_node), &signal))
            .await?
            .dyn_into()
            .map_err(|_| error("Could not create a PNG image."))?;
        if design.print {
            let raw = JsFuture::from(abortable(blob.array_buffer(), &signal)).await?;
            let tagged = with_print_density(&Uint8Array::new(&raw).to_vec()).map_err(error)?;
            let chunks = Array::of1(&Uint8Array::from(tagged.as_slice()));
            let properties = BlobPropertyBag::new();
            properties.set_type("image/png");
            blob = Blob::new_with_u8_array_sequence_and_options(&chunks, &properties)?;
        }
        return Ok((blob, "png"));
    }
    if !can_record(&output_node) {
        return Err(error("Use a newer browser to export video."));
    }
    let duration = videos
        .iter()
        .map(|video| video.unchecked_into::<HtmlVideoElement>().duration())
        .fold(0., f64::max)
        .min(30.);
    let mix = AudioMix(if audio.is_null() {
        JsValue::NULL
    } else {
        JsFuture::from(prepare_audio(audio, &videos, &signal)).await?
    });
    let (mime, extension) = video_format(!mix.0.is_null(), MediaRecorder::is_type_supported)
        .ok_or_else(|| error("This browser does not support a compatible video export format."))?;
    JsFuture::from(start_clips(&videos, &any_signal(&signal, &timeout(8000)))).await?;
    draw()?;
    let draw_at = Closure::wrap(Box::new(move |elapsed: f64| -> Result<bool, JsValue> {
        draw()?;
        progress((elapsed / duration).min(0.99));
        Ok(elapsed >= duration)
    }) as Box<dyn FnMut(f64) -> Result<bool, JsValue>>);
    let blob: Blob = JsFuture::from(record_canvas(
        &output_node,
        &mix.0,
        &mime,
        duration,
        draw_at.as_ref().unchecked_ref(),
        &signal,
    ))
    .await?
    .unchecked_into();
    if blob.size() == 0. {
        return Err(error("The exported video is empty."));
    }
    Ok((blob, extension))
}

pub fn paint_preview(
    canvas: &HtmlCanvasElement,
    (w, h): (f64, f64),
    text: &str,
    color: &str,
    size: f64,
) -> f64 {
    let dpr = web_sys::window().unwrap().device_pixel_ratio();
    canvas.set_width(js_round(w * dpr) as u32);
    canvas.set_height(js_round(h * dpr) as u32);
    if let Ok(ctx) = context(canvas) {
        let _ = ctx.scale(dpr, dpr);
        if !text.trim_matches(js_whitespace).is_empty() {
            return paint_caption(&ctx, text, color, size, w, h) - w.min(h) / 100.;
        }
    }
    f64::INFINITY
}
