//! The `shadow-*` and `text-shadow-*` families: Tailwind's shadow scales and
//! their translation to `bevy::ui::BoxShadow` and
//! `bevy::ui::widget::TextShadow`.
//!
//! The tables below hold **CSS** values, verbatim from Tailwind's
//! `theme.css`, so they stay diffable against upstream. Every conversion to
//! Bevy's units happens in one place, in [`box_shadow_tokens`]:
//!
//! | CSS | Bevy | Why |
//! |---|---|---|
//! | blur `B` | `blur_radius: Px(B / 2)` | `blur_radius` *is* the Gaussian sigma the shader samples; CSS defines its blur radius as two sigma. |
//! | spread `S` | `spread_radius: Px(2 * S)` | Bevy grows a node-centered quad by `spread` in *total*; CSS grows the box by `S` on *each* side. |
//! | layer list | reversed | Bevy draws the `Vec` back-to-front; CSS paints the first-listed shadow on top. |
//! | any length | always `Val::Px` | Bevy resolves percentage blur *and* spread against the node's width, which would make shadows scale with the node. |
//!
//! Two fidelity gaps are inherent to Bevy 0.19 and cannot be closed here:
//! Bevy's spread scales the height *proportionally* rather than adding to it,
//! so it is exact only on square nodes; and `TextShadow` is a single
//! unblurred layer, so `text-shadow-sm`/`-md`/`-lg` are collapsed lossily.

use proc_macro2::TokenStream;
use quote::quote;

use crate::color::{ColorKind, ColorValue, parse_alpha, parse_color};
use crate::style::Styles;
use crate::values::Length;

/// One CSS box-shadow layer, in CSS declaration order: `(x, y, blur, spread)`,
/// in pixels.
type CssLayer = (f32, f32, f32, f32);

/// A `shadow-{size}` scale entry.
///
/// Every Tailwind box-shadow size uses one alpha across all of its layers, so
/// the alpha lives on the scale rather than per layer.
pub struct BoxShadowScale {
    alpha: f32,
    /// Layers in CSS paint order: the first one paints on **top**.
    layers: &'static [CssLayer],
}

/// The `shadow-*` scale (`theme.css:406-412`).
///
/// `shadow-none` is the empty layer list, which is a real, inert value: the
/// renderer skips an empty `BoxShadow` outright.
const BOX_SHADOW_SCALES: &[(&str, BoxShadowScale)] = &[
    // `0 1px rgb(0 0 0 / 0.05)`
    (
        "2xs",
        BoxShadowScale {
            alpha: 0.05,
            layers: &[(0.0, 1.0, 0.0, 0.0)],
        },
    ),
    // `0 1px 2px 0 rgb(0 0 0 / 0.05)`
    (
        "xs",
        BoxShadowScale {
            alpha: 0.05,
            layers: &[(0.0, 1.0, 2.0, 0.0)],
        },
    ),
    // `0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)`
    (
        "sm",
        BoxShadowScale {
            alpha: 0.1,
            layers: &[(0.0, 1.0, 3.0, 0.0), (0.0, 1.0, 2.0, -1.0)],
        },
    ),
    // `0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)`
    (
        "md",
        BoxShadowScale {
            alpha: 0.1,
            layers: &[(0.0, 4.0, 6.0, -1.0), (0.0, 2.0, 4.0, -2.0)],
        },
    ),
    // `0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`
    (
        "lg",
        BoxShadowScale {
            alpha: 0.1,
            layers: &[(0.0, 10.0, 15.0, -3.0), (0.0, 4.0, 6.0, -4.0)],
        },
    ),
    // `0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)`
    (
        "xl",
        BoxShadowScale {
            alpha: 0.1,
            layers: &[(0.0, 20.0, 25.0, -5.0), (0.0, 8.0, 10.0, -6.0)],
        },
    ),
    // `0 25px 50px -12px rgb(0 0 0 / 0.25)`
    (
        "2xl",
        BoxShadowScale {
            alpha: 0.25,
            layers: &[(0.0, 25.0, 50.0, -12.0)],
        },
    ),
    (
        "none",
        BoxShadowScale {
            alpha: 0.0,
            layers: &[],
        },
    ),
];

