//! The `transition-*`, `duration-*`, `delay-*` and `ease-*` families.
//!
//! Four independent slots that add up to one `bevy_tailwind::Transition`:
//! which property groups travel, how long they take, how long they wait first,
//! and the curve they follow. Naming any one of them is enough to emit the
//! whole thing -- the rest come from Tailwind's defaults, 150ms and
//! `ease-in-out` (`theme.css:492-493`) -- but naming *only* the timing is a
//! compile error, because a duration with no property list is a no-op upstream
//! and a silent one here.
//!
//! Durations are plain milliseconds. Tailwind v4 has no `duration-75`-style
//! scale: the numbers in its editor suggestions are suggestions, and the
//! utility takes any positive integer (`utilities.ts:4863-4865`).

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::style::Styles;
use crate::values::{arbitrary, parse_number};

/// What `transition-*` says about *which* properties travel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransitionProps {
    /// `transition-none` -- named, and deliberately empty.
    None,
    /// A `bevy_tailwind::PropMask` associated constant, e.g. `COLORS`.
    Mask(&'static str),
}

/// A timing function, as the runtime spells it.
#[derive(Clone, PartialEq, Debug)]
pub enum Easing {
    /// `ease-linear`.
    Linear,
    /// A `bevy_tailwind::Easing` associated constant, e.g. `EASE_IN_OUT`.
    Named(&'static str),
    /// `ease-[cubic-bezier(a,b,c,d)]`, kept as its four control-point
    /// coordinates; the runtime's `const fn` turns them into coefficients.
    Bezier(f32, f32, f32, f32),
    /// `ease-[bevy:<Variant>]`, an escape hatch onto Bevy's own easing library.
    Function(String),
}

impl Easing {
    fn to_tokens(&self, krate: &TokenStream) -> TokenStream {
        match self {
            Easing::Linear => quote!(#krate::Easing::Linear),
            Easing::Named(name) => {
                let name = format_ident!("{name}");
                quote!(#krate::Easing::#name)
            }
            Easing::Bezier(x1, y1, x2, y2) => {
                quote!(#krate::Easing::cubic_bezier(#x1, #y1, #x2, #y2))
            }
            Easing::Function(variant) => {
                let variant = format_ident!("{variant}");
                quote!(#krate::Easing::Function(::bevy::math::curve::EaseFunction::#variant))
            }
        }
    }
}

/// Tailwind's default duration and timing function, `theme.css:492-493`.
const DEFAULT_DURATION: f32 = 0.15;
const DEFAULT_EASING: Easing = Easing::Named("EASE_IN_OUT");

/// The default duration, unless a `--default-transition-duration` theme
/// token says otherwise. [`check`] validates this before [`tokens`] reads it.
fn default_duration() -> Result<f32, String> {
    match crate::theme::token("default-transition-duration") {
        Some(Ok(value)) => parse_time(&value).ok_or_else(|| {
            format!(
                "theme token `--default-transition-duration` has unsupported value \
                 `{value}`; expected a CSS time like `200ms` or `0.2s`"
            )
        }),
        Some(Err(why)) => Err(why),
        None => Ok(DEFAULT_DURATION),
    }
}

/// The default curve, unless a `--default-transition-timing-function` theme
/// token says otherwise. [`check`] validates this before [`tokens`] reads it.
fn default_easing() -> Result<Easing, String> {
    match crate::theme::token("default-transition-timing-function") {
        Some(Ok(value)) => easing_value(&value).map_err(|why| {
            format!(
                "theme token `--default-transition-timing-function` has unsupported \
                 value `{value}`: {why}"
            )
        }),
        Some(Err(why)) => Err(why),
        None => Ok(DEFAULT_EASING),
    }
}

/// Applies a `transition-*` / `duration-*` / `delay-*` / `ease-*` class, or
/// returns `None` if `class` belongs to some other family.
pub fn try_transition(styles: &mut Styles, class: &str) -> Option<Result<(), String>> {
    if class == "transition" {
        // Bare `transition` transitions everything paint-like.
        styles.transition = Some(TransitionProps::Mask("DEFAULT"));
        return Some(Ok(()));
    }
    if let Some(value) = class.strip_prefix("transition-") {
        return Some(transition_value(styles, class, value));
    }
    if let Some(value) = class.strip_prefix("duration-") {
        return Some(seconds(class, value).map(|seconds| styles.duration = Some(seconds)));
    }
    if let Some(value) = class.strip_prefix("delay-") {
        return Some(seconds(class, value).map(|seconds| styles.delay = Some(seconds)));
    }
    if let Some(value) = class.strip_prefix("ease-") {
        return Some(easing(class, value).map(|easing| styles.easing = Some(easing)));
    }
    None
}

fn transition_value(styles: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    let mask = match value {
        "none" => {
            styles.transition = Some(TransitionProps::None);
            return Ok(());
        }
        "all" => "ALL",
        "colors" => "COLORS",
        // Bevy 0.19 has no opacity concept, and no slot reports this group, so
        // the class parses and then covers nothing. It is accepted rather than
        // rejected because the alternative -- a hard error on a class that is
        // merely inert -- would break class strings shared with a stylesheet.
        "opacity" => "OPACITY",
        // Likewise inert for now: shadow stacks own a `Vec`, so `hover:shadow-*`
        // is rejected up front and no shadow slot ever reaches a variant table.
        "shadow" => "SHADOW",
        "transform" => {
            return Err(format!(
                "unsupported class `{class}`: there is nothing to transform yet — it needs \
                 `scale-*` / `rotate-*` / `translate-*` utilities, which bevy_tailwind does \
                 not have (unimplemented)"
            ));
        }
        "discrete" | "normal" => {
            return Err(format!(
                "unsupported class `{class}`: `transition-behavior` is about interpolating \
                 discrete CSS properties, which has no Bevy equivalent"
            ));
        }
        _ => return Err(invalid_value(class, value)),
    };
    styles.transition = Some(TransitionProps::Mask(mask));
    Ok(())
}

/// A `duration-*` or `delay-*` value, in seconds.
///
/// Bare values are whole milliseconds, matching upstream's `${value}ms`.
/// Arbitrary values take a CSS time unit, and a unitless one is read as
/// milliseconds so that `duration-[250]` and `duration-250` agree.
fn seconds(class: &str, value: &str) -> Result<f32, String> {
    // `duration-initial` resets the duration, which leaves the property with no
    // travel time at all -- an instant write.
    if value == "initial" {
        return Ok(0.0);
    }
    if let Some(inner) = arbitrary(value) {
        return parse_time(inner).ok_or_else(|| {
            format!(
                "invalid value `{inner}` in class `{class}`: expected a CSS time, \
                 e.g. `[250ms]` or `[0.25s]`"
            )
        });
    }
    match value.parse::<u32>() {
        Ok(milliseconds) => Ok(milliseconds as f32 / 1000.0),
        Err(_) => Err(format!(
            "invalid value `{value}` in class `{class}`: expected a whole number of \
             milliseconds (e.g. `150`) or an arbitrary time (e.g. `[0.25s]`)"
        )),
    }
}

/// `250ms`, `0.25s`, or a unitless number of milliseconds.
fn parse_time(value: &str) -> Option<f32> {
    // `ms` first: it also ends in `s`.
    if let Some(number) = value.strip_suffix("ms") {
        return parse_number(number).map(|ms| ms / 1000.0);
    }
    if let Some(number) = value.strip_suffix('s') {
        return parse_number(number);
    }
    parse_number(value).map(|ms| ms / 1000.0)
}

fn easing(class: &str, value: &str) -> Result<Easing, String> {
    // `--ease-*` theme tokens shadow the built-in names and add new ones
    // (`--ease-snappy: cubic-bezier(0.2, 0, 0, 1)` enables `ease-snappy`).
    if let Some(resolved) = crate::theme::token(&format!("ease-{value}")) {
        let token = resolved?;
        return easing_value(&token).map_err(|why| {
            format!("theme token `--ease-{value}` has unsupported value `{token}`: {why}")
        });
    }
    match value {
        "linear" => return Ok(Easing::Linear),
        "in" => return Ok(Easing::Named("EASE_IN")),
        "out" => return Ok(Easing::Named("EASE_OUT")),
        "in-out" => return Ok(Easing::Named("EASE_IN_OUT")),
        // `--tw-ease: initial` falls back to the CSS `ease` keyword, which is
        // cubic-bezier(0.25, 0.1, 0.25, 1) -- a different curve from Tailwind's
        // own `ease-in-out`, despite the similar description.
        "initial" => return Ok(Easing::Named("EASE")),
        _ => {}
    }
    let Some(inner) = arbitrary(value) else {
        return Err(invalid_value(class, value));
    };
    if let Some(variant) = inner.strip_prefix("bevy:") {
        return bevy_easing_value(variant)
            .map_err(|why| format!("invalid value `bevy:{variant}` in class `{class}`: {why}"));
    }
    let Some(arguments) = inner
        .strip_prefix("cubic-bezier(")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return Err(format!(
            "invalid value `{inner}` in class `{class}`: expected \
             `[cubic-bezier(x1,y1,x2,y2)]` or `[bevy:<EaseFunction variant>]`"
        ));
    };
    cubic_bezier(arguments)
        .map_err(|why| format!("invalid value `{inner}` in class `{class}`: {why}"))
}

/// An easing as a theme token spells it: a CSS keyword, `cubic-bezier(...)`,
/// or the `bevy:` escape hatch.
fn easing_value(value: &str) -> Result<Easing, String> {
    match value {
        "linear" => return Ok(Easing::Linear),
        "ease" => return Ok(Easing::Named("EASE")),
        "ease-in" => return Ok(Easing::Named("EASE_IN")),
        "ease-out" => return Ok(Easing::Named("EASE_OUT")),
        "ease-in-out" => return Ok(Easing::Named("EASE_IN_OUT")),
        _ => {}
    }
    if let Some(variant) = value.strip_prefix("bevy:") {
        return bevy_easing_value(variant);
    }
    match value
        .strip_prefix("cubic-bezier(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(arguments) => cubic_bezier(arguments),
        None => Err(
            "expected a CSS easing keyword, `cubic-bezier(x1,y1,x2,y2)`, or \
             `bevy:<EaseFunction variant>`"
                .to_string(),
        ),
    }
}

fn cubic_bezier(arguments: &str) -> Result<Easing, String> {
    // Tailwind writes spaces in an arbitrary value as `_`, and a class string
    // is split on whitespace, so both separators are stripped here.
    let points: Vec<&str> = arguments
        .split(',')
        .map(|point| point.trim_matches(|c: char| c.is_whitespace() || c == '_'))
        .collect();
    let &[x1, y1, x2, y2] = points.as_slice() else {
        return Err(format!(
            "cubic-bezier takes exactly four numbers, got {}",
            points.len()
        ));
    };
    let mut parsed = [0.0; 4];
    for (slot, point) in parsed.iter_mut().zip([x1, y1, x2, y2]) {
        *slot = parse_signed_number(point)
            .ok_or_else(|| format!("expected a number, got `{point}`"))?;
    }
    let [x1, y1, x2, y2] = parsed;
    // The x coordinates are the *time* axis, which CSS requires to stay inside
    // the animation. The y coordinates are free, and overshooting them on
    // purpose is how a bezier bounces.
    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
        return Err(
            "the x coordinates of a cubic-bezier are times and must be within 0..=1".to_string(),
        );
    }
    Ok(Easing::Bezier(x1, y1, x2, y2))
}

/// A signed decimal: cubic-bezier control points may pull below zero.
fn parse_signed_number(value: &str) -> Option<f32> {
    match value.strip_prefix('-') {
        Some(rest) => parse_number(rest).map(|number| -number),
        None => parse_number(value),
    }
}

/// Every fieldless `bevy::math::curve::EaseFunction` variant.
///
/// A closed list on purpose: `EaseFunction` is `#[non_exhaustive]`, so this is
/// the only way to know a name will compile. `Steps` and `Elastic` are left out
/// because they take arguments.
const BEVY_EASINGS: &[&str] = &[
    "Linear",
    "QuadraticIn",
    "QuadraticOut",
    "QuadraticInOut",
    "CubicIn",
    "CubicOut",
    "CubicInOut",
    "QuarticIn",
    "QuarticOut",
    "QuarticInOut",
    "QuinticIn",
    "QuinticOut",
    "QuinticInOut",
    "SmoothStepIn",
    "SmoothStepOut",
    "SmoothStep",
    "SmootherStepIn",
    "SmootherStepOut",
    "SmootherStep",
    "SineIn",
    "SineOut",
    "SineInOut",
    "CircularIn",
    "CircularOut",
    "CircularInOut",
    "ExponentialIn",
    "ExponentialOut",
    "ExponentialInOut",
    "ElasticIn",
    "ElasticOut",
    "ElasticInOut",
    "BackIn",
    "BackOut",
    "BackInOut",
    "BounceIn",
    "BounceOut",
    "BounceInOut",
];

fn bevy_easing_value(variant: &str) -> Result<Easing, String> {
    match BEVY_EASINGS.iter().find(|known| **known == variant) {
        Some(known) => Ok(Easing::Function((*known).to_string())),
        None => Err(
            "expected a fieldless `EaseFunction` variant, e.g. `bevy:SmoothStep`, \
             `bevy:BackOut` or `bevy:ElasticInOut`"
                .to_string(),
        ),
    }
}

/// Rejects timing classes that describe a transition nobody turned on.
///
/// Upstream, `duration-200` with no `transition-*` sets a duration on a
/// property list of `none` -- legal, and completely inert. Here it is a compile
/// error instead, because the whole point of resolving classes at compile time
/// is that a class which cannot do anything says so.
pub fn check(styles: &Styles) -> Result<(), String> {
    // A transition that will emit fills unset slots from the defaults, and
    // the defaults may come from theme tokens -- validate them here, where
    // there is a `Result` to carry the reason.
    if emits(styles) {
        if styles.duration.is_none() {
            default_duration()?;
        }
        if styles.easing.is_none() {
            default_easing()?;
        }
    }
    if styles.transition.is_some() {
        return Ok(());
    }
    let named: Vec<&str> = [
        ("`duration-*`", styles.duration.is_some()),
        ("`delay-*`", styles.delay.is_some()),
        ("`ease-*`", styles.easing.is_some()),
    ]
    .into_iter()
    .filter_map(|(name, set)| set.then_some(name))
    .collect();
    if named.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} only describes a transition; nothing here turns one on, so it would have no \
         effect — add a `transition-*` class, e.g. `transition-colors`",
        named.join(" and ")
    ))
}

