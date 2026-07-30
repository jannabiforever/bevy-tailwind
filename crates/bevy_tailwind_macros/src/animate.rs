//! The `animate-*` family.
//!
//! Four named keyframe loops and an off switch. Unlike every other family in
//! the crate there is no value to parse — `animate-spin` names a whole
//! `@keyframes` block, timing function and period included — so this is a
//! lookup table with a good error message attached.
//!
//! Arbitrary animations (`animate-[wiggle_1s_ease-in-out_infinite]`) are out of
//! scope: a class string has nowhere to put the `@keyframes` body they refer
//! to, and a proc-macro has nowhere to put a whole keyframe DSL.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::style::Styles;

/// What an `animate-*` class names.
///
/// Shaped like [`TransitionProps`](crate::transition::TransitionProps) and for
/// the same reason: `animate-none` has to be *named* rather than absent, so
/// that it can override an earlier `animate-spin` in the same class string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Animation {
    /// `animate-none` — named, and deliberately nothing.
    None,
    /// A `bevy_tailwind::Animate` variant, e.g. `Spin`.
    Named(&'static str),
}

/// Applies an `animate-*` class, or returns `None` if `class` belongs to some
/// other family.
pub fn try_animate(styles: &mut Styles, class: &str) -> Option<Result<(), String>> {
    let value = class.strip_prefix("animate-")?;
    let animation = match value {
        "none" => Animation::None,
        "spin" => Animation::Named("Spin"),
        "ping" => Animation::Named("Ping"),
        "pulse" => Animation::Named("Pulse"),
        "bounce" => Animation::Named("Bounce"),
        _ => {
            return Some(Err(format!(
                "invalid value `{value}` in class `{class}`: bevy_tailwind has Tailwind's four \
                 built-in animations — `animate-spin`, `animate-ping`, `animate-pulse`, \
                 `animate-bounce` — and `animate-none`; custom `@keyframes` have nowhere to \
                 live in a class string"
            )));
        }
    };
    styles.animate = Some(animation);
    Some(Ok(()))
}

/// Whether [`tokens`] will emit anything, without building it.
///
/// Kept separate so that the decision to emit a `TwStyle` at all can be made
/// before the runtime crate's path is resolved, which costs a manifest read.
pub fn emits(styles: &Styles) -> bool {
    matches!(styles.animate, Some(Animation::Named(_)))
}

/// Emits `bevy_tailwind::Animate`, or `None` when nothing animates.
pub fn tokens(styles: &Styles, krate: &TokenStream) -> Option<TokenStream> {
    let Animation::Named(variant) = styles.animate? else {
        return None;
    };
    let variant = format_ident!("{variant}");
    Some(quote!(#krate::Animate::#variant))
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

    #[test]
    fn every_built_in_animation_maps_to_a_variant() {
        for (class, variant) in [
            ("animate-spin", "Spin"),
            ("animate-ping", "Ping"),
            ("animate-pulse", "Pulse"),
            ("animate-bounce", "Bounce"),
        ] {
            assert_eq!(
                styles(class).animate,
                Some(Animation::Named(variant)),
                "{class}"
            );
            assert_eq!(
                tokens(&styles(class), &quote!(::krate))
                    .expect(class)
                    .to_string(),
                format!(":: krate :: Animate :: {variant}")
            );
        }
    }

    /// Named, so it wins over an earlier class — and still emits nothing.
    #[test]
    fn animate_none_is_named_and_empty() {
        assert_eq!(styles("animate-none").animate, Some(Animation::None));
        assert!(!emits(&styles("animate-none")));
        assert!(tokens(&styles("animate-none"), &quote!(::krate)).is_none());
        assert_eq!(
            styles("animate-spin animate-none").animate,
            Some(Animation::None),
            "last one wins, as everywhere else"
        );
        assert!(!emits(&styles("animate-spin animate-none")));
        assert!(emits(&styles("animate-none animate-spin")));
    }

    #[test]
    fn an_unknown_animation_names_the_four_that_exist() {
        let mut styles = Styles::default();
        let message = apply_class(&mut styles, "animate-wiggle").unwrap_err();
        assert!(message.contains("animate-spin"), "{message}");
        assert!(message.contains("@keyframes"), "{message}");
    }
}
