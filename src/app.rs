use crate::{
    browser::{self, Design, FILTERS, MediaUrl, Tile},
    geometry::{
        self, LAYOUT_NAMES, RATIOS, Rect, cell_rect, clamp_pan, cover_fit, js_round, quarter_turn,
    },
    policy::{MediaKind, media_kind},
    print::{PRESETS, PRINT_DPI, print_pixels},
};
use js_sys::{Array, Date};
use std::rc::Rc;
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, File, HtmlAnchorElement, HtmlCanvasElement, HtmlDialogElement, HtmlElement,
    HtmlImageElement, HtmlInputElement, HtmlSelectElement, HtmlVideoElement, ResizeObserver,
    ResizeObserverEntry, Url,
};
use yew::prelude::*;

const COLORS: [&str; 6] = [
    "#ffffff", "#131b31", "#dde6ff", "#eee0ff", "#f6dce8", "#ffe6cf",
];
const SAMPLES: [&str; 4] = [
    "Yosemite Valley",
    "Desert sun",
    "Seaside sunset",
    "Snowy mountains",
];
const TABS: [(&str, &str); 3] = [
    ("Layout", "grid"),
    ("Design", "style"),
    ("Edit tile", "media"),
];
const FEEDBACK: &str = "https://app.devin.ai/sessions/b69756d9fbb44613ad7db76967c9297a";

type BoardObserver = (ResizeObserver, Closure<dyn FnMut(Array)>);

#[derive(Default)]
struct PreviewCell {
    source: Option<(String, (f64, f64))>,
    bad_url: Option<String>,
    gesture: Option<Gesture>,
    skip_click: bool,
}

struct Gesture {
    points: Vec<(i32, f64, f64)>,
    base_zoom: f64,
    base_pan: (f64, f64),
    center: (f64, f64),
    span: f64,
    moved: bool,
}

impl Gesture {
    fn current(&self) -> ((f64, f64), f64) {
        let (_, x, y) = self.points[0];
        if let Some(&(_, bx, by)) = self.points.get(1) {
            (
                ((x + bx) / 2., (y + by) / 2.),
                (bx - x).hypot(by - y).max(1.),
            )
        } else {
            ((x, y), 0.)
        }
    }

    fn rebase(&mut self, tile: &Tile) {
        (self.center, self.span) = self.current();
        self.base_zoom = tile.zoom;
        self.base_pan = tile.pan;
    }
}

pub enum RangeValue {
    Gap,
    Radius,
    CaptionSize,
    Zoom(usize),
}
pub enum ColorValue {
    Background,
    Text,
}

pub enum Msg {
    Resize((f64, f64)),
    CaptionTop(f64),
    Layout(usize),
    Ratio(usize),
    Print(bool),
    Unit(usize),
    Preset(usize),
    Portrait(bool),
    Tab(usize),
    Range(RangeValue, f64),
    Color(ColorValue, String),
    Caption(String),
    Add(usize),
    AddFiles(Vec<File>, bool),
    Imported(Vec<(usize, Tile)>, bool, bool, String),
    Select(usize),
    SelectKeyboard(usize),
    Rotate(usize),
    Flip(usize),
    Swap(usize, usize),
    Filter(usize, usize),
    Remove(usize),
    Loaded(usize, String, (f64, f64)),
    Failed(usize, String),
    Begin(usize, PointerEvent),
    Move(usize, PointerEvent),
    End(usize, PointerEvent),
    Wheel(usize, WheelEvent),
    Playing,
    Muted,
    Sample(bool),
    SampleConfirm,
    SampleDismiss,
    Download,
    Progress(f64),
    Downloaded(bool, bool, String),
    Cancel,
}

pub struct App {
    layout: usize,
    cells: Vec<Rect>,
    ratio: usize,
    print: bool,
    unit: usize,
    presets: [usize; 2],
    portrait: bool,
    tab: usize,
    tiles: Vec<Option<Tile>>,
    selected: Option<usize>,
    gap: f64,
    radius: f64,
    color: String,
    caption: String,
    caption_color: String,
    caption_size: f64,
    controller: Option<AbortController>,
    progress: f64,
    status: String,
    failed: bool,
    importing: bool,
    edited: bool,
    pending_sample: bool,
    playing: bool,
    muted: bool,
    caption_top: f64,
    size: (f64, f64),
    previews: Vec<PreviewCell>,
    blob_previews: Vec<(HtmlElement, Rc<MediaUrl>)>,
    target: usize,
    observer: Option<BoardObserver>,
    board: NodeRef,
    canvas: NodeRef,
    single: NodeRef,
    batch: NodeRef,
    dialog: NodeRef,
}

#[derive(Properties, PartialEq)]
pub struct AppProps {
    pub desktop_sample_video: Option<web_sys::Blob>,
}

impl App {
    fn visible(&self) -> &[Option<Tile>] {
        &self.tiles[..self.cells.len()]
    }
    fn has_video(&self) -> bool {
        self.visible()
            .iter()
            .flatten()
            .any(|t| t.kind == MediaKind::Video)
    }
    fn busy(&self) -> bool {
        self.importing || self.controller.is_some()
    }
    fn scale(&self) -> f64 {
        self.size.0.min(self.size.1) / 100.
    }
    fn preset_label(w: f64, h: f64) -> String {
        format!(
            "{} × {}",
            browser::english_number(w),
            browser::english_number(h)
        )
    }
    fn aspect(&self) -> (String, f64, f64) {
        if self.print {
            let p = PRESETS[self.unit][self.presets[self.unit]];
            let (w, h) = print_pixels(p.0, p.1, self.unit == 0, self.portrait);
            let label = p.2.map(str::to_owned).unwrap_or_else(|| {
                format!(
                    "{} {}",
                    Self::preset_label(p.0, p.1),
                    ["cm", "in"][self.unit]
                )
            });
            (label, w, h)
        } else {
            let (name, w, h) = RATIOS[self.ratio];
            (name.into(), w, h)
        }
    }