/// The scale bare `shadow` stands for: it is a deprecated v4 alias for
/// `shadow-sm` (`theme.css:505`).
const BARE_BOX_SHADOW: &str = "sm";

/// Composite of `text-shadow-sm`'s three layers at alpha 0.075:
/// `1 - (1 - 0.075)^3`, rounded.
///
/// This and [`ALPHA_THREE_LAYERS_10`] are a **perceptual calibration, not a
/// derivation**. One hard-edged copy reads crisper and heavier than three
/// blurred copies of the same total opacity, so they live here, named, for a
/// human to eyeball and retune.
const ALPHA_THREE_LAYERS_075: f32 = 0.209;

/// Composite of three layers at alpha 0.1: `1 - (1 - 0.1)^3`. See
/// [`ALPHA_THREE_LAYERS_075`].
const ALPHA_THREE_LAYERS_10: f32 = 0.271;

/// A `text-shadow-{size}` scale entry, already collapsed to the single
/// unblurred layer `TextShadow` can represent.
///
/// The collapse takes the largest y-offset among the CSS layers (which is
/// also the most blurred one in every Tailwind stack) and composites the
/// alphas.
pub struct TextShadowScale {
    x: f32,
    y: f32,
    alpha: f32,
}

/// The `text-shadow-*` scale (`theme.css:425-431`).
///
/// There is deliberately no bare `text-shadow`: `theme.css` defines no
/// `--text-shadow:` key, so it is not a real Tailwind class.
const TEXT_SHADOW_SCALES: &[(&str, TextShadowScale)] = &[
    // `0px 1px 0px rgb(0 0 0 / 0.15)` — exact, nothing is lost.
    (
        "2xs",
        TextShadowScale {
            x: 0.0,
            y: 1.0,
            alpha: 0.15,
        },
    ),
    // `0px 1px 1px rgb(0 0 0 / 0.2)` — drops a 1px blur.
    (
        "xs",
        TextShadowScale {
            x: 0.0,
            y: 1.0,
            alpha: 0.2,
        },
    ),
    // `0px 1px 0px, 0px 1px 1px, 0px 2px 2px`, each rgb(0 0 0 / 0.075).
    (
        "sm",
        TextShadowScale {
            x: 0.0,
            y: 2.0,
            alpha: ALPHA_THREE_LAYERS_075,
        },
    ),
    // `0px 1px 1px, 0px 1px 2px, 0px 2px 4px`, each rgb(0 0 0 / 0.1).
    (
        "md",
        TextShadowScale {
            x: 0.0,
            y: 2.0,
            alpha: ALPHA_THREE_LAYERS_10,
        },
    ),
    // `0px 1px 2px, 0px 3px 2px, 0px 4px 8px`, each rgb(0 0 0 / 0.1).
    (
        "lg",
        TextShadowScale {
            x: 0.0,
            y: 4.0,
            alpha: ALPHA_THREE_LAYERS_10,
        },
    ),
];

fn box_shadow_scale(name: &str) -> Option<&'static BoxShadowScale> {
    BOX_SHADOW_SCALES
        .iter()
        .find(|(scale, _)| *scale == name)
        .map(|(_, scale)| scale)
}

fn text_shadow_scale(name: &str) -> Option<&'static TextShadowScale> {
    TEXT_SHADOW_SCALES
        .iter()
        .find(|(scale, _)| *scale == name)
        .map(|(_, scale)| scale)
}

/// Applies bare `shadow`, the v4 alias for `shadow-sm`.
pub fn set_bare_box_shadow(styles: &mut Styles) {
    styles.box_shadow = box_shadow_scale(BARE_BOX_SHADOW);
    styles.box_shadow_alpha = None;
}

