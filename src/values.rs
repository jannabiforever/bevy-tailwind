//! Parsing of Tailwind-style values (spacing scale, fractions, arbitrary
//! values) into concrete lengths.

use proc_macro2::TokenStream;
use quote::quote;

/// A resolved length that maps onto [`bevy::ui::Val`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    Auto,
    Px(f32),
    Percent(f32),
    Vw(f32),
    Vh(f32),
    VMin(f32),
    VMax(f32),
}

impl Length {
    pub fn to_val_tokens(self) -> TokenStream {
        match self {
            Length::Auto => quote!(::bevy::ui::Val::Auto),
            Length::Px(v) => quote!(::bevy::ui::Val::Px(#v)),
            Length::Percent(v) => quote!(::bevy::ui::Val::Percent(#v)),
            Length::Vw(v) => quote!(::bevy::ui::Val::Vw(#v)),
            Length::Vh(v) => quote!(::bevy::ui::Val::Vh(#v)),
            Length::VMin(v) => quote!(::bevy::ui::Val::VMin(#v)),
            Length::VMax(v) => quote!(::bevy::ui::Val::VMax(#v)),
        }
    }

    pub fn negate(self) -> Self {
        match self {
            Length::Auto => Length::Auto,
            Length::Px(v) => Length::Px(-v),
            Length::Percent(v) => Length::Percent(-v),
            Length::Vw(v) => Length::Vw(-v),
            Length::Vh(v) => Length::Vh(-v),
            Length::VMin(v) => Length::VMin(-v),
            Length::VMax(v) => Length::VMax(-v),
        }
    }
}

/// Which viewport axis `screen` refers to for a given property.
#[derive(Clone, Copy)]
pub enum ScreenAxis {
    X,
    Y,
}

/// Keywords a particular utility family accepts on top of plain lengths.
#[derive(Clone, Copy, Default)]
pub struct LengthOpts {
    pub allow_auto: bool,
    pub allow_full: bool,
    pub allow_fraction: bool,
    pub screen: Option<ScreenAxis>,
}

impl LengthOpts {
    pub const SPACING: Self = Self {
        allow_auto: false,
        allow_full: false,
        allow_fraction: false,
        screen: None,
    };

    pub const MARGIN: Self = Self {
        allow_auto: true,
        ..Self::SPACING
    };

    pub const INSET: Self = Self {
        allow_auto: true,
        allow_full: true,
        allow_fraction: true,
        screen: None,
    };

    pub const SIZE: Self = Self {
        allow_auto: true,
        allow_full: true,
        allow_fraction: true,
        screen: None,
    };

    pub const fn with_screen(self, axis: ScreenAxis) -> Self {
        Self {
            screen: Some(axis),
            ..self
        }
    }
}

/// Parses a plain non-negative decimal number (digits and at most one `.`).
pub fn parse_number(token: &str) -> Option<f32> {
    if token.is_empty()
        || !token.chars().all(|c| c.is_ascii_digit() || c == '.')
        || token.chars().filter(|&c| c == '.').count() > 1
    {
        return None;
    }
    token.parse().ok()
}

/// Parses a value from the Tailwind spacing scale into pixels.
///
/// One spacing unit is `0.25rem` = 4px (`p-4` = 16px); `px` is one pixel.
pub fn parse_scale(token: &str) -> Option<f32> {
    if token == "px" {
        return Some(1.0);
    }
    parse_number(token).map(|n| n * 4.0)
}

/// Parses a fraction like `1/2` into a percentage.
pub fn parse_fraction(token: &str) -> Option<f32> {
    let (a, b) = token.split_once('/')?;
    let a = parse_number(a)?;
    let b = parse_number(b)?;
    if b == 0.0 {
        return None;
    }
    Some(a / b * 100.0)
}

/// Returns the contents of an arbitrary value (`[32px]` -> `32px`).
pub fn arbitrary(token: &str) -> Option<&str> {
    token.strip_prefix('[')?.strip_suffix(']')
}

/// Parses a CSS-ish length inside an arbitrary value: `13px`, `50%`, `2vw`,
/// `1.5rem` (1rem = 16px), or a bare number (treated as pixels).
pub fn parse_css_length(s: &str) -> Option<Length> {
    if let Some(v) = s.strip_suffix("px") {
        return parse_number(v).map(Length::Px);
    }
    if let Some(v) = s.strip_suffix('%') {
        return parse_number(v).map(Length::Percent);
    }
    if let Some(v) = s.strip_suffix("vw") {
        return parse_number(v).map(Length::Vw);
    }
    if let Some(v) = s.strip_suffix("vh") {
        return parse_number(v).map(Length::Vh);
    }
    if let Some(v) = s.strip_suffix("vmin") {
        return parse_number(v).map(Length::VMin);
    }
    if let Some(v) = s.strip_suffix("vmax") {
        return parse_number(v).map(Length::VMax);
    }
    if let Some(v) = s.strip_suffix("rem") {
        return parse_number(v).map(|n| Length::Px(n * 16.0));
    }
    parse_number(s).map(Length::Px)
}

/// Parses the value part of a length-valued utility (`4`, `px`, `full`,
/// `auto`, `screen`, `1/2`, `[32px]`) according to `opts`.
pub fn parse_length(value: &str, opts: LengthOpts) -> Option<Length> {
    if opts.allow_auto && value == "auto" {
        return Some(Length::Auto);
    }
    if opts.allow_full && value == "full" {
        return Some(Length::Percent(100.0));
    }
    if value == "screen" {
        return match opts.screen {
            Some(ScreenAxis::X) => Some(Length::Vw(100.0)),
            Some(ScreenAxis::Y) => Some(Length::Vh(100.0)),
            None => None,
        };
    }
    if let Some(inner) = arbitrary(value) {
        return parse_css_length(inner);
    }
    if let Some(px) = parse_scale(value) {
        return Some(Length::Px(px));
    }
    if opts.allow_fraction
        && let Some(pct) = parse_fraction(value)
    {
        return Some(Length::Percent(pct));
    }
    None
}