    fn select(&mut self, i: usize) {
        self.selected = Some(i);
        self.tab = 2;
    }

    fn set_tile(&mut self, i: usize, value: Option<Tile>) {
        self.tiles[i] = value;
        self.edited = true;
    }

    fn edit_tile(&mut self, i: usize, edit: impl FnOnce(&mut Tile)) {
        self.edited = true;
        if let Some(tile) = &mut self.tiles[i] {
            edit(tile);
        }
    }

    fn sample(&mut self, video: bool, desktop_video: Option<&web_sys::Blob>) {
        for i in 0..self.tiles.len() {
            let tile = if i >= self.cells.len() {
                None
            } else if video && i + 1 == self.cells.len() {
                Some(Tile::new(
                    MediaKind::Video,
                    desktop_video
                        .and_then(|blob| Url::create_object_url_with_blob(blob).ok())
                        .unwrap_or_else(|| "/samples/motion.mp4".into()),
                    "Moving shoreline".into(),
                ))
            } else {
                Some(Tile::new(
                    MediaKind::Image,
                    format!("/samples/scene-{}.jpg", i % 4 + 1),
                    SAMPLES[i % 4].into(),
                ))
            };
            self.set_tile(i, tile);
        }
        self.selected = None;
        self.tab = 0;
        self.playing = true;
        self.muted = true;
        self.edited = false;
        self.status.clear();
    }

    fn bounds(&self, i: usize) -> Rect {
        cell_rect(
            self.cells[i],
            self.size.0,
            self.size.1,
            self.gap * self.scale(),
        )
    }

    fn source(&self, i: usize, tile: &Tile) -> Option<(f64, f64)> {
        let (url, size) = self.previews[i].source.as_ref()?;
        (url == tile.url.as_str() && size.0 != 0. && size.1 != 0.).then_some(
            if quarter_turn(tile.rotation.into()) {
                (size.1, size.0)
            } else {
                *size
            },
        )
    }

    fn patch_pan(&mut self, i: usize, event: &PointerEvent) -> bool {
        let Some(tile) = self.tiles[i].as_ref() else {
            return false;
        };
        let Some(source) = self.source(i, tile) else {
            return false;
        };
        let bounds = self.bounds(i);
        let Some(g) = &mut self.previews[i].gesture else {
            return false;
        };
        let Some(point) = g
            .points
            .iter_mut()
            .find(|point| point.0 == event.pointer_id())
        else {
            return false;
        };
        *point = point_from(event);
        let ((x, y), span) = g.current();
        let (dx, dy) = (x - g.center.0, y - g.center.1);
        if !g.moved && dx.hypot(dy) < 3. {
            return false;
        }
        let select = !g.moved;
        g.moved = true;
        let zoom = (if g.span != 0. {
            g.base_zoom * span / g.span
        } else {
            g.base_zoom
        })
        .clamp(1., 4.);
        let frame = cover_fit(source, (bounds.w, bounds.h), zoom, (0., 0.));
        let (mx, my) = ((frame.w - bounds.w) / 2., (frame.h - bounds.h) / 2.);
        let (x, y) = g.base_pan;
        let pan = (
            if mx > 0. { clamp_pan(x + dx / mx) } else { x },
            if my > 0. { clamp_pan(y + dy / my) } else { y },
        );
        if select {
            self.select(i);
        }
        self.edit_tile(i, |tile| {
            tile.zoom = zoom;
            tile.pan = pan;
        });
        true
    }

    fn import(&mut self, ctx: &Context<Self>, files: Vec<File>, batch: bool) -> bool {
        if files.is_empty() || self.busy() {
            return false;
        }
        let slots: Vec<_> = if batch {
            self.visible()
                .iter()
                .enumerate()
                .filter_map(|(i, tile)| tile.is_none().then_some(i))
                .collect()
        } else {
            vec![self.target]
        };
        if slots.is_empty() {
            return false;
        }
        self.importing = true;
        self.failed = false;
        self.status = "Checking files…".into();
        let link = ctx.link().clone();
        spawn_local(async move {
            let mut used = Vec::new();
            let mut errors = Vec::new();
            let count = files.len();
            let mut remaining = 0;
            for (i, file) in files.into_iter().enumerate() {
                if used.len() == slots.len() {
                    remaining = count - i;
                    break;
                }
                let name = file.name();
                let Some(kind) = media_kind(&file.type_(), &name) else {
                    errors.push(format!("Not a photo or video: {name}"));
                    continue;
                };
                if let Ok(url) = Url::create_object_url_with_blob(&file) {
                    let tile = Tile::new(kind, url, name.clone());
                    if browser::validate_media(&tile).await {
                        used.push((slots[used.len()], tile));
                        continue;
                    }
                }
                errors.push(format!("Could not read file: {name}"));
            }
            let failed = !errors.is_empty();
            if remaining > 0 {
                errors.push(format!(
                    "Not enough empty tiles for {remaining} more {}.",
                    if remaining == 1 { "file" } else { "files" }
                ));
            }
            link.send_message(Msg::Imported(used, batch, failed, errors.join(" · ")));
        });
        true
    }

