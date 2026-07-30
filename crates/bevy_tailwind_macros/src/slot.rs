//! The macro's half of the runtime slot vocabulary.
//!
//! A state variant cannot carry an arbitrary style. Its values are baked into
//! a `&'static [bevy_tailwind::Set]` table, so each one has to be a `const`
//! expression of a fixed size, and the runtime has to be able to write it back
//! cheaply — which rules out anything whose component is not `PartialEq`, is
//! not `const`-constructible, or forces downstream work when it changes.
//!
//! What survives is the paint-and-edge subset: colors, border widths, corner
//! radii, the z-index, and the outline. [`Slot`] is exactly that subset of
//! `bevy_tailwind::Slot`, in the same order, and
//! [`variant_sets`] is the gate that turns everything else into a compile
//! error naming the reason.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::style::{NodeProp, Styles};
use crate::value::Value;

/// A style property a state variant can write.
///
/// The names are `bevy_tailwind::Slot`'s, spelled identically because they are
/// emitted verbatim; the discriminant order is that type's too, so a slot list
/// built here comes out in the runtime's own order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Slot {
    Background,
    BorderColorTop,
    BorderColorRight,
    BorderColorBottom,
    BorderColorLeft,
    BorderWidthTop,
    BorderWidthRight,
    BorderWidthBottom,
    BorderWidthLeft,
    RadiusTopLeft,
    RadiusTopRight,
    RadiusBottomRight,
    RadiusBottomLeft,
    TextColor,
    ZIndex,
    OutlineWidth,
    OutlineOffset,
    OutlineColor,
}

impl Slot {
    /// The runtime `Slot` variant this stands for.
    pub fn ident(self) -> proc_macro2::Ident {
        format_ident!("{self:?}")
    }
}

/// A `SlotValue`: which arm, and the expression inside it.
///
/// The arm is kept separate from the crate path so that the path — which
/// costs a manifest read to resolve — is looked up once per expansion rather
/// than once per class.
#[derive(Debug)]
pub struct SlotExpr {
    arm: &'static str,
    value: TokenStream,
}