/// Whether [`tokens`] will emit anything, without building it.
///
/// Kept separate so that the decision to emit a `TwStyle` at all can be made
/// before the runtime crate's path is resolved, which costs a manifest read.
pub fn emits(styles: &Styles) -> bool {
    matches!(styles.transition, Some(TransitionProps::Mask(_)))
}

/// Emits `bevy_tailwind::Transition`, or `None` when no transition runs.
///
/// Unset slots are filled from Tailwind's defaults rather than left to the
/// runtime, so the expansion says what it does.
pub fn tokens(styles: &Styles, krate: &TokenStream) -> Option<TokenStream> {
    let TransitionProps::Mask(mask) = styles.transition? else {
        return None;
    };
    let mask = format_ident!("{mask}");
    // `check` already rejected broken default tokens, so the fallbacks here
    // are unreachable in a successful expansion.
    let duration = styles
        .duration
        .unwrap_or_else(|| default_duration().unwrap_or(DEFAULT_DURATION));
    let delay = styles.delay.unwrap_or(0.0);
    let easing = styles
        .easing
        .clone()
        .unwrap_or_else(|| default_easing().unwrap_or(DEFAULT_EASING))
        .to_tokens(krate);
    Some(quote!(#krate::Transition {
        properties: #krate::PropMask::#mask,
        duration: #duration,
        delay: #delay,
        easing: #easing,
    }))
}