    fn download(&mut self, ctx: &Context<Self>) -> bool {
        if self.busy() || self.visible().iter().all(Option::is_none) {
            return false;
        }
        let Ok(controller) = AbortController::new() else {
            return false;
        };
        let signal = controller.signal();
        self.controller = Some(controller);
        self.progress = 0.;
        self.failed = false;
        self.status.clear();
        let (_, w, h) = self.aspect();
        let design = Design {
            cells: self.cells.clone(),
            tiles: self.visible().to_vec(),
            size: (w, h),
            print: self.print,
            gap: self.gap,
            radius: self.radius,
            color: self.color.clone(),
            caption: self.caption.clone(),
            caption_color: self.caption_color.clone(),
            caption_size: self.caption_size,
        };
        let print = self.print;
        let link = ctx.link().clone();
        spawn_local(async move {
            let reporter = link.clone();
            let result: Result<_, wasm_bindgen::JsValue> = async {
                let (blob, extension) = browser::export(design, signal.clone(), move |value| {
                    reporter.send_message(Msg::Progress(value))
                })
                .await?;
                if JsFuture::from(browser::save_desktop_export(&blob, extension))
                    .await?
                    .as_bool()
                    == Some(true)
                {
                    return Ok(extension);
                }
                let url = Url::create_object_url_with_blob(&blob)?;
                let doc = browser::document();
                let anchor: HtmlAnchorElement = doc.create_element("a")?.unchecked_into();
                anchor.set_href(&url);
                anchor.set_download(&format!("collage-studio-{}.{extension}", Date::now()));
                doc.body().unwrap().append_child(&anchor)?;
                anchor.click();
                anchor.remove();
                let cleanup = Closure::once_into_js(move || {
                    let _ = Url::revoke_object_url(&url);
                });
                let _ = web_sys::window()
                    .unwrap()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(
                        cleanup.unchecked_ref(),
                        60000,
                    );
                Ok(extension)
            }
            .await;
            let message = match result {
                Ok("png") if print => format!("Exported PNG · {w} × {h} px · {PRINT_DPI} DPI."),
                Ok(extension) => format!(
                    "Exported {}. Check your downloads.",
                    extension.to_ascii_uppercase()
                ),
                Err(_) if signal.aborted() => "Export canceled.".into(),
                Err(ref error) => browser::error_message(error.clone()),
            };
            link.send_message(Msg::Downloaded(result.is_err(), signal.aborted(), message));
        });
        true
    }

    fn preview_element(i: usize) -> Option<HtmlElement> {
        browser::document()
            .get_element_by_id(&format!("tile-media-{i}"))
            .and_then(|node| node.dyn_into().ok())
    }

    fn sync_blob_previews(&mut self) {
        for (node, _) in &self.blob_previews {
            if !node.is_connected() {
                browser::release_media(node);
            }
        }
        self.blob_previews = self
            .visible()
            .iter()
            .enumerate()
            .filter_map(|(i, tile)| {
                let url = &tile.as_ref()?.url;
                if url.is_blob() {
                    Some((Self::preview_element(i)?, Rc::clone(url)))
                } else {
                    None
                }
            })
            .collect();
    }

    fn playback(&self) {
        for (i, tile) in self.visible().iter().enumerate() {
            if tile.as_ref().is_none_or(|t| t.kind != MediaKind::Video) {
                continue;
            }
            let Some(video) =
                Self::preview_element(i).and_then(|node| node.dyn_into::<HtmlVideoElement>().ok())
            else {
                continue;
            };
            video.set_muted(self.muted);
            if self.playing && self.controller.is_none() {
                if video.paused()
                    && let Ok(promise) = video.play()
                {
                    spawn_local(async move {
                        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                    });
                }
            } else if !video.paused() {
                let _ = video.pause();
            }
        }
    }
}

impl Component for App {
    type Message = Msg;
    type Properties = AppProps;

