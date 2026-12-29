// Ported from demrios-de/harmony-ng-theme-studio (src/lib/color.ts @ edc3469bd, MIT License).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// Colour helpers. The remote stores every palette role as RGB565, so what it shows is the
// colour rounded to 5/6/5 bits. quantize_565() gives that rounded colour back as "#RRGGBB".

use gpui::Rgba;

pub fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim();
    let raw = s.strip_prefix('#')?;
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(raw, 16).ok()?;
    Some([((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8])
}

pub fn to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Convert `#RRGGBB` to a GPUI `Rgba`. Falls back to opaque slate if invalid.
pub fn hex_to_rgba(hex: &str) -> Rgba {
    let [r, g, b] = parse_hex(hex).unwrap_or([0x17, 0x1B, 0x22]);
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    }
}

/// The colour as the remote's display shows it (RGB565 expanded back to 8 bits per channel).
pub fn quantize_565(hex: &str) -> String {
    let Some([r, g, b]) = parse_hex(hex) else {
        return hex.to_owned();
    };
    let r5 = r >> 3;
    let g6 = g >> 2;
    let b5 = b >> 3;
    to_hex(
        (r5 << 3) | (r5 >> 2),
        (g6 << 2) | (g6 >> 4),
        (b5 << 3) | (b5 >> 2),
    )
}

/// RGB565 value (as in `remote_theme.c`) to `"#RRGGBB"`.
pub fn rgb565_to_hex(v: u16) -> String {
    let r5 = ((v >> 11) & 31) as u8;
    let g6 = ((v >> 5) & 63) as u8;
    let b5 = (v & 31) as u8;
    to_hex(
        (r5 << 3) | (r5 >> 2),
        (g6 << 2) | (g6 >> 4),
        (b5 << 3) | (b5 >> 2),
    )
}

fn channel(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn luminance(hex: &str) -> f64 {
    let Some([r, g, b]) = parse_hex(hex) else {
        return 0.0;
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// WCAG contrast ratio of two colours, 1 to 21.
pub fn contrast(a: &str, b: &str) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn contrast_grade(ratio: f64) -> &'static str {
    if ratio >= 7.0 {
        "AAA"
    } else if ratio >= 4.5 {
        "AA"
    } else if ratio >= 3.0 {
        "AA+"
    } else {
        "Low"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_hex() {
        assert_eq!(parse_hex("#5aa9ff"), Some([0x5a, 0xa9, 0xff]));
        assert_eq!(parse_hex("bad"), None);
        assert_eq!(to_hex(255, 0, 128), "#FF0080");
    }

    #[test]
    fn quantizes_rgb565_consistently() {
        assert_eq!(rgb565_to_hex(0x0000), "#000000");
        assert_eq!(rgb565_to_hex(0xFFFF), "#FFFFFF");
        assert_eq!(quantize_565("#123456"), "#103452");
    }

    #[test]
    fn computes_wcag_contrast() {
        assert!((luminance("#000000") - 0.0).abs() < 1e-5);
        assert!((luminance("#FFFFFF") - 1.0).abs() < 1e-5);
        assert!((contrast("#FFFFFF", "#000000") - 21.0).abs() < 0.01);
        assert_eq!(contrast_grade(12.5), "AAA");
        assert_eq!(contrast_grade(5.0), "AA");
    }
}
