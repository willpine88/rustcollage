use crate::geometry::js_round;

pub const PRINT_DPI: u32 = 300;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset(pub f64, pub f64, pub Option<&'static str>);

pub const PRESETS: [&[Preset]; 2] = [
    &[
        Preset(9., 13., None),
        Preset(10., 15., None),
        Preset(13., 18., None),
        Preset(15., 21., None),
        Preset(20., 25., None),
        Preset(20., 30., None),
        Preset(21., 29.7, Some("A4")),
        Preset(10., 10., None),
    ],
    &[
        Preset(3.5, 5., None),
        Preset(4., 6., None),
        Preset(5., 7., None),
        Preset(8., 10., None),
        Preset(8.5, 11., None),
        Preset(11., 14., None),
        Preset(4., 4., None),
    ],
];

pub fn print_pixels(w: f64, h: f64, metric: bool, portrait: bool) -> (f64, f64) {
    let pixels = |length| js_round(length * f64::from(PRINT_DPI) / if metric { 2.54 } else { 1.0 });
    let (w, h) = (pixels(w), pixels(h));
    if portrait { (w, h) } else { (h, w) }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    !crc
}

pub fn with_print_density(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut density = [0; 21];
    density[..8].copy_from_slice(b"\0\0\0\x09pHYs");
    let ppm = (f64::from(PRINT_DPI) / 0.0254).round() as u32;
    density[8..12].copy_from_slice(&ppm.to_be_bytes());
    density[12..16].copy_from_slice(&ppm.to_be_bytes());
    density[16] = 1;
    let crc = crc32(&density[4..17]);
    density[17..].copy_from_slice(&crc.to_be_bytes());

    let mut start = 8;
    while let Some(header) = bytes.get(start..start + 12) {
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let Some(end) = (start + 12)
            .checked_add(length)
            .filter(|end| *end <= bytes.len())
        else {
            break;
        };
        let suffix = match &header[4..8] {
            b"pHYs" => end,
            b"IDAT" => start,
            _ => {
                start = end;
                continue;
            }
        };
        return Ok([&bytes[..start], &density, &bytes[suffix..]].concat());
    }
    Err("Could not set the PNG print resolution.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_sizes_at_300_dpi() {
        for ((w, h), metric, portrait, expected) in [
            ((10., 15.), true, true, (1181., 1772.)),
            ((10., 15.), true, false, (1772., 1181.)),
            ((21., 29.7), true, true, (2480., 3508.)),
            ((3.5, 5.), false, true, (1050., 1500.)),
            ((8.5, 11.), false, false, (3300., 2550.)),
            ((4., 4.), false, true, (1200., 1200.)),
        ] {
            assert_eq!(print_pixels(w, h, metric, portrait), expected);
        }
    }

    #[test]
    fn inserts_then_replaces_valid_density_chunk() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\0IDAT\0\0\0\0";
        let tagged = with_print_density(png).unwrap();
        assert_eq!(
            &tagged[8..25],
            b"\0\0\0\x09pHYs\0\0\x2e\x23\0\0\x2e\x23\x01"
        );
        assert_eq!(&tagged[25..29], &crc32(&tagged[12..25]).to_be_bytes());
        assert_eq!(&tagged[33..37], b"IDAT");
        assert_eq!(with_print_density(&tagged).unwrap(), tagged);
        assert!(with_print_density(b"broken").is_err());
    }
}