impl SlotExpr {
    /// Renders `<krate>::SlotValue::<arm>(<value>)`.
    pub fn to_tokens(&self, krate: &TokenStream) -> TokenStream {
        let arm = format_ident!("{}", self.arm);
        let value = &self.value;
        quote!(#krate::SlotValue::#arm(#value))
    }

    fn color(value: &Value) -> Self {
        SlotExpr {
            arm: "Color",
            value: value.to_tokens(),
        }
    }

    fn val(value: &Value) -> Self {
        SlotExpr {
            arm: "Val",
            value: value.to_tokens(),
        }
    }

    fn f32(value: f32) -> Self {
        SlotExpr {
            arm: "F32",
            value: quote!(#value),
        }
    }
}

/// Border color slots, in `Styles::border_color`'s `top, right, bottom, left`
/// index order.
const BORDER_COLORS: [Slot; 4] = [
    Slot::BorderColorTop,
    Slot::BorderColorRight,
    Slot::BorderColorBottom,
    Slot::BorderColorLeft,
];

/// Border *width* slots and the `NodeProp` each reads. Note the vocabularies
/// differ: `NodeProp::BorderTop` is a width, while the color of the same edge
/// lives in `Styles::border_color`.
const BORDER_WIDTHS: [(NodeProp, Slot); 4] = [
    (NodeProp::BorderTop, Slot::BorderWidthTop),
    (NodeProp::BorderRight, Slot::BorderWidthRight),
    (NodeProp::BorderBottom, Slot::BorderWidthBottom),
    (NodeProp::BorderLeft, Slot::BorderWidthLeft),
];

const RADII: [(NodeProp, Slot); 4] = [
    (NodeProp::RadiusTopLeft, Slot::RadiusTopLeft),
    (NodeProp::RadiusTopRight, Slot::RadiusTopRight),
    (NodeProp::RadiusBottomRight, Slot::RadiusBottomRight),
    (NodeProp::RadiusBottomLeft, Slot::RadiusBottomLeft),
];

/// Every variant-able slot `styles` sets, in [`Slot`] order.
///
/// Slots `styles` leaves alone are absent rather than defaulted: a base list
/// is padded later, against the union of what the variants actually name, and
/// a variant list stays sparse.
pub fn sets(styles: &Styles) -> Vec<(Slot, SlotExpr)> {
    let mut sets = Vec::new();

    if let Some(value) = &styles.background {
        sets.push((Slot::Background, SlotExpr::color(value)));
    }
    for (side, slot) in BORDER_COLORS.into_iter().enumerate() {
        if let Some(value) = &styles.border_color[side] {
            sets.push((slot, SlotExpr::color(value)));
        }
    }
    for (prop, slot) in BORDER_WIDTHS.into_iter().chain(RADII) {
        if let Some(value) = styles.node_value(prop) {
            sets.push((slot, SlotExpr::val(value)));
        }
    }
    if let Some(value) = &styles.text_color {
        sets.push((Slot::TextColor, SlotExpr::color(value)));
    }
    // The runtime keeps `ZIndex` in the `F32` arm — integers below 2^24
    // round-trip exactly — and `z-*` only ever accumulates an `I32`.
    if let Some(Value::I32(z)) = &styles.z_index {
        sets.push((Slot::ZIndex, SlotExpr::f32(*z as f32)));
    }
    if let Some(value) = &styles.outline_width {
        sets.push((Slot::OutlineWidth, SlotExpr::val(value)));
    }
    if let Some(value) = &styles.outline_offset {
        sets.push((Slot::OutlineOffset, SlotExpr::val(value)));
    }
    if let Some(value) = &styles.outline_color {
        sets.push((Slot::OutlineColor, SlotExpr::color(value)));
    }

    sets
}

/// The slots one variant class writes, or why it cannot be used in a variant.
///
/// `class` is the whole thing (`hover:text-center`) and `utility` the part
/// after the prefix (`text-center`); `styles` is what that utility applied to
/// an otherwise empty accumulator.
pub fn variant_sets(
    styles: &Styles,
    class: &str,
    utility: &str,
) -> Result<Vec<(Slot, SlotExpr)>, String> {
    let not_variantable = |reason: &str| {
        Err(format!(
            "unsupported class `{class}`: `{utility}` cannot be used in a variant, \
             because {reason}"
        ))
    };

    // Checked by name, not by state: `text-shadow-none` *clears* a slot, so
    // it leaves nothing behind for the state checks below to notice.
    if utility == "shadow" || utility.starts_with("shadow-") || utility.starts_with("text-shadow") {
        return not_variantable(
            "`BoxShadow` owns a `Vec`, so writing it allocates, and `TextShadow` has no \
             inert value to revert to; shadow variants are deferred",
        );
    }
    if styles.transition.is_some()
        || styles.duration.is_some()
        || styles.delay.is_some()
        || styles.easing.is_some()
    {
        return not_variantable(
            "a transition belongs to the entity rather than to one of its states — it \
             describes how every state change travels, so `transition-*`, `duration-*`, \
             `delay-*` and `ease-*` go in the base classes",
        );
    }
    if styles.animate.is_some() {
        return not_variantable(
            "an animation belongs to the entity rather than to one of its states — it runs \
             on its own clock rather than in response to anything, so `animate-*` goes in \
             the base classes",
        );
    }
    if styles.text_justify.is_some() {
        return not_variantable(
            "it sets `TextLayout`, which does not implement `PartialEq`, so a write \
             could not be checked against the value already there",
        );
    }
    if styles.font_size.is_some() || styles.font_weight.is_some() || styles.font_style.is_some() {
        return not_variantable(
            "it sets `TextFont`, and any change to `TextFont` makes Bevy re-shape and \
             re-atlas the text — far too much work for a state change",
        );
    }
    if styles.visibility.is_some() {
        return not_variantable("`Visibility` is not a variant slot");
    }
    if styles.grid_row.is_set() || styles.grid_column.is_set() {
        return not_variantable("grid placement is not a variant slot");
    }
    for (prop, _) in styles.node_entries() {
        if BORDER_WIDTHS
            .iter()
            .chain(&RADII)
            .any(|(variantable, _)| *variantable == prop)
        {
            continue;
        }
        if matches!(
            prop,
            NodeProp::GridTemplateRows | NodeProp::GridTemplateColumns
        ) {
            return not_variantable(
                "grid track lists are `Vec`s, which cannot be baked into the `'static` \
                 table a variant is stored in",
            );
        }
        return not_variantable(&format!(
            "`Node::{prop:?}` is a layout property, and state variants are paint-only \
             for now — only border widths and corner radii move the layout"
        ));
    }

    let sets = sets(styles);
    if sets.is_empty() {
        return not_variantable("it sets nothing a state variant can carry");
    }
    Ok(sets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::apply_class;

    /// Applies one utility to an empty accumulator, the way the variant path
    /// does.
    fn scratch(utility: &str) -> Styles {
        let mut styles = Styles::default();
        apply_class(&mut styles, utility).expect(utility);
        styles
    }

    fn slots(utility: &str) -> Vec<Slot> {
        let styles = scratch(utility);
        variant_sets(&styles, &format!("hover:{utility}"), utility)
            .expect(utility)
            .into_iter()
            .map(|(slot, _)| slot)
            .collect()
    }

    fn rejection(utility: &str) -> String {
        let styles = scratch(utility);
        variant_sets(&styles, &format!("hover:{utility}"), utility).unwrap_err()
    }

    #[test]
    fn the_paint_subset_maps_onto_slots() {
        assert_eq!(slots("bg-red-500"), [Slot::Background]);
        assert_eq!(slots("text-red-500"), [Slot::TextColor]);
        assert_eq!(slots("z-50"), [Slot::ZIndex]);
        // Negative utilities go through the same dispatcher as anywhere else.
        assert_eq!(slots("-z-10"), [Slot::ZIndex]);
        assert_eq!(slots("-outline-offset-2"), [Slot::OutlineOffset]);
        assert_eq!(
            slots("border-sky-400"),
            [
                Slot::BorderColorTop,
                Slot::BorderColorRight,
                Slot::BorderColorBottom,
                Slot::BorderColorLeft
            ]
        );
        assert_eq!(slots("border-t-sky-400"), [Slot::BorderColorTop]);
        assert_eq!(
            slots("border-2"),
            [
                Slot::BorderWidthTop,
                Slot::BorderWidthRight,
                Slot::BorderWidthBottom,
                Slot::BorderWidthLeft
            ]
        );
        assert_eq!(
            slots("rounded-lg"),
            [
                Slot::RadiusTopLeft,
                Slot::RadiusTopRight,
                Slot::RadiusBottomRight,
                Slot::RadiusBottomLeft
            ]
        );
        assert_eq!(slots("rounded-tl-none"), [Slot::RadiusTopLeft]);
        assert_eq!(
            slots("outline-none"),
            [Slot::OutlineWidth, Slot::OutlineColor]
        );
        assert_eq!(slots("outline-offset-2"), [Slot::OutlineOffset]);
    }

    /// The side vocabularies do not line up by name — `NodeProp::BorderTop` is
    /// a width while `Styles::border_color[0]` is the top *color* — so the
    /// per-side mapping is pinned rather than trusted.
    #[test]
    fn per_side_slots_land_on_the_right_side() {
        assert_eq!(slots("border-r-red-500"), [Slot::BorderColorRight]);
        assert_eq!(slots("border-b-red-500"), [Slot::BorderColorBottom]);
        assert_eq!(slots("border-l-red-500"), [Slot::BorderColorLeft]);
        assert_eq!(
            slots("border-x-red-500"),
            [Slot::BorderColorRight, Slot::BorderColorLeft]
        );
        assert_eq!(slots("border-t-4"), [Slot::BorderWidthTop]);
        assert_eq!(slots("rounded-br-lg"), [Slot::RadiusBottomRight]);
    }

    #[test]
    fn rejections_name_the_reason() {
        for (utility, needle) in [
            ("text-center", "PartialEq"),
            ("text-xl", "re-shape"),
            ("font-bold", "re-shape"),
            ("italic", "re-shape"),
            ("grid-cols-3", "`Vec`s"),
            ("shadow-lg", "allocates"),
            ("shadow", "allocates"),
            ("text-shadow-none", "allocates"),
            ("invisible", "`Visibility`"),
            ("col-span-2", "grid placement"),
            ("w-64", "layout property"),
            ("p-4", "layout property"),
            ("flex", "layout property"),
            ("transition-colors", "belongs to the entity"),
            ("animate-spin", "own clock"),
        ] {
            let message = rejection(utility);
            assert!(
                message.contains(needle),
                "`hover:{utility}` should mention `{needle}`: {message}"
            );
            assert!(
                message.contains(&format!("hover:{utility}")),
                "`hover:{utility}` should be named in: {message}"
            );
        }
    }

    /// The generated `Slot::` path is built from the enum's own `Debug` name,
    /// so the two can never drift apart on this side. That the name also
    /// exists at runtime is what the integration tests compile against.
    #[test]
    fn slot_idents_are_the_variant_names() {
        assert_eq!(Slot::Background.ident().to_string(), "Background");
        assert_eq!(
            Slot::RadiusBottomRight.ident().to_string(),
            "RadiusBottomRight"
        );
    }
}
