//! Variant prefixes — the `hover:` in `hover:bg-red-500`.
//!
//! The grammar is deliberately one level deep:
//!
//! ```text
//! class   := variant? utility
//! variant := ("hover" | "active" | "focus" | "focus-visible" | "focus-within") ":"
//! ```
//!
//! Everything else a Tailwind user might type — stacked variants,
//! `group-*:` / `peer-*:`, arbitrary `[&:...]:` selectors, breakpoints — is a
//! compile error that names *why* it is not supported, rather than a generic
//! "unknown class".
//!
//! All five variants parse and emit unconditionally, whatever Cargo features
//! the caller has on. Generated code cannot see downstream features, so the
//! whole variant table has to exist in every build; `focus:` classes in a
//! build without the runtime's `focus` feature simply never fire.

use crate::class::edit_distance;

/// A state variant, mirroring `bevy_tailwind::VariantIdx`.
///
/// The discriminants are that type's, so they are also the indices into the
/// emitted `TwStyle::variants` table, in *ascending* cascade priority.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Variant {
    /// `focus-within:`
    FocusWithin = 0,
    /// `hover:`
    Hover = 1,
    /// `focus:`
    Focus = 2,
    /// `focus-visible:`
    FocusVisible = 3,
    /// `active:`
    Active = 4,
}

/// The number of [`Variant`]s, and the length of the emitted variant table.
pub const VARIANT_COUNT: usize = 5;

impl Variant {
    /// Every variant, in ascending cascade priority.
    pub const ALL: [Variant; VARIANT_COUNT] = [
        Variant::FocusWithin,
        Variant::Hover,
        Variant::Focus,
        Variant::FocusVisible,
        Variant::Active,
    ];

    /// This variant's index into the emitted `TwStyle::variants` table.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The prefix that selects this variant, without the colon.
    pub const fn prefix(self) -> &'static str {
        match self {
            Variant::FocusWithin => "focus-within",
            Variant::Hover => "hover",
            Variant::Focus => "focus",
            Variant::FocusVisible => "focus-visible",
            Variant::Active => "active",
        }
    }

    /// The name of the `const` item generated code binds this variant's slot
    /// table to.
    pub const fn const_name(self) -> &'static str {
        match self {
            Variant::FocusWithin => "FOCUS_WITHIN",
            Variant::Hover => "HOVER",
            Variant::Focus => "FOCUS",
            Variant::FocusVisible => "FOCUS_VISIBLE",
            Variant::Active => "ACTIVE",
        }
    }

    fn from_prefix(prefix: &str) -> Option<Variant> {
        Variant::ALL.into_iter().find(|v| v.prefix() == prefix)
    }
}

/// Splits a class into its optional variant prefix and the utility it styles.
///
/// `"hover:bg-red-500"` is `(Some(Hover), "bg-red-500")`; `"bg-red-500"` is
/// `(None, "bg-red-500")`.
pub fn split(class: &str) -> Result<(Option<Variant>, &str), String> {
    // An arbitrary variant is a bracketed CSS selector, and selectors contain
    // colons of their own (`[&:hover]:`) — so it is recognised whole, before
    // anything is split on the first one.
    if class.starts_with('[')
        && let Some(end) = class.find("]:")
    {
        return Err(reject_prefix(&class[..=end], class));
    }
    let Some(colon) = separator(class) else {
        return Ok((None, class));
    };
    let (prefix, utility) = (&class[..colon], &class[colon + 1..]);
    if separator(utility).is_some() {
        return Err(format!(
            "unsupported class `{class}`: variants cannot be stacked; \
             apply at most one of {}",
            variant_list()
        ));
    }
    if utility.is_empty() {
        return Err(format!(
            "invalid class `{class}`: the `{prefix}:` variant has no utility after it"
        ));
    }
    match Variant::from_prefix(prefix) {
        Some(variant) => Ok((Some(variant), utility)),
        None => Err(reject_prefix(prefix, class)),
    }
}

/// The byte offset of the colon that separates a variant from its utility, if
/// there is one.
///
/// Only a colon at bracket depth zero separates anything. An arbitrary value is
/// a slice of CSS, and CSS is full of colons — `ease-[bevy:SmoothStep]` and
/// `bg-[url(https://…)]` both carry one that means nothing to the grammar here.
fn separator(class: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, character) in class.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return Some(offset),
            _ => {}
        }
    }
    None
}

/// Why a prefix that is not one of the five is not one of the five.
fn reject_prefix(prefix: &str, class: &str) -> String {
    let unsupported = |reason: &str| {
        format!(
            "unsupported variant `{prefix}:` in `{class}`: {reason}; supported variants are {}",
            variant_list()
        )
    };

    if prefix.starts_with("group-") || prefix.starts_with("peer-") {
        return unsupported(
            "`group-*` and `peer-*` style one entity from another entity's state, \
             which needs runtime relationship tracking that bevy_tailwind does not do yet",
        );
    }
    if prefix.starts_with('[') {
        return unsupported(
            "arbitrary variants are raw CSS selectors, and Bevy UI has no selector engine \
             to run them against",
        );
    }
    if is_breakpoint(prefix) {
        return unsupported(
            "responsive breakpoints are not supported yet; they would have to re-resolve \
             a style from the window size at runtime, where every variant here is baked \
             at compile time",
        );
    }
    if prefix == "dark" || prefix == "light" {
        return unsupported("Bevy has no color-scheme setting to switch on");
    }
    if prefix == "motion-safe" || prefix == "motion-reduce" {
        return unsupported("Bevy has no reduced-motion setting to switch on");
    }
    if matches!(
        prefix,
        "disabled"
            | "enabled"
            | "checked"
            | "indeterminate"
            | "visited"
            | "target"
            | "open"
            | "required"
            | "valid"
            | "invalid"
            | "placeholder-shown"
            | "read-only"
    ) {
        return unsupported(
            "Bevy does not compute this state for UI nodes; only hover, press and \
             input focus are mirrored",
        );
    }
    if prefix.starts_with("not-")
        || prefix.starts_with("has-")
        || prefix.starts_with("aria-")
        || prefix.starts_with("data-")
        || prefix.starts_with("supports-")
    {
        return unsupported("this variant family is not supported");
    }

    let mut message = format!("unknown variant `{prefix}:` in `{class}`");
    if let Some(suggestion) = suggest(prefix) {
        message.push_str(&format!("; did you mean `{suggestion}:`?"));
    } else {
        message.push_str(&format!("; supported variants are {}", variant_list()));
    }
    message
}

