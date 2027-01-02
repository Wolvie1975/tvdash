use slint::Color;

use crate::{MaterialPalette, tint::{self, Hue}};

const WHITE: [f64; 3] = [0.95047, 1.0, 1.08883]; // D65

pub(super) fn from_art(hue: Hue) -> MaterialPalette {
    if hue.saturation < 0.15 || !hue.degrees.is_finite() {
        return MaterialPalette {
            bg: rgb(0x0c171f),
            surface: rgb(0x182a35),
            raised: rgb(0x24404f),
            primary: rgb(0x9fd4f5),
            on_primary: rgb(0x04344b),
            text: rgb(0xe4f2fa),
            sub: rgb(0xb3cbd8),
        };
    }
    let seed = tint::hsl(hue.degrees, 0.6, 0.5);
    let [r, g, b] = [seed.red(), seed.green(), seed.blue()].map(linearize);
    let x = lab_curve((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / WHITE[0]);
    let y = lab_curve(0.2126729 * r + 0.7151522 * g + 0.0721750 * b);
    let z = lab_curve((0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / WHITE[2]);
    let angle = (200.0 * (y - z)).atan2(500.0 * (x - y));
    let role = |lightness, chroma| lch(lightness, chroma, angle);
    MaterialPalette {
        bg: role(6.0, 7.0),
        surface: role(15.0, 10.0),
        raised: role(25.0, 14.0),
        primary: role(82.0, 28.0),
        on_primary: role(20.0, 25.0),
        text: role(95.0, 6.0),
        sub: role(80.0, 11.0),
    }
}

fn rgb(hex: u32) -> Color {
    Color::from_rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn linearize(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

fn lab_curve(value: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if value > DELTA.powi(3) { value.cbrt() } else { value / (3.0 * DELTA.powi(2)) + 4.0 / 29.0 }
}

fn inverse_lab_curve(value: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if value > DELTA { value.powi(3) } else { 3.0 * DELTA.powi(2) * (value - 4.0 / 29.0) }
}

fn lch(lightness: f64, chroma: f64, angle: f64) -> Color {
    let (sin, cos) = angle.sin_cos();
    let y = (lightness + 16.0) / 116.0;
    let to_rgb = |chroma| {
        let x = WHITE[0] * inverse_lab_curve(y + chroma * cos / 500.0);
        let z = WHITE[2] * inverse_lab_curve(y - chroma * sin / 200.0);
        let y = inverse_lab_curve(y);
        [
            3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
            -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
            0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
        ]
    };
    let in_gamut = |rgb: [f64; 3]| rgb.iter().all(|v| (0.0..=1.0).contains(v));
    let mut rgb = to_rgb(chroma);
    if !in_gamut(rgb) {
        let (mut low, mut high) = (0.0, chroma);
        for _ in 0..16 {
            let mid = (low + high) / 2.0;
            if in_gamut(to_rgb(mid)) {
                low = mid;
            } else {
                high = mid;
            }
        }
        rgb = to_rgb(low);
    }
    let [r, g, b] = rgb.map(|value| {
        let encoded = if value <= 0.0031308 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
        (encoded * 255.0).round() as u8
    });
    Color::from_rgb_u8(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f64 {
        0.2126 * linearize(color.red()) + 0.7152 * linearize(color.green()) + 0.0722 * linearize(color.blue())
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn palette_text_contrast() {
        for hue in (0..360).step_by(10).map(|degrees| Hue { degrees: degrees as f32, saturation: 1.0 })
            .chain([Hue { degrees: 0.0, saturation: 0.0 }])
        {
            let palette = from_art(hue);
            for background in [palette.bg, palette.surface, palette.raised] {
                assert!(contrast(palette.text, background) >= 4.5, "{hue:?}");
                assert!(contrast(palette.sub, background) >= 4.5, "{hue:?}");
            }
            assert!(contrast(palette.on_primary, palette.primary) >= 4.5, "{hue:?}");
        }
    }
}