fn invalid_value(class: &str, value: &str) -> String {
    format!("invalid value `{value}` in class `{class}`")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::apply_class;

    fn styles(classes: &str) -> Styles {
        let mut styles = Styles::default();
        for class in classes.split_whitespace() {
            apply_class(&mut styles, class).expect(classes);
        }
        styles
    }

    fn error(class: &str) -> String {
        let mut styles = Styles::default();
        apply_class(&mut styles, class).unwrap_err()
    }

    #[test]
    fn every_property_list_maps_to_a_mask() {
        for (class, mask) in [
            ("transition", "DEFAULT"),
            ("transition-all", "ALL"),
            ("transition-colors", "COLORS"),
            ("transition-opacity", "OPACITY"),
            ("transition-shadow", "SHADOW"),
        ] {
            assert_eq!(
                styles(class).transition,
                Some(TransitionProps::Mask(mask)),
                "{class}"
            );
        }
        assert_eq!(
            styles("transition-none").transition,
            Some(TransitionProps::None)
        );
        // Named, so the timing classes are happy -- and still emits nothing.
        assert!(tokens(&styles("transition-none duration-200"), &quote!(::krate)).is_none());
    }

    #[test]
    fn durations_and_delays_are_milliseconds() {
        assert_eq!(styles("transition duration-150").duration, Some(0.15));
        assert_eq!(styles("transition duration-0").duration, Some(0.0));
        assert_eq!(styles("transition duration-1000").duration, Some(1.0));
        assert_eq!(styles("transition duration-initial").duration, Some(0.0));
        assert_eq!(styles("transition delay-75").delay, Some(0.075));
        // Arbitrary values carry a unit, or default to milliseconds.
        assert_eq!(styles("transition duration-[250ms]").duration, Some(0.25));
        assert_eq!(styles("transition duration-[0.25s]").duration, Some(0.25));
        assert_eq!(styles("transition duration-[.5s]").duration, Some(0.5));
        assert_eq!(styles("transition duration-[250]").duration, Some(0.25));
        assert_eq!(styles("transition delay-[1s]").delay, Some(1.0));
        // Last one wins, as everywhere else.
        assert_eq!(
            styles("transition duration-100 duration-300").duration,
            Some(0.3)
        );
    }

    #[test]
    fn the_named_curves_resolve_to_runtime_constants() {
        assert_eq!(
            styles("transition ease-linear").easing,
            Some(Easing::Linear)
        );
        assert_eq!(
            styles("transition ease-in").easing,
            Some(Easing::Named("EASE_IN"))
        );
        assert_eq!(
            styles("transition ease-out").easing,
            Some(Easing::Named("EASE_OUT"))
        );
        assert_eq!(
            styles("transition ease-in-out").easing,
            Some(Easing::Named("EASE_IN_OUT"))
        );
        // `initial` is CSS's `ease`, not Tailwind's `ease-in-out`.
        assert_eq!(
            styles("transition ease-initial").easing,
            Some(Easing::Named("EASE"))
        );
    }

    #[test]
    fn arbitrary_easings_parse_both_forms() {
        assert_eq!(
            styles("transition ease-[cubic-bezier(0.68,-0.55,0.27,1.55)]").easing,
            Some(Easing::Bezier(0.68, -0.55, 0.27, 1.55)),
            "control points may overshoot on the value axis"
        );
        // Underscores are Tailwind's spaces inside an arbitrary value.
        assert_eq!(
            styles("transition ease-[cubic-bezier(0.4,_0,_0.2,_1)]").easing,
            Some(Easing::Bezier(0.4, 0.0, 0.2, 1.0))
        );
        assert_eq!(
            styles("transition ease-[bevy:ElasticOut]").easing,
            Some(Easing::Function("ElasticOut".to_string()))
        );
    }

    #[test]
    fn defaults_fill_what_no_class_named() {
        let expansion = tokens(&styles("transition-colors"), &quote!(::krate))
            .expect("a named property list emits a transition")
            .to_string();
        assert!(
            expansion.contains(":: krate :: PropMask :: COLORS"),
            "{expansion}"
        );
        assert!(expansion.contains("duration : 0.15f32"), "{expansion}");
        assert!(expansion.contains("delay : 0f32"), "{expansion}");
        assert!(
            expansion.contains(":: krate :: Easing :: EASE_IN_OUT"),
            "{expansion}"
        );
    }

    #[test]
    fn rejections_name_the_reason() {
        for (class, needle) in [
            ("transition-transform", "unimplemented"),
            ("transition-transform", "scale-*"),
            ("transition-discrete", "no Bevy equivalent"),
            ("transition-normal", "no Bevy equivalent"),
            ("transition-wibble", "invalid value"),
            ("duration-abc", "whole number of milliseconds"),
            ("duration-[fast]", "expected a CSS time"),
            ("delay-abc", "whole number of milliseconds"),
            ("ease-wibble", "invalid value"),
            ("ease-[cubic-bezier(0.4,0)]", "exactly four numbers"),
            ("ease-[cubic-bezier(0.4,0,x,1)]", "expected a number"),
            ("ease-[cubic-bezier(2,0,0.2,1)]", "must be within 0..=1"),
            ("ease-[bevy:Wibble]", "fieldless"),
        ] {
            let message = error(class);
            assert!(
                message.contains(needle),
                "`{class}` should mention `{needle}`: {message}"
            );
        }
    }

    /// Timing with no property list is inert upstream and an error here.
    #[test]
    fn timing_without_a_transition_is_an_error() {
        assert!(check(&styles("bg-red-500")).is_ok());
        assert!(check(&styles("transition-colors duration-200")).is_ok());
        assert!(check(&styles("transition-none duration-200")).is_ok());
        let message = check(&styles("duration-200 delay-75")).unwrap_err();
        assert!(message.contains("`duration-*` and `delay-*`"), "{message}");
        assert!(message.contains("transition-colors"), "{message}");
        assert!(check(&styles("ease-out")).is_err());
    }
}
