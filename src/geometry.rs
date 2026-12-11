#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
}

pub(crate) fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 {
        rounded.copysign(x)
    } else {
        rounded
    }
}

fn max(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else if x == 0.0 && y == 0.0 {
        if x.is_sign_positive() || y.is_sign_positive() {
            0.0
        } else {
            -0.0
        }
    } else {
        x.max(y)
    }
}

pub fn export_size(w: f64, h: f64, video: bool, print: bool) -> (f64, f64) {
    if print {
        if !video {
            return (w, h);
        }
        let fit = |length: f64| js_round(length * 540.0 / max(w, h)) * 2.0;
        return (fit(w), fit(h));
    }
    let unit = if video { 2.0 } else { 1.0 };
    let multiplier = ((if video { 1080.0 } else { 2160.0 }) / max(w, h) / unit).floor() * unit;
    (w * multiplier, h * multiplier)
}

pub fn cell_rect(cell: Rect, width: f64, height: f64, gap: f64) -> Rect {
    let inner_w = width - gap;
    let inner_h = height - gap;
    Rect::new(
        cell.x * inner_w + gap,
        cell.y * inner_h + gap,
        cell.w * inner_w - gap,
        cell.h * inner_h - gap,
    )
}

pub fn clamp_pan(n: f64) -> f64 {
    n.clamp(-1.0, 1.0)
}

pub fn quarter_turn(rotation: f64) -> bool {
    rotation % 180.0 != 0.0
}

pub fn cover_fit(source: (f64, f64), size: (f64, f64), zoom: f64, pan: (f64, f64)) -> Rect {
    let (w, h) = size;
    let scale = max(w / source.0, h / source.1) * zoom;
    let (sw, sh) = (source.0 * scale, source.1 * scale);
    Rect::new(
        (w - sw) / 2.0 * (1.0 - clamp_pan(pan.0)),
        (h - sh) / 2.0 * (1.0 - clamp_pan(pan.1)),
        sw,
        sh,
    )
}

pub const LAYOUT_NAMES: [&str; 12] = [
    "Side by side",
    "Top and bottom",
    "Featured left",
    "Featured top",
    "Three columns",
    "2 × 2 grid",
    "One above, three below",
    "One large, four small",
    "3 × 2 grid",
    "2 × 3 grid",
    "3 × 3 grid",
    "Featured center",
];

pub const RATIOS: [(&str, f64, f64); 4] = [
    ("1:1", 1., 1.),
    ("4:5", 4., 5.),
    ("9:16", 9., 16.),
    ("16:9", 16., 9.),
];

pub fn layout(index: usize) -> Vec<Rect> {
    let grid = |cols: u32, rows: u32| {
        (0..cols * rows).map(move |i| {
            Rect::new(
                f64::from(i % cols) / f64::from(cols),
                f64::from(i / cols) / f64::from(rows),
                1. / f64::from(cols),
                1. / f64::from(rows),
            )
        })
    };
    let b = Rect::new;
    match index {
        0 => grid(2, 1).collect(),
        1 => grid(1, 2).collect(),
        2 => vec![
            b(0., 0., 0.6, 1.),
            b(0.6, 0., 0.4, 0.5),
            b(0.6, 0.5, 0.4, 0.5),
        ],
        3 => vec![
            b(0., 0., 1., 0.6),
            b(0., 0.6, 0.5, 0.4),
            b(0.5, 0.6, 0.5, 0.4),
        ],
        4 => grid(3, 1).collect(),
        5 => grid(2, 2).collect(),
        6 => std::iter::once(b(0., 0., 1., 0.58))
            .chain(grid(3, 1).map(|c| b(c.x, 0.58, c.w, 0.42)))
            .collect(),
        7 => std::iter::once(b(0., 0., 0.55, 1.))
            .chain(grid(2, 2).map(|c| b(0.55 + c.x * 0.45, c.y, c.w * 0.45, c.h)))
            .collect(),
        8 => grid(3, 2).collect(),
        9 => grid(2, 3).collect(),
        10 => grid(3, 3).collect(),
        _ => vec![
            b(0.24, 0., 0.52, 1.),
            b(0., 0., 0.24, 0.5),
            b(0., 0.5, 0.24, 0.5),
            b(0.76, 0., 0.24, 0.5),
            b(0.76, 0.5, 0.24, 0.5),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_cover_the_frame_without_overlap() {
        for index in 0..LAYOUT_NAMES.len() {
            let cells = layout(index);
            assert!((cells.iter().map(|r| r.w * r.h).sum::<f64>() - 1.).abs() < 1e-12);
            for (i, a) in cells.iter().enumerate() {
                assert!(a.x >= 0. && a.y >= 0. && a.x + a.w <= 1. && a.y + a.h <= 1.);
                for b in &cells[i + 1..] {
                    assert!(
                        a.x + a.w <= b.x + 1e-12
                            || b.x + b.w <= a.x + 1e-12
                            || a.y + a.h <= b.y + 1e-12
                            || b.y + b.h <= a.y + 1e-12
                    );
                }
            }
        }
    }

    #[test]
    fn gutters_and_cover_preserve_the_original_geometry() {
        for (_, w, h) in RATIOS {
            let (w, h) = (w * 100., h * 100.);
            let cells = layout(0);
            let left = cell_rect(cells[0], w, h, 8.);
            let right = cell_rect(cells[1], w, h, 8.);
            assert_eq!(
                (
                    left.x,
                    left.y,
                    right.x - (left.x + left.w),
                    w - right.x - right.w
                ),
                (8., 8., 8., 8.)
            );
        }
        assert_eq!(
            cover_fit((800., 400.), (300., 300.), 1., (0., 0.)),
            Rect::new(-150., 0., 600., 300.)
        );
        assert_eq!(
            cover_fit((400., 800.), (300., 300.), 2., (1.5, -4.)),
            Rect::new(0., -900., 600., 1200.)
        );
    }

    #[test]
    fn export_sizes_preserve_ratio_print_sizes_and_video_alignment() {
        assert_eq!(export_size(9., 16., false, false), (1215., 2160.));
        assert_eq!(export_size(16., 9., false, false), (2160., 1215.));
        assert_eq!(export_size(9., 16., true, false), (594., 1056.));
        assert_eq!(export_size(16., 9., true, false), (1056., 594.));
        assert_eq!(export_size(2480., 3508., false, true), (2480., 3508.));
        assert_eq!(export_size(1772., 1181., true, true), (1080., 720.));
    }
}
