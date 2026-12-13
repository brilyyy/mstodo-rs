//! A theme's colors for the views: the palette resolved from a `ThemeDef`, with secondary text
//! and errors pushed to 4.5:1 on every surface they sit on (a theme file may not do it).

use crate::app::State;
use crate::app::themes::{self, ThemeDef};
use crate::app::view::Tone;
use mstodo_core::contrast::{self, Rgb};
use mstodo_core::highlight::Hue;
use rune::Color;
use rune::tok::TextStyle;

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub border: Color,
    pub sidebar: Color,
    pub hover: Color,
    pub active: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    pub info: Color,
    pub popover: Color,
    pub scrim: Color,
    pub field_border: Color,
    hues: [Color; 6],
}

fn hex(value: &str) -> Option<Color> {
    let digits = value.strip_prefix('#')?;
    let n = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(Color::srgb(n)),
        8 => Some(Color::srgba(n)),
        _ => None,
    }
}

fn rgb(c: Color) -> Rgb {
    [c.r, c.g, c.b]
}

fn from_rgb([r, g, b]: Rgb) -> Color {
    Color { r, g, b, a: 1. }
}

impl Pal {
    pub fn new(state: &State, system_dark: bool) -> Pal {
        let theme = themes::pick(&state.ui.theme, system_dark, &state.themes);
        Pal::from_theme(&theme)
    }

    pub fn from_theme(theme: &ThemeDef) -> Pal {
        let fallback = themes::builtin(theme.dark);
        let get = |key: &str| {
            theme
                .colors
                .get(key)
                .or_else(|| fallback.colors.get(key))
                .and_then(|v| hex(v))
                .unwrap_or(Color::BLACK)
        };
        let (bg, fg) = (get("background"), get("foreground"));
        let surfaces: Vec<Rgb> = [
            bg,
            get("secondary.background"),
            get("sidebar.background"),
            get("list.hover.background"),
            get("list.active.background"),
        ]
        .into_iter()
        .map(rgb)
        .collect();
        let readable = |c: Color| from_rgb(contrast::readable(rgb(c), rgb(fg), &surfaces, 4.5));
        Pal {
            bg,
            fg,
            muted: readable(get("muted.foreground")),
            border: get("border"),
            sidebar: get("sidebar.background"),
            hover: get("list.hover.background"),
            active: get("list.active.background"),
            accent: get("primary.background"),
            accent_fg: get("primary.foreground"),
            danger: readable(get("danger.background")),
            warning: get("warning.background"),
            success: get("success.background"),
            info: get("info.background"),
            popover: get("popover.background"),
            scrim: Color {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.45,
            },
            field_border: get("input.border"),
            hues: [
                "base.blue",
                "base.magenta",
                "base.red",
                "base.green",
                "base.yellow",
                "base.cyan",
            ]
            .map(get),
        }
    }

    /// `color` as text on a row (any of its states), moved toward the foreground until it reads 4.5:1.
    pub fn legible(&self, color: Color) -> Color {
        let rows = [self.bg, self.sidebar, self.hover, self.active].map(rgb);
        from_rgb(contrast::readable(rgb(color), rgb(self.fg), &rows, 4.5))
    }

    pub fn tone(&self, tone: Tone) -> Color {
        match tone {
            Tone::Muted => self.muted,
            Tone::Danger => self.legible(self.danger),
            Tone::Warning => self.legible(self.warning),
            Tone::Accent => self.legible(self.accent),
            Tone::Info => self.legible(self.info),
            Tone::Ok => self.legible(self.success),
        }
    }

    pub fn hue(&self, hue: Hue) -> Color {
        let [blue, magenta, red, green, yellow, cyan] = self.hues;
        match hue {
            Hue::Blue => blue,
            Hue::Magenta => magenta,
            Hue::Red => red,
            Hue::Green => green,
            Hue::Yellow => yellow,
            Hue::Cyan => cyan,
            Hue::Muted => self.muted,
        }
    }
}

/// The text sizes, from the font-size setting.
#[derive(Clone, Copy)]
pub struct Type {
    pub body: TextStyle,
    pub small: TextStyle,
    pub title: TextStyle,
    pub big: TextStyle,
}

impl Type {
    /// Rune lays out input text from the top padding, even in single-line mode.
    pub fn input_padding(self, height: f32) -> f32 {
        ((height - self.body.size * 1.25) / 2.).max(0.)
    }

    pub fn new(size: f32) -> Type {
        let mono = |size: f32, weight: f32| TextStyle::new(size, weight).mono();
        Type {
            body: mono(size, 400.),
            small: mono((size - 3.).max(10.), 400.),
            title: mono(size, 700.),
            big: mono(size + 8., 700.),
        }
    }
}

/// Everything a view needs to look right.
#[derive(Clone, Copy)]
pub struct Look {
    pub pal: Pal,
    pub ty: Type,
    pub window: (f32, f32),
}

impl Look {
    pub fn new(state: &State, system_dark: bool, window: (f32, f32)) -> Look {
        Look {
            pal: Pal::new(state, system_dark),
            ty: Type::new(state.ui.font_size),
            window,
        }
    }
}