/// Handles every shadow-family class, or returns `None` if `class` is not one.
///
/// # This must run before the rest of the dispatcher
///
/// Two prefix collisions are real, and both fail silently — as a misleading
/// "invalid value" error rather than a missing feature:
///
/// - `inset-shadow-*` is swallowed by the `inset-` entry of
///   `LENGTH_FAMILIES`, so this has to precede the whole loop;
/// - `text-shadow-*` is swallowed by the `text-` handler, which routes it
///   into the font-size/color parser.
///
/// It also owns the `ring-*` rejections, because CSS implements rings as box
/// shadows and `inset-ring-*` has the same `inset-` collision.
pub fn try_shadow(styles: &mut Styles, class: &str) -> Option<Result<(), String>> {
    if class == "shadow-inner" || class.starts_with("inset-shadow") {
        return Some(Err(format!(
            "unsupported class `{class}`: Bevy's `ShadowStyle` has no inset flag, \
             so inset shadows cannot be drawn; did you mean `shadow-xs`?"
        )));
    }
    if class.starts_with("drop-shadow") {
        let mut message = format!(
            "unsupported class `{class}`: Bevy UI has no filter pipeline, \
             so `drop-shadow-*` cannot be drawn"
        );
        // `drop-shadow-lg` -> `shadow-lg`, but only when that really exists.
        if let Some(outset) = class.strip_prefix("drop-")
            && outset
                .strip_prefix("shadow-")
                .and_then(box_shadow_scale)
                .is_some()
        {
            message.push_str(&format!("; did you mean `{outset}`?"));
        }
        return Some(Err(message));
    }
    if class == "ring" || class.starts_with("ring-") || class.starts_with("inset-ring") {
        return Some(Err(format!(
            "unsupported class `{class}`: CSS implements rings as box shadows, \
             which Bevy has no equivalent for; use `outline-*`, which maps onto \
             `bevy::ui::Outline`"
        )));
    }
    if class == "text-shadow" {
        return Some(Err(format!(
            "unsupported class `{class}`: Tailwind has no bare `text-shadow`; \
             name a size, e.g. `text-shadow-md`"
        )));
    }
    if let Some(value) = class.strip_prefix("text-shadow-") {
        return Some(text_shadow_value(styles, class, value));
    }
    if let Some(value) = class.strip_prefix("shadow-") {
        return Some(box_shadow_value(styles, class, value));
    }
    None
}

fn box_shadow_value(styles: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    reject_color_keyword(class, value)?;
    if let Some((scale, alpha)) = size_and_alpha(class, value, box_shadow_scale)? {
        styles.box_shadow = Some(scale);
        styles.box_shadow_alpha = alpha;
        return Ok(());
    }
    match parse_color(value) {
        Some(color) => {
            styles.box_shadow_color = Some(color);
            Ok(())
        }
        None => Err(invalid_value(class, value)),
    }
}

fn text_shadow_value(styles: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    reject_color_keyword(class, value)?;
    if value == "none" {
        // Unlike `BoxShadow`, `TextShadow` has no inert value: the text
        // extractor has no fully-transparent early-out, so a
        // `Color::NONE` shadow would still cost per-glyph work. "None" is
        // therefore the *absence* of the component.
        styles.text_shadow = None;
        styles.text_shadow_alpha = None;
        return Ok(());
    }
    if let Some((scale, alpha)) = size_and_alpha(class, value, text_shadow_scale)? {
        styles.text_shadow = Some(scale);
        styles.text_shadow_alpha = alpha;
        return Ok(());
    }
    match parse_color(value) {
        Some(color) => {
            styles.text_shadow_color = Some(color);
            Ok(())
        }
        None => Err(invalid_value(class, value)),
    }
}

/// Splits a size class's optional alpha modifier (`shadow-lg/25`) and looks
/// the size up.
///
/// `Ok(None)` means "not a size at all" — the caller then tries a color.
fn size_and_alpha<T>(
    class: &str,
    value: &str,
    lookup: fn(&str) -> Option<&'static T>,
) -> Result<Option<(&'static T, Option<f32>)>, String> {
    let (name, modifier) = match value.rsplit_once('/') {
        Some((name, modifier)) => (name, Some(modifier)),
        None => (value, None),
    };
    let Some(scale) = lookup(name) else {
        return Ok(None);
    };
    let alpha = match modifier {
        Some(modifier) => {
            Some(parse_alpha(modifier).ok_or_else(|| invalid_value(class, modifier))?)
        }
        None => None,
    };
    Ok(Some((scale, alpha)))
}

