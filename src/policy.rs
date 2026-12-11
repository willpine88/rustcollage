#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaKind {
    Image,
    Video,
}

pub fn media_kind(mime: &str, name: &str) -> Option<MediaKind> {
    if mime.starts_with("image/") {
        return Some(MediaKind::Image);
    }
    if mime.starts_with("video/") {
        return Some(MediaKind::Video);
    }
    if !mime.is_empty() && mime != "application/octet-stream" {
        return None;
    }
    let (_, ext) = name.rsplit_once('.')?;
    match ext.to_ascii_lowercase().as_str() {
        "avif" | "bmp" | "gif" | "heic" | "heif" | "jpeg" | "jpg" | "png" | "svg" | "webp" => {
            Some(MediaKind::Image)
        }
        "m4v" | "mov" | "mp4" | "ogv" | "webm" => Some(MediaKind::Video),
        _ => None,
    }
}

pub fn video_format(
    audio: bool,
    supported: impl Fn(&str) -> bool,
) -> Option<(String, &'static str)> {
    [
        ("video/mp4;codecs=avc1.420034", "mp4", ",mp4a.40.2"),
        ("video/mp4;codecs=avc1", "mp4", ",mp4a.40.2"),
        ("video/webm;codecs=vp8", "webm", ",opus"),
        ("video/webm;codecs=vp9", "webm", ",opus"),
    ]
    .into_iter()
    .map(|(mime, ext, sound)| (format!("{mime}{}", if audio { sound } else { "" }), ext))
    .find(|(mime, _)| supported(mime))
}

pub fn js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}'
        | '\u{3000}' | '\u{feff}')
}

#[derive(Debug, PartialEq)]
pub struct Caption {
    pub lines: Vec<String>,
    pub size: f64,
    pub line_height: f64,
}

pub fn layout_caption(
    text: &str,
    mut size: f64,
    width: f64,
    measure: impl Fn(&str, f64) -> f64,
    graphemes: impl Fn(&str) -> Vec<String>,
) -> Caption {
    let lines_for = |size| {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in text.split(js_whitespace).filter(|word| !word.is_empty()) {
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if measure(&next, size) <= width {
                line = next;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if measure(word, size) <= width {
                line = word.to_owned();
                continue;
            }
            for letter in graphemes(word) {
                if !line.is_empty() && measure(&format!("{line}{letter}"), size) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push_str(&letter);
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    };
    let mut lines = lines_for(size);
    while lines.len() > 3 && size > 1.0 {
        size = (size * 0.9).max(1.0);
        lines = lines_for(size);
    }
    Caption {
        lines,
        size,
        line_height: size * 1.12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_precedes_file_extension() {
        assert_eq!(media_kind("image/png", "clip.mp4"), Some(MediaKind::Image));
        assert_eq!(media_kind("", "clip.MOV"), Some(MediaKind::Video));
        assert_eq!(
            media_kind("application/octet-stream", "photo.JPEG"),
            Some(MediaKind::Image)
        );
        assert_eq!(media_kind("text/plain", "photo.jpg"), None);
    }

    #[test]
    fn codecs_follow_explicit_preference_order() {
        assert_eq!(
            video_format(true, |_| true).unwrap().0,
            "video/mp4;codecs=avc1.420034,mp4a.40.2"
        );
        assert_eq!(
            video_format(true, |m| m == "video/webm;codecs=vp8,opus")
                .unwrap()
                .1,
            "webm"
        );
        assert!(video_format(true, |m| m == "video/mp4").is_none());
        assert_eq!(
            video_format(false, |m| m == "video/mp4;codecs=avc1")
                .unwrap()
                .1,
            "mp4"
        );
    }

    #[test]
    fn captions_wrap_without_stretch_and_shrink_long_words() {
        let measure = |s: &str, size| s.chars().count() as f64 * size;
        let chars = |s: &str| s.chars().map(|c| c.to_string()).collect();
        let caption = layout_caption("One fine day at the park", 10., 85., measure, chars);
        assert_eq!(caption.lines, ["One fine", "day at", "the park"]);
        assert_eq!(caption.size, 10.);
        let text = "W".repeat(60);
        let caption = layout_caption(&text, 20., 150., measure, chars);
        assert!(caption.size < 20.);
        assert!(caption.lines.len() <= 3);
        assert_eq!(caption.lines.concat(), text);
        assert!(
            caption
                .lines
                .iter()
                .all(|line| measure(line, caption.size) <= 150.)
        );
    }
}