    fn create(_: &Context<Self>) -> Self {
        Self {
            layout: 2,
            cells: geometry::layout(2),
            ratio: 0,
            print: false,
            unit: 0,
            presets: [1, 1],
            portrait: true,
            tab: 0,
            tiles: vec![None; 9],
            selected: None,
            gap: 2.,
            radius: 1.8,
            color: COLORS[0].into(),
            caption: String::new(),
            caption_color: "#ffffff".into(),
            caption_size: 8.,
            controller: None,
            progress: 0.,
            status: String::new(),
            failed: false,
            importing: false,
            edited: false,
            pending_sample: false,
            playing: true,
            muted: true,
            caption_top: f64::INFINITY,
            size: (0., 0.),
            previews: (0..9).map(|_| PreviewCell::default()).collect(),
            blob_previews: Vec::new(),
            target: 0,
            observer: None,
            board: NodeRef::default(),
            canvas: NodeRef::default(),
            single: NodeRef::default(),
            batch: NodeRef::default(),
            dialog: NodeRef::default(),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Msg) -> bool {
        match msg {
            Msg::Resize(size) => {
                if self.size == size {
                    return false;
                }
                self.size = size;
            }
            Msg::CaptionTop(top) => {
                if self.caption_top == top {
                    return false;
                }
                self.caption_top = top;
            }
            Msg::Layout(i) => {
                self.layout = i;
                self.cells = geometry::layout(i);
                if self.selected.is_some_and(|i| i >= self.cells.len()) {
                    self.selected = None;
                }
            }
            Msg::Ratio(i) => {
                self.ratio = i;
                self.status.clear();
            }
            Msg::Print(print) => {
                self.print = print;
                self.status.clear();
            }
            Msg::Unit(i) => {
                self.unit = i;
                self.status.clear();
            }
            Msg::Preset(i) => {
                self.presets[self.unit] = i;
                self.status.clear();
            }
            Msg::Portrait(portrait) => {
                self.portrait = portrait;
                self.status.clear();
            }
            Msg::Tab(i) => self.tab = i,
            Msg::Range(key, value) => match key {
                RangeValue::Gap => self.gap = value,
                RangeValue::Radius => self.radius = value,
                RangeValue::CaptionSize => self.caption_size = value,
                RangeValue::Zoom(i) => self.edit_tile(i, |t| t.zoom = value),
            },
            Msg::Color(key, value) => match key {
                ColorValue::Background => self.color = value,
                ColorValue::Text => self.caption_color = value,
            },
            Msg::Caption(value) => self.caption = value,
            Msg::Add(i) => {
                self.target = i;
                if let Some(input) = self.single.cast::<HtmlInputElement>() {
                    input.click();
                }
                return false;
            }
            Msg::AddFiles(files, batch) => return self.import(ctx, files, batch),
            Msg::Imported(tiles, batch, failed, status) => {
                if !batch && let Some((i, _)) = tiles.first() {
                    self.select(*i);
                }
                for (i, tile) in tiles {
                    self.set_tile(i, Some(tile));
                }
                self.importing = false;
                self.failed = failed;
                self.status = status;
            }
            Msg::Select(i) => {
                if self.previews[i].skip_click {
                    self.previews[i].skip_click = false;
                    return false;
                }
                self.select(i);
            }
            Msg::SelectKeyboard(i) => self.select(i),
            Msg::Rotate(i) => self.edit_tile(i, |t| t.rotation = (t.rotation + 90) % 360),
            Msg::Flip(i) => self.edit_tile(i, |t| t.flipped = !t.flipped),
            Msg::Swap(i, target) => {
                self.tiles.swap(i, target);
                self.previews.swap(i, target);
                self.selected = Some(target);
                self.edited = true;
            }
            Msg::Filter(i, filter) => self.edit_tile(i, |t| t.filter = filter),
            Msg::Remove(i) => {
                self.set_tile(i, None);
                self.selected = None;
                self.status.clear();
            }
            Msg::Loaded(i, url, size) => self.previews[i].source = Some((url, size)),
            Msg::Failed(i, url) => self.previews[i].bad_url = Some(url),
            Msg::Begin(i, event) => {
                let Some(tile) = &self.tiles[i] else {
                    return false;
                };
                if event.button() != 0
                    || (event.pointer_type() == "touch" && self.selected != Some(i))
                {
                    return false;
                }
                let view = &mut self.previews[i];
                if view.gesture.is_none() {
                    view.skip_click = false;
                }
                let g = view.gesture.get_or_insert_with(|| Gesture {
                    points: Vec::new(),
                    base_zoom: tile.zoom,
                    base_pan: tile.pan,
                    center: (0., 0.),
                    span: 0.,
                    moved: false,
                });
                g.points.push(point_from(&event));
                g.rebase(tile);
                g.moved |= g.points.len() > 1;
                return false;
            }
            Msg::Move(i, event) => return self.patch_pan(i, &event),
            Msg::End(i, event) => {
                let view = &mut self.previews[i];
                if let (Some(g), Some(tile)) = (&mut view.gesture, &self.tiles[i])
                    && let Some(point) = g
                        .points
                        .iter()
                        .position(|point| point.0 == event.pointer_id())
                {
                    g.points.remove(point);
                    if g.points.is_empty() {
                        view.skip_click = g.moved;
                        view.gesture = None;
                    } else {
                        g.rebase(tile);
                    }
                }
                return false;
            }
            Msg::Wheel(i, event) => {
                if self.selected != Some(i) || self.tiles[i].is_none() {
                    return false;
                }
                let delta = event.delta_y();
                let direction = if delta == 0. { 0. } else { delta.signum() };
                self.edit_tile(i, |tile| {
                    tile.zoom = (tile.zoom - direction * 0.12).clamp(1., 4.)
                });
            }
            Msg::Playing | Msg::Muted => {
                if matches!(msg, Msg::Playing) {
                    self.playing = !self.playing;
                } else {
                    self.muted = !self.muted;
                }
                self.playback();
            }
            Msg::Sample(video) => {
                if self.edited {
                    self.pending_sample = video;
                    if let Some(dialog) = self.dialog.cast::<HtmlDialogElement>() {
                        let _ = dialog.show_modal();
                    }
                    return false;
                }
                self.sample(video, ctx.props().desktop_sample_video.as_ref());
            }
            Msg::SampleConfirm | Msg::SampleDismiss => {
                if let Some(dialog) = self.dialog.cast::<HtmlDialogElement>() {
                    dialog.close();
                }
                if matches!(msg, Msg::SampleConfirm) {
                    self.sample(
                        self.pending_sample,
                        ctx.props().desktop_sample_video.as_ref(),
                    );
                } else {
                    return false;
                }
            }
            Msg::Download => return self.download(ctx),
            Msg::Progress(progress) => self.progress = progress,
            Msg::Downloaded(failed, canceled, message) => {
                self.controller = None;
                self.failed = failed && !canceled;
                self.status = message;
            }
            Msg::Cancel => {
                if let Some(controller) = &self.controller {
                    controller.abort();
                }
                return false;
            }
        }
        true
    }

    fn rendered(&mut self, ctx: &Context<Self>, first: bool) {
        self.sync_blob_previews();
        if first && let Some(board) = self.board.cast::<HtmlElement>() {
            let link = ctx.link().clone();
            let callback = Closure::new(move |entries: Array| {
                if let Some(entry) = entries.get(0).dyn_ref::<ResizeObserverEntry>() {
                    let bounds = entry.content_rect();
                    link.send_message(Msg::Resize((bounds.width(), bounds.height())));
                }
            });
            if let Ok(observer) = ResizeObserver::new(callback.as_ref().unchecked_ref()) {
                observer.observe(&board);
                self.observer = Some((observer, callback));
            }
        }
        if self.size.0 > 0.
            && self.size.1 > 0.
            && let Some(canvas) = self.canvas.cast::<HtmlCanvasElement>()
        {
            let top = browser::paint_preview(
                &canvas,
                self.size,
                &self.caption,
                &self.caption_color,
                self.caption_size,
            );
            if self.caption_top != top {
                ctx.link().send_message(Msg::CaptionTop(top));
            }
        }
        self.playback();
    }

    fn destroy(&mut self, _: &Context<Self>) {
        if let Some((observer, _)) = &self.observer {
            observer.disconnect();
        }
        for (node, _) in &self.blob_previews {
            browser::release_media(node);
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        self.view_app(ctx)
    }
}

fn point_from(event: &PointerEvent) -> (i32, f64, f64) {
    (
        event.pointer_id(),
        event.client_x().into(),
        event.client_y().into(),
    )
}

fn input_value(event: &InputEvent) -> HtmlInputElement {
    event.target_unchecked_into()
}

fn px_style(rect: Rect, radius: f64) -> String {
    format!(
        "left:{}px;top:{}px;width:{}px;height:{}px;border-radius:{radius}px",
        rect.x, rect.y, rect.w, rect.h
    )
}

fn icon(name: &str, size: u8) -> Html {
    let path = match name {
        "grid" => "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
        "plus" => "M12 5v14M5 12h14",
        "download" => "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
        "photo" => "M3 4h18v16H3z M3 16l6-6 5 5 3-3 4 4 M15 8h.01",
        "video" => "M4 5h16v14H4z M10 9l5 3-5 3z",
        "style" => "m4 17 12-12 3 3L7 20H4z M12 9l3 3 M5 5v4 M3 7h4 M19 14v5 M16.5 16.5h5",
        "media" => "M4 6h16v13H4z M8 3h8 M8 15l3-3 2 2 2-2 3 3",
        "arrow" => "M6 18 18 6M8 6h10v10",
        "shield" => "m12 3 7 3v5c0 5-4 8-7 10-3-2-7-5-7-10V6z m-3 8 2 2 4-4",
        "cursor" => "m5 3 14 9-7 1-3 7z",
        "play" => "M8 5l12 7-12 7z",
        "pause" => "M9 5v14m6-14v14",
        "sound" => "M3 9h4l5-4v14l-5-4H3z M16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14",
        "muted" => "M3 9h4l5-4v14l-5-4H3z m13 1 5 5m0-5-5 5",
        "print" => "M6 8V3h12v5 M6 17H3V8h18v9h-3 M6 14h12v7H6z M17 11h1",
        _ => "",
    };
    html! { <svg width={size.to_string()} height={size.to_string()} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={path}/></svg> }
}

fn field(name: impl Into<AttrValue>, setting: Option<String>, contents: Html) -> Html {
    html! { <div class="field"><div class="field-title">{name.into()}{setting.map(|s| html! { <span>{s}</span> }).unwrap_or_default()}</div>{contents}</div> }
}

fn range(
    ctx: &Context<App>,
    name: &'static str,
    value: f64,
    (min, max, step): (f64, f64, f64),
    key: impl Fn() -> RangeValue + 'static,
) -> Html {
    html! { <input type="range" aria-label={name} value={value.to_string()} min={min.to_string()} max={max.to_string()} step={step.to_string()}
    oninput={ctx.link().callback(move |event: InputEvent| Msg::Range(key(), input_value(&event).value_as_number()))}/> }
}

fn add_files(ctx: &Context<App>, batch: bool) -> Callback<Event> {
    ctx.link().callback(move |event: Event| {
        let input: HtmlInputElement = event.target_unchecked_into();
        let files = input
            .files()
            .map(|files| (0..files.length()).filter_map(|i| files.get(i)).collect())
            .unwrap_or_default();
        input.set_value("");
        Msg::AddFiles(files, batch)
    })
}

impl App {
    fn view_tile(&self, ctx: &Context<Self>, i: usize) -> Html {
        let bounds = self.bounds(i);
        let style = px_style(bounds, self.radius * self.scale());
        let Some(tile) = self.tiles[i].as_ref() else {
            return html! { <button key={i} type="button" class="cell empty" {style} onclick={ctx.link().callback(move |_| Msg::Add(i))}
                aria-label={format!("Add a photo or video to tile {}", i + 1)}>
                <span class="add-icon">{icon("plus", 20)}</span><span>{"Add file"}</span><small>{format!("{:02}", i + 1)}</small>
            </button> };
        };
        let selected = self.selected == Some(i);
        let crop = self.source(i, tile).map(|source| {
            let fit = cover_fit(source, (bounds.w, bounds.h), tile.zoom, tile.pan);
            let (w, h) = if quarter_turn(tile.rotation.into()) { (fit.h, fit.w) } else { (fit.w, fit.h) };
            format!("left:{}px;top:{}px;width:{w}px;height:{h}px;transform:translate(-50%, -50%) scaleX({}) rotate({}deg);filter:{}",
                fit.x + fit.w / 2., fit.y + fit.h / 2., if tile.flipped { -1 } else { 1 }, tile.rotation, FILTERS[tile.filter].1)
        }).unwrap_or_else(|| "opacity:0".into());
        let label = format!("Tile {}: {}", i + 1, tile.name);
        let url = tile.url.as_str().to_owned();
        let id = format!("tile-media-{i}");
        let loaded_url = url.clone();
        let failed_url = url.clone();
        let onerror = ctx
            .link()
            .callback(move |_: Event| Msg::Failed(i, failed_url.clone()));
        let is_video = tile.kind == MediaKind::Video;
        let media = if is_video {
            html! { <video key={url.clone()} {id} src={url.clone()} style={crop} muted={self.muted} loop={true} playsinline={true}
            onloadedmetadata={ctx.link().callback(move |e: Event| {
                let video: HtmlVideoElement = e.target_unchecked_into();
                Msg::Loaded(i, loaded_url.clone(), (video.video_width().into(), video.video_height().into()))
            })} {onerror}/> }
        } else {
            html! { <img key={url.clone()} {id} src={url} style={crop} alt="" draggable="false"
            onload={ctx.link().callback(move |e: Event| {
                let image: HtmlImageElement = e.target_unchecked_into();
                Msg::Loaded(i, loaded_url.clone(), (image.natural_width().into(), image.natural_height().into()))
            })} {onerror}/> }
        };
        html! { <div key={i} role="button" tabindex="0" aria-label={label} aria-pressed={selected.to_string()}
            class={classes!("cell", "filled", selected.then_some("selected"))} {style}
            onpointerdown={ctx.link().callback(move |e: PointerEvent| {
                if e.button() == 0 && (e.pointer_type() != "touch" || selected)
                    && let Some(node) = e.target().and_then(|node| node.dyn_into::<HtmlElement>().ok()) {
                    let _ = node.set_pointer_capture(e.pointer_id());
                }
                Msg::Begin(i, e)
            })}
            onpointermove={ctx.link().callback(move |e| Msg::Move(i, e))}
            onpointerup={ctx.link().callback(move |e| Msg::End(i, e))}
            onpointercancel={ctx.link().callback(move |e| Msg::End(i, e))}
            onlostpointercapture={ctx.link().callback(move |e| Msg::End(i, e))}
            onwheel={ctx.link().callback(move |e: WheelEvent| { if selected { e.prevent_default(); } Msg::Wheel(i, e) })}
            onclick={ctx.link().callback(move |_| Msg::Select(i))}
            onkeydown={ctx.link().batch_callback(move |e: KeyboardEvent| {
                matches!(e.key().as_str(), "Enter" | " ").then(|| { e.prevent_default(); Msg::SelectKeyboard(i) })
            })}>
            {media}
            if is_video && bounds.y + 31. < self.caption_top { <span class="video-tag">{icon("video", 13)}{" VIDEO"}</span> }
            if self.previews[i].bad_url.as_deref() == Some(tile.url.as_str()) { <span class="bad-media">{"Can't read this file"}</span> }
        </div> }
    }

    fn view_layout(&self, ctx: &Context<Self>, has_video: bool) -> Html {
        let link = ctx.link();
        let frame = html! { <>
            <div class="frame-mode choices" role="group" aria-label="Frame size type">
                <button type="button" aria-pressed={(!self.print).to_string()} onclick={link.callback(|_| Msg::Print(false))}>{icon("photo",16)}{" Social media"}</button>
                <button type="button" aria-pressed={self.print.to_string()} onclick={link.callback(|_| Msg::Print(true))}>{icon("print",16)}{" Print"}</button>
            </div>
            if self.print {
                <div class="print-picker">
                    <div class="print-heading"><span>{"Standard print sizes"}</span>
                        <div class="unit-switch choices" role="group" aria-label="Print units">
                            { for ["CM", "IN"].into_iter().enumerate().map(|(i, name)| html! {
                                <button type="button" aria-pressed={(self.unit == i).to_string()} onclick={link.callback(move |_| Msg::Unit(i))}>{name}</button>
                            }) }
                        </div>
                    </div>
                    <div class="print-sizes choices" role="group" aria-label="Print size">
                        { for PRESETS[self.unit].iter().enumerate().map(|(i, preset)| html! {
                            <button type="button" aria-pressed={(self.presets[self.unit] == i).to_string()} onclick={link.callback(move |_| Msg::Preset(i))}>
                                if let Some(name) = preset.2 { <b>{format!("{name} · ")}</b> }
                                {Self::preset_label(preset.0, preset.1)}
                            </button>
                        }) }
                    </div>
                    <div class="orientation choices" role="group" aria-label="Orientation">
                        { for [("Portrait", true), ("Landscape", false)].into_iter().map(|(name, portrait)| {
                            let p = PRESETS[self.unit][self.presets[self.unit]];
                            let square = p.0 == p.1;
                            html! { <button type="button" disabled={square} aria-pressed={(!square && self.portrait == portrait).to_string()}
                                onclick={link.callback(move |_| Msg::Portrait(portrait))}>
                                <span class={classes!("orientation-icon", (!portrait).then_some("landscape"))}/>{name}
                            </button> }
                        }) }
                    </div>
                    if has_video { <p class="muted print-note">{"300 DPI applies only to PNG images. Video uses the selected print aspect ratio."}</p> }
                </div>
            } else {
                <div class="ratios choices" role="group" aria-label="Social media aspect ratios">
                    { for RATIOS.iter().enumerate().map(|(i, &(name, _, _))| html! {
                        <button type="button" aria-pressed={(self.ratio == i).to_string()} onclick={link.callback(move |_| Msg::Ratio(i))}>{name}</button>
                    }) }
                </div>
            }
        </> };
        let layouts = html! { <>
            <div class="layouts">
                { for LAYOUT_NAMES.iter().enumerate().map(|(i, &name)| html! {
                    <button type="button" title={name} aria-label={name} aria-pressed={(self.layout == i).to_string()} onclick={link.callback(move |_| Msg::Layout(i))}>
                        <svg viewBox="0 0 42 34" aria-hidden="true">
                            { for geometry::layout(i).into_iter().map(|cell| {
                                let r = cell_rect(cell, 42., 34., 2.5);
                                html!{ <rect x={r.x.to_string()} y={r.y.to_string()} width={r.w.to_string()} height={r.h.to_string()} rx="1.7" fill="currentColor"/> }
                            }) }
                        </svg>
                    </button>
                }) }
            </div>
            <p class="muted selection-label">{LAYOUT_NAMES[self.layout]}</p>
        </> };
        html! { <>{field("Frame size", None, frame)}{field("Layout templates", Some(format!("{} tiles", self.cells.len())), layouts)}</> }
    }

    fn view_design(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        html! { <>
            {field("Spacing", Some(format!("{}%", self.gap)), range(ctx, "Spacing", self.gap, (0.,7.,0.2), || RangeValue::Gap))}
            {field("Corner radius", Some(format!("{}%", self.radius)), range(ctx, "Corner radius", self.radius, (0.,10.,0.2), || RangeValue::Radius))}
            {field("Background color", None, html! {
                <div class="swatches">
                    {for COLORS.into_iter().enumerate().map(|(i, color)| html! {
                        <button type="button" style={format!("background-color:{color}")} aria-label={format!("Background color {}", i + 1)}
                            aria-pressed={(self.color == color).to_string()} onclick={link.callback(move |_| Msg::Color(ColorValue::Background, color.into()))}/>
                    })}
                    <input type="color" aria-label="Custom background color" value={self.color.clone()}
                        oninput={link.callback(|e: InputEvent| Msg::Color(ColorValue::Background, input_value(&e).value()))}/>
                </div>
            })}
            {field("Caption", None, html! { <input class="caption-input" aria-label="Caption" placeholder="Write a caption…" maxlength="60"
                value={self.caption.clone()} oninput={link.callback(|e: InputEvent| Msg::Caption(input_value(&e).value()))}/> })}
            if !self.caption.is_empty() {
                <div class="caption-controls">
                    {range(ctx, "Text size", self.caption_size, (4.,14.,1.), || RangeValue::CaptionSize)}
                    <input type="color" aria-label="Text color" value={self.caption_color.clone()} oninput={link.callback(|e: InputEvent| Msg::Color(ColorValue::Text, input_value(&e).value()))}/>
                </div>
            }
        </> }
    }

    fn view_edit(&self, ctx: &Context<Self>) -> Html {
        let Some((i, tile)) = self
            .selected
            .and_then(|i| self.visible().get(i)?.as_ref().map(|tile| (i, tile)))
        else {
            return html! { <div class="media-empty">{icon("media", 26)}<p>{"Select a tile with a photo or video to edit it."}</p></div> };
        };
        let link = ctx.link();
        html! { <>
            {field(format!("Tile {}", i + 1), Some(if tile.kind == MediaKind::Video { "Video" } else { "Photo" }.into()), html! { <p class="filename">{&tile.name}</p> })}
            {field("Zoom", Some(format!("{}%", js_round(tile.zoom * 100.))), html! { <>
                {range(ctx, "Zoom", tile.zoom, (1.,4.,0.01), move || RangeValue::Zoom(i))}
                <p class="muted">{"Select a tile, then drag to reposition it or scroll or pinch to zoom."}</p>
            </> })}
            {field("Rotate, flip, and swap", None, html! { <div class="media-transform">
                <button type="button" onclick={link.callback(move |_| Msg::Rotate(i))}>{"Rotate 90°"}</button>
                <button type="button" aria-pressed={tile.flipped.to_string()} onclick={link.callback(move |_| Msg::Flip(i))}>{"Flip horizontally"}</button>
                <select aria-label="Swap with tile" onchange={link.batch_callback(move |event: Event| {
                    let select = event.target_unchecked_into::<HtmlSelectElement>();
                    let target = select.value().parse().ok()?;
                    select.set_value("");
                    Some(Msg::Swap(i, target))
                })}>
                    <option value="" disabled={true} selected={true}>{"Swap with…"}</option>
                    {for self.visible().iter().enumerate().filter(|(j, _)| *j != i).map(|(j, tile)| html! {
                        <option value={j.to_string()}>{format!("Tile {}{}", j + 1, if tile.is_none() { " · empty" } else { "" })}</option>
                    })}
                </select>
            </div> })}
            {field("Filters", None, html! { <div class="filters">
                {for FILTERS.iter().enumerate().map(|(filter, &(name, _))| html! {
                    <button type="button" aria-pressed={(tile.filter == filter).to_string()} onclick={link.callback(move |_| Msg::Filter(i, filter))}>{name}</button>
                })}
            </div> })}
            <div class="media-actions">
                <button type="button" onclick={link.callback(move |_| Msg::Add(i))}>{"Replace file"}</button>
                <button type="button" onclick={link.callback(move |_| Msg::Remove(i))}>{"Remove file"}</button>
            </div>
        </> }
    }

    fn view_app(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let busy = self.busy();
        let working = self.controller.is_some();
        let has_video = self.has_video();
        let populated = self.visible().iter().flatten().count();
        let count = self.cells.len();
        let (ratio, w, h) = self.aspect();
        let output = if has_video {
            "Video · MP4 / WebM"
        } else {
            "Image · PNG"
        };
        let output = if self.print {
            let (w, h) = geometry::export_size(w, h, has_video, true);
            format!(
                "{output} · {w} × {h} px{}",
                if has_video { "" } else { " · 300 DPI" }
            )
        } else {
            output.into()
        };
        let batch = self.batch.clone();
        html! { <>
            <header class="top"><div class="top-inner">
                <div class="brand"><span class="brand-mark">{icon("grid", 19)}</span>{"Collage"}<span class="brand-light">{"Studio"}</span></div>
                <span class="privacy">{icon("shield",16)}{" Your files stay on your device"}</span>
                <button type="button" class="export" disabled={populated == 0 || busy} onclick={link.callback(|_| Msg::Download)}>
                    {icon("download",17)}{if working { format!("Exporting {}%", js_round(self.progress * 100.)) } else { "Export collage".into() }}
                </button>
            </div></header>
            <main class="workspace">
                <section class="intro">
                    <div><p class="kicker"><span/>{" CREATIVE STUDIO"}</p><h1>{"Photo & video collages"}<span>{"."}</span></h1><p class="intro-copy">{"Bring your favorite moments together in one frame."}</p></div>
                    <div class="demos"><span>{"TRY IT OUT"}</span>
                        <button type="button" disabled={busy} onclick={link.callback(|_| Msg::Sample(false))}>{icon("photo",16)}{" Sample photos"}</button>
                        <button type="button" disabled={busy} onclick={link.callback(|_| Msg::Sample(true))}>{icon("video",16)}{" Sample videos"}</button>
                    </div>
                </section>
                if working || !self.status.is_empty() {
                    <div class={classes!("status", self.failed.then_some("error"))}>
                        <div role="status">
                            if working { <progress max="1" value={self.progress.to_string()} aria-label="Export progress"/>{" Keep this tab open while exporting."} }
                            else { {&self.status} }
                        </div>
                        if working { <button type="button" onclick={link.callback(|_| Msg::Cancel)}>{"Cancel export"}</button> }
                    </div>
                }
                <div class="studio" inert={busy.then_some("")}>
                    <section class="preview panel" aria-label="Preview">
                        <div class="panel-bar"><div><span class="live-dot"/>{" Preview"}</div><div>
                            <button type="button" class="batch-add" disabled={populated == count} aria-label="Add multiple files"
                                onclick={Callback::from(move |_| { if let Some(input) = batch.cast::<HtmlInputElement>() { input.click(); } })}>
                                {icon("plus",15)}{" Add files"}
                            </button>
                            <span class="ratio-tag">{ratio}</span>
                        </div></div>
                        <div class="stage">
                            <div ref={self.board.clone()} class="board" aria-label="Collage frame" style={format!("aspect-ratio:{w}/{h};--ratio:{};background-color:{}", w / h, self.color)}>
                                {for (0..count).filter(|_| self.size.0 > 0.).map(|i| self.view_tile(ctx, i))}
                                <canvas ref={self.canvas.clone()} class="caption" role="img" aria-label={self.caption.clone()} aria-hidden={self.caption.trim().is_empty().to_string()}/>
                            </div>
                        </div>
                        if has_video {
                            <div class="playback" aria-label="Preview controls">
                                <button type="button" onclick={link.callback(|_| Msg::Playing)}>{icon(if self.playing { "pause" } else { "play" },16)}{if self.playing { "Pause" } else { "Play" }}</button>
                                <button type="button" onclick={link.callback(|_| Msg::Muted)}>{icon(if self.muted { "muted" } else { "sound" },16)}{if self.muted { "Unmute" } else { "Mute" }}</button>
                            </div>
                        }
                        <div class="panel-foot"><span>{icon("cursor",15)}{" Tap to add files · Drag to reposition"}</span><span>{format!("{populated}/{count} tiles filled")}</span></div>
                    </section>
                    <section class="editor panel" aria-label="Editing tools">
                        <div class="tabs" aria-label="Tools">
                            {for TABS.iter().enumerate().map(|(i, &(name, symbol))| html! {
                                <button type="button" aria-pressed={(self.tab == i).to_string()} onclick={link.callback(move |_| Msg::Tab(i))}>{icon(symbol,17)}{name}</button>
                            })}
                        </div>
                        <div class="editor-content">{match self.tab { 0 => self.view_layout(ctx,has_video), 1 => self.view_design(ctx), _ => self.view_edit(ctx) }}</div>
                        <div class="editor-foot"><span>{"OUTPUT"}</span><strong>{output}</strong></div>
                    </section>
                </div>
                <footer><span>{"COLLAGE STUDIO "}<span class="footer-dot">{"·"}</span>{" PHOTO & VIDEO COLLAGE EDITOR"}</span>
                    <a href={FEEDBACK} target="_blank" rel="noreferrer">{"Request changes "}{icon("arrow",13)}</a></footer>
                <input hidden={true} type="file" ref={self.single.clone()} accept="image/*,video/*" onchange={add_files(ctx, false)}/>
                <input hidden={true} type="file" ref={self.batch.clone()} accept="image/*,video/*" multiple={true} onchange={add_files(ctx, true)}/>
                <dialog ref={self.dialog.clone()} aria-labelledby="demo-dialog-title">
                    <h2 id="demo-dialog-title">{"Replace the current collage?"}</h2>
                    <p>{"Opening a sample will replace your files and tile edits."}</p>
                    <div class="dialog-actions">
                        <button type="button" onclick={link.callback(|_| Msg::SampleDismiss)} autofocus={true}>{"Keep collage"}</button>
                        <button type="button" onclick={link.callback(|_| Msg::SampleConfirm)}>{"Open sample"}</button>
                    </div>
                </dialog>
            </main>
        </> }
    }
}