fn reject_color_keyword(class: &str, value: &str) -> Result<(), String> {
    if matches!(value, "current" | "inherit") {
        return Err(format!(
            "unsupported class `{class}`: Bevy has no `currentColor` or `inherit`; \
             name a color explicitly"
        ));
    }
    Ok(())
}

fn invalid_value(class: &str, value: &str) -> String {
    format!("invalid value `{value}` in class `{class}`")
}

/// Emits `bevy::ui::BoxShadow`, or `None` when no size class was named.
///
/// A lone `shadow-{color}` emitting nothing is faithful to Tailwind, whose
/// color utility writes only `--tw-shadow-color` and no `box-shadow`
/// declaration.
pub fn box_shadow_tokens(styles: &Styles) -> Option<TokenStream> {
    let scale = styles.box_shadow?;
    if scale.layers.is_empty() {
        // `shadow-none`. The empty component is a real, inert value — the
        // renderer skips an empty `BoxShadow` before doing any work — and
        // keeping it (rather than emitting nothing) is what will let a
        // future `hover:shadow-none` revert without removing a component.
        return Some(quote!(::bevy::ui::BoxShadow(::std::vec::Vec::new())));
    }
    let color = resolve_color(
        styles.box_shadow_color.as_ref(),
        styles.box_shadow_alpha,
        scale.alpha,
    )
    .to_color_tokens();
    // Reversed: Bevy draws the `Vec` back-to-front, CSS paints the
    // first-listed layer on top.
    let layers = scale.layers.iter().rev().map(|&(x, y, blur, spread)| {
        let x_offset = px(x);
        let y_offset = px(y);
        let blur_radius = px(blur / 2.0);
        let spread_radius = px(spread * 2.0);
        // All five fields are written out on purpose. `ShadowStyle`'s
        // `Default` is *not* zeroed — it is `Percent(20)`/`Percent(20)`/
        // `ZERO`/`Percent(10)` — so a `..ShadowStyle::default()` spread, of
        // the kind `Styles` uses freely for `UiRect` and `BorderRadius`,
        // would silently produce viewport-relative shadows here.
        quote!(::bevy::ui::ShadowStyle {
            color: #color,
            x_offset: #x_offset,
            y_offset: #y_offset,
            spread_radius: #spread_radius,
            blur_radius: #blur_radius,
        })
    });
    Some(quote!(::bevy::ui::BoxShadow(::std::vec![#(#layers),*])))
}

/// Emits `bevy::ui::widget::TextShadow`, or `None` when no size class was
/// named.
pub fn text_shadow_tokens(styles: &Styles) -> Option<TokenStream> {
    let scale = styles.text_shadow?;
    let color = resolve_color(
        styles.text_shadow_color.as_ref(),
        styles.text_shadow_alpha,
        scale.alpha,
    )
    .to_color_tokens();
    let (x, y) = (scale.x, scale.y);
    // `TextShadow` lives in `bevy::ui::widget` — not in `bevy::text`, and not
    // at the `bevy::ui` root, which re-exports only `TextNodeFlags` from
    // `widget`. Both fields are written out: `TextShadow::default()` is
    // `Vec2::splat(4.0)`, so it must never be spread either.
    Some(quote!(::bevy::ui::widget::TextShadow {
        offset: ::bevy::math::Vec2::new(#x, #y),
        color: #color,
    }))
}

/// The shadow's color with its alpha resolved.
///
/// Precedence follows Tailwind, whose color utility applies the alpha the
/// size utility recorded: the color's own modifier (`shadow-red-500/40`)
/// wins over the size's (`shadow-lg/25`), which wins over the scale default.
fn resolve_color(color: Option<&ColorValue>, size: Option<f32>, scale: f32) -> ColorValue {
    match color {
        Some(color) => ColorValue {
            kind: color.kind.clone(),
            alpha: Some(color.alpha.or(size).unwrap_or(scale)),
        },
        // Every Tailwind shadow is `rgb(0 0 0 / a)` by default.
        None => ColorValue {
            kind: ColorKind::Black,
            alpha: Some(size.unwrap_or(scale)),
        },
    }
}

/// Shadow lengths are always pixels: Bevy resolves a percentage blur or
/// spread against the node's *width*, which would tie the shadow's size to
/// the node's.
fn px(value: f32) -> TokenStream {
    Length::Px(value).to_val_tokens()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::apply_class;

    fn expand(classes: &str) -> String {
        let mut styles = Styles::default();
        for class in classes.split_whitespace() {
            apply_class(&mut styles, class).expect(classes);
        }
        crate::style::bundle_tokens(styles.into_components()).to_string()
    }

    fn error(class: &str) -> String {
        let mut styles = Styles::default();
        apply_class(&mut styles, class).unwrap_err()
    }

    #[test]
    fn bare_shadow_is_shadow_sm() {
        assert_eq!(expand("shadow"), expand("shadow-sm"));
    }

    #[test]
    fn size_and_color_are_order_independent() {
        assert_eq!(
            expand("shadow-lg shadow-red-500"),
            expand("shadow-red-500 shadow-lg")
        );
        assert_eq!(
            expand("text-shadow-md text-shadow-sky-300"),
            expand("text-shadow-sky-300 text-shadow-md")
        );
    }

    #[test]
    fn a_lone_shadow_color_emits_nothing() {
        assert_eq!(expand("shadow-red-500"), "()");
        assert_eq!(expand("text-shadow-red-500"), "()");
    }

    #[test]
    fn text_shadow_none_removes_the_component() {
        assert_eq!(expand("text-shadow-lg text-shadow-none"), "()");
        assert_eq!(
            expand("text-shadow-none text-shadow-lg"),
            expand("text-shadow-lg")
        );
    }

    #[test]
    fn a_later_size_replaces_the_earlier_size_and_its_modifier() {
        assert_eq!(expand("shadow-lg/25 shadow-md"), expand("shadow-md"));
        assert_ne!(expand("shadow-lg/25"), expand("shadow-lg"));
    }

    /// Both rejections and both accepted families have to be recognized here
    /// rather than by a later handler; `inset-shadow-*` and `inset-ring-*`
    /// are the ones the `inset-` length family would otherwise swallow, and
    /// `text-shadow-*` is the one the `text-` handler would.
    #[test]
    fn rejected_families_name_the_bevy_limitation() {
        for (class, needle) in [
            ("shadow-inner", "inset"),
            ("inset-shadow-sm", "inset"),
            ("drop-shadow-lg", "filter"),
            ("ring-2", "outline"),
            ("inset-ring-2", "outline"),
            ("shadow-current", "currentColor"),
            ("text-shadow-inherit", "currentColor"),
            ("text-shadow", "bare `text-shadow`"),
        ] {
            let message = error(class);
            assert!(
                message.contains(needle),
                "`{class}` should mention `{needle}`: {message}"
            );
            assert!(
                !message.contains("invalid value"),
                "`{class}` fell through to a generic error: {message}"
            );
        }
    }

    #[test]
    fn drop_shadow_suggests_the_outset_equivalent() {
        assert!(error("drop-shadow-lg").contains("did you mean `shadow-lg`?"));
        // `drop-shadow-4xl` has no `shadow-*` twin, so there is nothing to
        // suggest.
        assert!(!error("drop-shadow-4xl").contains("did you mean"));
    }

    #[test]
    fn a_bad_shadow_value_reports_it() {
        assert!(error("shadow-3xl").contains("`3xl`"));
        assert!(error("shadow-lg/nope").contains("`nope`"));
        assert!(error("text-shadow-xl").contains("`xl`"));
    }
}
