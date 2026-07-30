//! Parsing of Tailwind color tokens (`red-500`, `white`, `[#ff8800]`,
//! optionally with an opacity modifier like `red-500/50`) and their
//! translation to `bevy::color` expressions.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::values::{arbitrary, parse_number};

/// Color families available in `bevy::color::palettes::tailwind`.
const FAMILIES: &[&str] = &[
    "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber", "yellow", "lime",
    "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet", "purple", "fuchsia",
    "pink", "rose",
];

const SHADES: &[&str] = &[
    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
];

#[derive(Clone, PartialEq, Debug)]
pub enum ColorKind {
    /// A `bevy::color::palettes::tailwind` constant, e.g. `RED_500`.
    Palette(String),
    White,
    Black,
    Transparent,
    /// An arbitrary hex color, e.g. `[#ff8800]`.
    Hex {
        r: u8,
        g: u8,
        b: u8,
        a: Option<u8>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct ColorValue {
    pub kind: ColorKind,
    /// Opacity modifier from `/50` (0.0..=1.0).
    pub alpha: Option<f32>,
}

/// Parses `red-500`, `white`, `[#22ccff]`, each optionally followed by an
/// opacity modifier: `/50` (percent) or `/[0.35]` (raw).
pub fn parse_color(token: &str) -> Option<ColorValue> {
    let (base, alpha) = match token.rsplit_once('/') {
        // Don't treat `[#..../..]`-internal slashes as modifiers; hex colors
        // never contain `/`, so a rsplit outside brackets is safe here.
        Some((base, modifier)) if !base.is_empty() && !modifier.contains(']') => {
            (base, Some(parse_alpha(modifier)?))
        }
        _ => (token, None),
    };

    let kind = parse_base_color(base)?;
    Some(ColorValue { kind, alpha })
}

fn parse_alpha(modifier: &str) -> Option<f32> {
    if let Some(inner) = arbitrary(modifier) {
        let a = parse_number(inner)?;
        return (0.0..=1.0).contains(&a).then_some(a);
    }
    let pct = parse_number(modifier)?;
    (0.0..=100.0).contains(&pct).then_some(pct / 100.0)
}

fn parse_base_color(base: &str) -> Option<ColorKind> {
    match base {
        "white" => return Some(ColorKind::White),
        "black" => return Some(ColorKind::Black),
        "transparent" => return Some(ColorKind::Transparent),
        _ => {}
    }
    if let Some(inner) = arbitrary(base) {
        return parse_hex(inner);
    }
    let (family, shade) = base.rsplit_once('-')?;
    if FAMILIES.contains(&family) && SHADES.contains(&shade) {
        return Some(ColorKind::Palette(format!(
            "{}_{}",
            family.to_ascii_uppercase(),
            shade
        )));
    }
    None
}

fn parse_hex(s: &str) -> Option<ColorKind> {
    let hex = s.strip_prefix('#')?;
    let digit = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok();
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    if !hex.is_ascii() {
        return None;
    }
    match hex.len() {
        3 => Some(ColorKind::Hex {
            r: digit(0)? * 17,
            g: digit(1)? * 17,
            b: digit(2)? * 17,
            a: None,
        }),
        6 => Some(ColorKind::Hex {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: None,
        }),
        8 => Some(ColorKind::Hex {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: Some(byte(6)?),
        }),
        _ => None,
    }
}

impl ColorValue {
    /// Emits a `bevy::color::Color` expression.
    pub fn to_color_tokens(&self) -> TokenStream {
        match (&self.kind, self.alpha) {
            (ColorKind::Palette(name), None) => {
                let name = format_ident!("{name}");
                quote!(::bevy::color::Color::Srgba(
                    ::bevy::color::palettes::tailwind::#name
                ))
            }
            (ColorKind::Palette(name), Some(a)) => {
                let name = format_ident!("{name}");
                quote!(::bevy::color::Color::Srgba(::bevy::color::Srgba {
                    alpha: #a,
                    ..::bevy::color::palettes::tailwind::#name
                }))
            }
            (ColorKind::White, None) => quote!(::bevy::color::Color::WHITE),
            (ColorKind::White, Some(a)) => quote!(::bevy::color::Color::srgba(1.0, 1.0, 1.0, #a)),
            (ColorKind::Black, None) => quote!(::bevy::color::Color::BLACK),
            (ColorKind::Black, Some(a)) => quote!(::bevy::color::Color::srgba(0.0, 0.0, 0.0, #a)),
            (ColorKind::Transparent, _) => quote!(::bevy::color::Color::NONE),
            (ColorKind::Hex { r, g, b, a }, alpha) => {
                // An explicit `/N` modifier wins over a hex alpha channel.
                if let Some(alpha) = alpha {
                    quote!(::bevy::color::Color::Srgba(::bevy::color::Srgba {
                        alpha: #alpha,
                        ..::bevy::color::Srgba::rgb_u8(#r, #g, #b)
                    }))
                } else {
                    let a = a.unwrap_or(u8::MAX);
                    quote!(::bevy::color::Color::srgba_u8(#r, #g, #b, #a))
                }
            }
        }
    }
}
