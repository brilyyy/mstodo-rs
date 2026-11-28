//! WCAG 2.x contrast on sRGB colors (channels 0..=1), to keep theme text readable.

pub type Rgb = [f32; 3];

fn luminance([r, g, b]: Rgb) -> f32 {
    let lin = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

pub fn ratio(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// `fg` moved toward `toward` (the theme's main text color) in 5% steps until it reaches
/// `min` against every background; unchanged when it already does.
pub fn readable(fg: Rgb, toward: Rgb, backgrounds: &[Rgb], min: f32) -> Rgb {
    (0..=20)
        .map(|step| mix(fg, toward, step as f32 / 20.))
        .find(|c| backgrounds.iter().all(|bg| ratio(*c, *bg) >= min))
        .unwrap_or(toward)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(v: u32) -> Rgb {
        [16, 8, 0].map(|s| ((v >> s) & 0xff) as f32 / 255.)
    }

    #[test]
    fn known_ratios() {
        assert!((ratio(hex(0x000000), hex(0xffffff)) - 21.).abs() < 0.01);
        // The skill's reference: #777777 on white is 4.48, a fail.
        assert!((ratio(hex(0x777777), hex(0xffffff)) - 4.48).abs() < 0.01);
    }

    #[test]
    fn readable_darkens_only_when_needed() {
        // Default light theme: neutral-500 meta text on a neutral-200 row is 3.76:1.
        let (muted, fg, row) = (hex(0x737373), hex(0x0a0a0a), hex(0xe5e5e5));
        let fixed = readable(muted, fg, &[row, hex(0xffffff)], 4.5);
        assert!(ratio(fixed, row) >= 4.5);
        assert_ne!(fixed, muted);
        // Default dark theme already passes: neutral-400 on neutral-800 is 6:1.
        let ok = hex(0xa3a3a3);
        assert_eq!(readable(ok, hex(0xfafafa), &[hex(0x262626)], 4.5), ok);
    }
}