/// Tailwind's default breakpoint names, plus the `min-*` / `max-*` / `@*`
/// forms that build on them.
fn is_breakpoint(prefix: &str) -> bool {
    matches!(prefix, "sm" | "md" | "lg" | "xl" | "2xl")
        || prefix.starts_with("min-")
        || prefix.starts_with("max-")
        || prefix.starts_with('@')
}

fn suggest(prefix: &str) -> Option<&'static str> {
    Variant::ALL
        .into_iter()
        .map(|variant| (edit_distance(prefix, variant.prefix()), variant.prefix()))
        .filter(|(distance, _)| *distance <= 2)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, prefix)| prefix)
}

fn variant_list() -> String {
    Variant::ALL
        .iter()
        .map(|variant| format!("`{}:`", variant.prefix()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(class: &str) -> String {
        split(class).unwrap_err()
    }

    #[test]
    fn every_variant_parses_and_keeps_its_utility() {
        for variant in Variant::ALL {
            let class = format!("{}:bg-red-500", variant.prefix());
            assert_eq!(split(&class).unwrap(), (Some(variant), "bg-red-500"));
        }
    }

    /// The longer prefixes must not be eaten by the shorter one they contain.
    #[test]
    fn focus_variants_are_told_apart() {
        assert_eq!(split("focus:bg-red-500").unwrap().0, Some(Variant::Focus));
        assert_eq!(
            split("focus-visible:bg-red-500").unwrap().0,
            Some(Variant::FocusVisible)
        );
        assert_eq!(
            split("focus-within:bg-red-500").unwrap().0,
            Some(Variant::FocusWithin)
        );
    }

    #[test]
    fn a_bare_utility_has_no_variant() {
        assert_eq!(split("bg-red-500").unwrap(), (None, "bg-red-500"));
        // A colon is the only thing that starts a variant, so hyphenated
        // class names are never mistaken for one.
        assert_eq!(split("hover-bg-red-500").unwrap().0, None);
    }

    /// A colon inside an arbitrary value is part of the value.
    #[test]
    fn brackets_hide_their_colons() {
        assert_eq!(
            split("ease-[bevy:SmoothStep]").unwrap(),
            (None, "ease-[bevy:SmoothStep]")
        );
        assert_eq!(
            split("hover:ease-[bevy:SmoothStep]").unwrap(),
            (Some(Variant::Hover), "ease-[bevy:SmoothStep]"),
            "and a real prefix in front of one still parses"
        );
        // Which is not a licence to stack: the second *separator* is what is
        // rejected, not the second colon.
        assert!(split("hover:focus:ease-[bevy:SmoothStep]").is_err());
    }

    #[test]
    fn indices_are_the_runtime_cascade_order() {
        for (index, variant) in Variant::ALL.iter().enumerate() {
            assert_eq!(variant.index(), index);
        }
        assert_eq!(Variant::FocusWithin.index(), 0);
        assert_eq!(Variant::Hover.index(), 1);
        assert_eq!(Variant::Focus.index(), 2);
        assert_eq!(Variant::FocusVisible.index(), 3);
        assert_eq!(Variant::Active.index(), 4);
    }

    /// Every rejection has to name a reason, not just refuse. A message that
    /// falls through to the generic "unknown variant" for a family we know
    /// about is the failure this pins.
    #[test]
    fn rejections_name_their_reason() {
        for (class, needle) in [
            ("hover:focus:bg-red-500", "cannot be stacked"),
            ("group-hover:bg-red-500", "relationship tracking"),
            ("peer-focus:bg-red-500", "relationship tracking"),
            ("[&:hover]:bg-red-500", "selector engine"),
            ("md:bg-red-500", "breakpoints"),
            ("2xl:bg-red-500", "breakpoints"),
            ("max-lg:bg-red-500", "breakpoints"),
            ("dark:bg-red-500", "color-scheme"),
            ("motion-reduce:bg-red-500", "reduced-motion"),
            ("disabled:bg-red-500", "does not compute this state"),
            ("has-checked:bg-red-500", "not supported"),
        ] {
            let message = error(class);
            assert!(
                message.contains(needle),
                "`{class}` should mention `{needle}`: {message}"
            );
            assert!(
                !message.contains("unknown variant"),
                "`{class}` fell through to the generic error: {message}"
            );
        }
    }

    #[test]
    fn a_misspelled_variant_is_suggested() {
        assert!(error("hovr:bg-red-500").contains("did you mean `hover:`?"));
        assert!(error("activ:bg-red-500").contains("did you mean `active:`?"));
        // Nothing close enough: list what is available instead of guessing.
        let message = error("wibble:bg-red-500");
        assert!(message.contains("unknown variant"), "{message}");
        assert!(message.contains("`hover:`"), "{message}");
    }

    #[test]
    fn a_variant_with_no_utility_is_an_error() {
        assert!(error("hover:").contains("no utility after it"));
    }
}
