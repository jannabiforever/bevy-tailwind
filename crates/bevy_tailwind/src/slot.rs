//! The style vocabulary shared by the macro and the runtime.
//!
//! One independently overridable property is one [`Slot`]; one value is one
//! [`SlotValue`]; a style is a list of [`Set`]s. State variants are baked by
//! the macro into `&'static [Set]` tables, so the whole vocabulary has to be
//! expressible in a `const` expression — that is why every value here is
//! `Copy` and every constructor is `const`.

use bevy::color::{Alpha, Color, Mix, Srgba};
use bevy::math::{Rot2, StableInterpolate, TryStableInterpolate, Vec2};
use bevy::ui::{ShadowStyle, Val};

/// One independently overridable style property.
///
/// Slots are finer-grained than components on purpose: `hover:border-t-red-500`
/// must be able to move `BorderColor::top` without disturbing the other three
/// sides, so each side is its own slot. The split mirrors
/// `bevy_tailwind_macros`' own `NodeProp`, which splits the same `UiRect`- and
/// `BorderRadius`-valued fields for the same reason.
///
/// The discriminants are the index into [`Slot::ALL`] and into the apply
/// system's scratch buffer, so **appending is safe and reordering is not**.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Slot {
    /// `BackgroundColor::0`
    Background,
    /// `BorderColor::top`
    BorderColorTop,
    /// `BorderColor::right`
    BorderColorRight,
    /// `BorderColor::bottom`
    BorderColorBottom,
    /// `BorderColor::left`
    BorderColorLeft,
    /// `Node::border::top`
    BorderWidthTop,
    /// `Node::border::right`
    BorderWidthRight,
    /// `Node::border::bottom`
    BorderWidthBottom,
    /// `Node::border::left`
    BorderWidthLeft,
    /// `Node::border_radius::top_left`
    RadiusTopLeft,
    /// `Node::border_radius::top_right`
    RadiusTopRight,
    /// `Node::border_radius::bottom_right`
    RadiusBottomRight,
    /// `Node::border_radius::bottom_left`
    RadiusBottomLeft,
    /// `TextColor::0`
    TextColor,
    /// `ZIndex::0`
    ZIndex,
    /// `Outline::width`
    OutlineWidth,
    /// `Outline::offset`
    OutlineOffset,
    /// `Outline::color`
    OutlineColor,
    /// `UiTransform::translation::x`
    TranslateX,
    /// `UiTransform::translation::y`
    TranslateY,
    /// `UiTransform::scale::x`
    ScaleX,
    /// `UiTransform::scale::y`
    ScaleY,
    /// `UiTransform::rotation`
    Rotation,
    /// `BoxShadow::0`
    ///
    /// The only slot whose write path allocates: `BoxShadow` owns a `Vec`, so
    /// a changed value costs a `clear` plus an `extend_from_slice`. Every
    /// other slot writes a `Copy` value in place.
    BoxShadow,
}

/// The number of [`Slot`] variants.
///
/// The apply system keeps one scratch entry per slot, so this is also the
/// length of that buffer.
pub const SLOT_COUNT: usize = 24;

impl Slot {
    /// Every slot, in discriminant order, so `Slot::ALL[s.index()] == s`.
    pub const ALL: [Slot; SLOT_COUNT] = [
        Slot::Background,
        Slot::BorderColorTop,
        Slot::BorderColorRight,
        Slot::BorderColorBottom,
        Slot::BorderColorLeft,
        Slot::BorderWidthTop,
        Slot::BorderWidthRight,
        Slot::BorderWidthBottom,
        Slot::BorderWidthLeft,
        Slot::RadiusTopLeft,
        Slot::RadiusTopRight,
        Slot::RadiusBottomRight,
        Slot::RadiusBottomLeft,
        Slot::TextColor,
        Slot::ZIndex,
        Slot::OutlineWidth,
        Slot::OutlineOffset,
        Slot::OutlineColor,
        Slot::TranslateX,
        Slot::TranslateY,
        Slot::ScaleX,
        Slot::ScaleY,
        Slot::Rotation,
        Slot::BoxShadow,
    ];

    /// This slot's position in [`Slot::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The transition group this slot belongs to.
    ///
    /// Tailwind's `transition-*` utilities name property *groups*, not
    /// individual properties, so this is the granularity a future
    /// `transition-colors` has to match.
    pub const fn group(self) -> PropMask {
        match self {
            Slot::Background
            | Slot::BorderColorTop
            | Slot::BorderColorRight
            | Slot::BorderColorBottom
            | Slot::BorderColorLeft
            | Slot::TextColor
            | Slot::OutlineColor => PropMask::COLORS,
            Slot::BorderWidthTop
            | Slot::BorderWidthRight
            | Slot::BorderWidthBottom
            | Slot::BorderWidthLeft
            | Slot::RadiusTopLeft
            | Slot::RadiusTopRight
            | Slot::RadiusBottomRight
            | Slot::RadiusBottomLeft
            | Slot::ZIndex
            | Slot::OutlineWidth
            | Slot::OutlineOffset => PropMask::LAYOUT,
            Slot::TranslateX | Slot::TranslateY | Slot::ScaleX | Slot::ScaleY | Slot::Rotation => {
                PropMask::TRANSFORM
            }
            Slot::BoxShadow => PropMask::SHADOW,
        }
    }

    /// Whether a change to this slot can travel rather than jump.
    ///
    /// Two slots cannot, and each for its own reason:
    ///
    /// - [`Slot::BoxShadow`] holds a layer *stack*. Two stacks of different
    ///   lengths have no meaningful midpoint, and writing one allocates — so
    ///   `transition-shadow` names the group and then changes nothing.
    /// - [`Slot::ZIndex`] is a discrete integer. Interpolating it would write a
    ///   different stacking order every frame of the tween, re-running Bevy's
    ///   stack pass for no visible gain.
    ///
    /// Everything else goes through [`SlotValue::lerp`].
    pub const fn is_lerpable(self) -> bool {
        !matches!(self, Slot::BoxShadow | Slot::ZIndex)
    }

    /// The value a slot reverts to when nothing sets it.
    ///
    /// This is the entire revert mechanism: the macro pads [`TwStyle::base`]
    /// with these for every slot some variant names but the base does not, so
    /// leaving a variant is an ordinary write rather than a snapshot restore.
    ///
    /// Three of these are *not* the obvious spelling, and each one is
    /// load-bearing:
    ///
    /// - paint colors are `Color::Srgba(Srgba::NONE)`, not `Color::NONE`.
    ///   `Color::NONE` is a `LinearRgba` constant, and a `Color` in one color
    ///   space never compares equal to the same color in another — nor does it
    ///   interpolate against one. Every color the macro emits is `Srgba`, so
    ///   the pad has to be too.
    /// - [`Slot::TextColor`] pads to white, not to transparent, because
    ///   `TextColor::default()` is white.
    /// - the translate slots pad to `Val::Percent(0.)`, not `Val::Px(0.)`.
    ///   `Val2::ZERO` — and therefore `UiTransform::IDENTITY` — is `Px(0.)`,
    ///   but Tailwind's translate scale is percentage-based, and `Val`
    ///   interpolation is same-unit-only. A `Px` pad would make every
    ///   translate tween snap.
    ///
    /// [`TwStyle::base`]: crate::TwStyle::base
    pub const fn default_value(self) -> SlotValue {
        match self {
            // `BackgroundColor::DEFAULT`, `BorderColor::DEFAULT` and the
            // `outline-none` spelling are all "fully transparent".
            Slot::Background
            | Slot::BorderColorTop
            | Slot::BorderColorRight
            | Slot::BorderColorBottom
            | Slot::BorderColorLeft
            | Slot::OutlineColor => SlotValue::Color(Color::Srgba(Srgba::NONE)),
            // `UiRect::DEFAULT` and `BorderRadius::DEFAULT` are both `Px(0.)`.
            Slot::BorderWidthTop
            | Slot::BorderWidthRight
            | Slot::BorderWidthBottom
            | Slot::BorderWidthLeft
            | Slot::RadiusTopLeft
            | Slot::RadiusTopRight
            | Slot::RadiusBottomRight
            | Slot::RadiusBottomLeft
            | Slot::OutlineWidth
            | Slot::OutlineOffset => SlotValue::Val(Val::Px(0.)),
            Slot::TextColor => SlotValue::Color(Color::Srgba(Srgba::WHITE)),
            Slot::ZIndex => SlotValue::F32(0.),
            Slot::TranslateX | Slot::TranslateY => SlotValue::Val(Val::Percent(0.)),
            Slot::ScaleX | Slot::ScaleY => SlotValue::F32(1.),
            Slot::Rotation => SlotValue::Rot2(Rot2::IDENTITY),
            Slot::BoxShadow => SlotValue::Shadow(&[]),
        }
    }
}

/// The value written into a [`Slot`].
///
/// Every arm exists from the first commit even though the slots that need
/// [`SlotValue::Vec2`] do not: the encoding is baked into macro output, so
/// widening it later would be a breaking change to both sides at once.
///
/// `ZIndex` rides in [`SlotValue::F32`] rather than an integer arm. Integers
/// up to 2^24 round-trip exactly through `f32`, which covers every z-index a
/// layout can meaningfully use.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SlotValue {
    /// A paint color. Always in sRGB — see [`Slot::default_value`].
    Color(Color),
    /// A `Val` length. Lengths only compare and interpolate within one unit.
    Val(Val),
    /// A bare scalar: a scale factor, or a z-index.
    F32(f32),
    /// A two-component scalar, for slots written as a pair.
    Vec2(Vec2),
    /// A rotation. `Rot2` cannot represent a full turn — `Rot2::degrees(360.)`
    /// *is* `Rot2::IDENTITY` — so a spinning animation has to be driven by
    /// phase rather than by accumulating this value.
    Rot2(Rot2),
    /// A box-shadow layer stack, in Bevy's back-to-front paint order.
    Shadow(&'static [ShadowStyle]),
}

impl SlotValue {
    /// Interpolates between two slot values — the one place in the crate where
    /// anything is interpolated at all.
    ///
    /// Each arm delegates to Bevy's own primitive, so the results match what
    /// the rest of the engine would produce:
    ///
    /// - **Colors** go through `TryStableInterpolate`, which interpolates
    ///   within one color space and refuses across two. Every color the macro
    ///   emits is sRGB, and channel-wise sRGB interpolation is what CSS does
    ///   for `rgb()` colors, so the common path is both fast and faithful. The
    ///   fallback for a hand-written color in another space is `Mix`, which
    ///   converts into the left-hand space rather than failing.
    /// - **Lengths** interpolate within one unit and **snap** across two:
    ///   `Px(0)` to `Percent(50)` has no meaningful midpoint without a layout
    ///   pass, and `TryStableInterpolate`'s own documentation names snapping as
    ///   the intended response.
    /// - **Scalars, pairs and rotations** always interpolate; rotations take
    ///   the shortest arc.
    /// - **Shadow stacks** cannot be interpolated at all, which is why
    ///   [`Slot::is_lerpable`] keeps them out of a tween in the first place.
    ///
    /// # Transparent endpoints
    ///
    /// A fully transparent color has no meaningful *hue*, and every paint slot
    /// pads to one ([`Slot::default_value`]) — so `hover:bg-red-500` over no
    /// background at all would fade from transparent **black**, darkening the
    /// midpoint into a grey smudge. CSS solves this by interpolating
    /// premultiplied, which comes to the same thing as giving the transparent
    /// end the other end's color; that is what happens here.
    pub fn lerp(from: Self, to: Self, t: f32) -> Self {
        match (from, to) {
            (SlotValue::Color(from), SlotValue::Color(to)) => {
                let (from, to) = match (from.alpha() <= 0.0, to.alpha() <= 0.0) {
                    (true, false) => (to.with_alpha(0.0), to),
                    (false, true) => (from, from.with_alpha(0.0)),
                    _ => (from, to),
                };
                SlotValue::Color(
                    from.try_interpolate_stable(&to, t)
                        .unwrap_or_else(|_| from.mix(&to, t)),
                )
            }
            (SlotValue::Val(from), SlotValue::Val(to)) => {
                SlotValue::Val(from.try_interpolate_stable(&to, t).unwrap_or(to))
            }
            (SlotValue::F32(from), SlotValue::F32(to)) => {
                SlotValue::F32(from.interpolate_stable(&to, t))
            }
            (SlotValue::Vec2(from), SlotValue::Vec2(to)) => {
                SlotValue::Vec2(from.interpolate_stable(&to, t))
            }
            (SlotValue::Rot2(from), SlotValue::Rot2(to)) => {
                SlotValue::Rot2(from.interpolate_stable(&to, t))
            }
            // Two different kinds, or a shadow stack: there is nothing between
            // them to find. The macro pairs every slot with a value of its own
            // kind, so only a hand-built style reaches this.
            _ => to,
        }
    }
}

/// One slot assignment: what the macro bakes and what the runtime replays.
pub type Set = (Slot, SlotValue);

/// A set of transition groups, as a bitmask.
///
/// The groups are Tailwind's own `transition-*` granularity, so a future
/// `transition-colors` is `PropMask::COLORS` and `transition-all` is
/// [`PropMask::ALL`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct PropMask(u8);

impl PropMask {
    /// The empty mask. Contained by nothing except itself.
    pub const NONE: Self = Self(0);
    /// `color`, `background-color`, `border-color`, `outline-color`.
    pub const COLORS: Self = Self(1 << 0);
    /// `opacity`. Bevy 0.19 has no opacity concept, so no slot reports this
    /// group yet; it exists so the mask matches Tailwind's utility set.
    pub const OPACITY: Self = Self(1 << 1);
    /// `box-shadow`.
    pub const SHADOW: Self = Self(1 << 2);
    /// `translate`, `scale`, `rotate`.
    pub const TRANSFORM: Self = Self(1 << 3);
    /// Everything that moves the layout: widths, radii, offsets, z-index.
    pub const LAYOUT: Self = Self(1 << 4);
    /// Bare `transition`'s property list: everything paint-like, and nothing
    /// that moves the layout. Upstream's list is the same shape — it names
    /// colors, opacity, shadows and transforms, but no width, padding or
    /// border-width — so a bare `transition` never triggers a layout pass.
    pub const DEFAULT: Self = Self(0b0000_1111);
    /// Every group at once.
    pub const ALL: Self = Self(0b0001_1111);

    /// Whether every group in `other` is also in `self`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The union of two masks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The raw bits, for building a mask in generated code.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Rebuilds a mask from [`PropMask::bits`]. Unknown bits are dropped.
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & Self::ALL.0)
    }
}

impl core::ops::BitOr for PropMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::palettes::tailwind as palette;

    use super::*;

    #[test]
    fn all_is_indexed_by_discriminant() {
        assert_eq!(Slot::ALL.len(), SLOT_COUNT);
        for (index, slot) in Slot::ALL.iter().enumerate() {
            assert_eq!(slot.index(), index, "Slot::ALL is out of order at {index}");
        }
    }

    /// The cost model for baking styles into `.rodata`: one `Set` per slot a
    /// variant names. Pinned so a widening of [`SlotValue`] is a deliberate
    /// decision rather than a surprise.
    ///
    /// `Color` is the largest payload at 20 bytes, but
    /// [`SlotValue::Shadow`] is a fat pointer, so the enum aligns to 8 and
    /// rounds up to 24 — and a `Set` to 32.
    #[test]
    fn a_set_is_a_small_copy_value() {
        assert_eq!(core::mem::size_of::<Color>(), 20);
        assert_eq!(core::mem::align_of::<SlotValue>(), 8);
        assert_eq!(core::mem::size_of::<SlotValue>(), 24);
        assert_eq!(core::mem::size_of::<Set>(), 32);
    }

    /// Slot lists are `&'static [Set]` in generated code, so every value here
    /// has to survive const evaluation and promotion.
    #[test]
    fn slot_lists_are_const_promotable() {
        const LIST: &[Set] = &[
            (
                Slot::Background,
                SlotValue::Color(Color::Srgba(Srgba::NONE)),
            ),
            (Slot::RadiusTopLeft, SlotValue::Val(Val::Px(8.))),
            (Slot::ScaleX, SlotValue::F32(1.5)),
            (Slot::Rotation, SlotValue::Rot2(Rot2::IDENTITY)),
            (Slot::BoxShadow, SlotValue::Shadow(&[])),
        ];
        assert_eq!(LIST.len(), 5);
    }

    /// Padding is what makes leaving a variant a plain write, so every slot
    /// must have a pad, and the three unobvious spellings are pinned here.
    #[test]
    fn every_slot_has_a_default_and_the_tricky_ones_are_spelled_right() {
        for slot in Slot::ALL {
            let _ = slot.default_value();
        }
        assert_eq!(
            Slot::Background.default_value(),
            SlotValue::Color(Color::Srgba(Srgba::NONE)),
            "paint pads must be sRGB, not the LinearRgba `Color::NONE`"
        );
        assert_ne!(
            Slot::Background.default_value(),
            SlotValue::Color(Color::NONE),
            "`Color::NONE` is LinearRgba and never equals the sRGB spelling"
        );
        assert_eq!(
            Slot::TextColor.default_value(),
            SlotValue::Color(Color::Srgba(Srgba::WHITE))
        );
        assert_eq!(
            Slot::TranslateX.default_value(),
            SlotValue::Val(Val::Percent(0.)),
            "translate pads in percent; `Val2::ZERO` is Px and would break same-unit lerps"
        );
        assert_eq!(Slot::ScaleY.default_value(), SlotValue::F32(1.));
        assert_eq!(Slot::ZIndex.default_value(), SlotValue::F32(0.));
    }

    #[test]
    fn groups_partition_the_slots() {
        assert_eq!(Slot::Background.group(), PropMask::COLORS);
        assert_eq!(Slot::OutlineColor.group(), PropMask::COLORS);
        assert_eq!(Slot::OutlineWidth.group(), PropMask::LAYOUT);
        assert_eq!(Slot::Rotation.group(), PropMask::TRANSFORM);
        assert_eq!(Slot::BoxShadow.group(), PropMask::SHADOW);
        for slot in Slot::ALL {
            assert!(
                PropMask::ALL.contains(slot.group()),
                "{slot:?} reports a group outside PropMask::ALL"
            );
        }
    }

    /// The two exceptions carry the whole of `transition-shadow` and the
    /// z-index half of `transition-all`, so they are pinned by name.
    #[test]
    fn only_the_stack_and_the_z_index_refuse_to_interpolate() {
        for slot in Slot::ALL {
            assert_eq!(
                slot.is_lerpable(),
                !matches!(slot, Slot::BoxShadow | Slot::ZIndex),
                "{slot:?}"
            );
        }
    }

    #[test]
    fn colors_interpolate_channel_wise_in_srgb() {
        let from = SlotValue::Color(Color::Srgba(Srgba::new(0.0, 0.0, 0.0, 1.0)));
        let to = SlotValue::Color(Color::Srgba(Srgba::new(1.0, 0.5, 0.0, 1.0)));
        let SlotValue::Color(Color::Srgba(mid)) = SlotValue::lerp(from, to, 0.5) else {
            panic!("a tween between two sRGB colors must stay in sRGB")
        };
        assert_eq!(mid.red, 0.5);
        assert_eq!(mid.green, 0.25);
        assert_eq!(mid.alpha, 1.0);
        assert_eq!(SlotValue::lerp(from, to, 0.0), from);
        assert_eq!(SlotValue::lerp(from, to, 1.0), to);
    }

    /// Colors from two spaces cannot be interpolated fallibly, and dropping the
    /// tween there would be a visible snap — so `Mix` converts instead.
    #[test]
    fn a_cross_space_color_falls_back_to_mixing() {
        // `Color::WHITE` is a `LinearRgba` constant; the macro never emits one,
        // but a hand-written style can.
        let from = SlotValue::Color(Color::WHITE);
        let to = SlotValue::Color(Color::Srgba(palette::SLATE_700));
        let SlotValue::Color(mid) = SlotValue::lerp(from, to, 0.5) else {
            panic!()
        };
        assert!(
            matches!(mid, Color::LinearRgba(_)),
            "mixing keeps the left-hand space: {mid:?}"
        );
        assert_ne!(mid, Color::WHITE, "and it did move");
    }

    /// The reason this matters: every paint slot pads to *transparent*, so the
    /// first `hover:bg-*` on an unpainted node starts here.
    #[test]
    fn a_transparent_endpoint_adopts_the_other_ends_color() {
        let clear = SlotValue::Color(Color::Srgba(Srgba::NONE));
        let red = SlotValue::Color(Color::Srgba(palette::RED_500));
        let SlotValue::Color(Color::Srgba(mid)) = SlotValue::lerp(clear, red, 0.5) else {
            panic!()
        };
        assert_eq!(mid.red, palette::RED_500.red, "no fade through black");
        assert_eq!(mid.alpha, 0.5 * palette::RED_500.alpha);
        // And the same on the way out, which is what reverting looks like.
        let SlotValue::Color(Color::Srgba(mid)) = SlotValue::lerp(red, clear, 0.5) else {
            panic!()
        };
        assert_eq!(mid.red, palette::RED_500.red);
        assert_eq!(mid.alpha, 0.5 * palette::RED_500.alpha);
    }

    #[test]
    fn lengths_interpolate_within_a_unit_and_snap_across_two() {
        let px = |v| SlotValue::Val(Val::Px(v));
        assert_eq!(SlotValue::lerp(px(0.), px(10.), 0.5), px(5.));
        assert_eq!(
            SlotValue::lerp(px(0.), SlotValue::Val(Val::Percent(50.)), 0.25),
            SlotValue::Val(Val::Percent(50.)),
            "a unit mismatch snaps to the target rather than stalling"
        );
    }

    #[test]
    fn scalars_pairs_and_rotations_always_interpolate() {
        assert_eq!(
            SlotValue::lerp(SlotValue::F32(0.), SlotValue::F32(4.), 0.25),
            SlotValue::F32(1.)
        );
        assert_eq!(
            SlotValue::lerp(
                SlotValue::Vec2(Vec2::ZERO),
                SlotValue::Vec2(Vec2::splat(2.)),
                0.5
            ),
            SlotValue::Vec2(Vec2::splat(1.))
        );
        let SlotValue::Rot2(mid) = SlotValue::lerp(
            SlotValue::Rot2(Rot2::IDENTITY),
            SlotValue::Rot2(Rot2::degrees(90.)),
            0.5,
        ) else {
            panic!()
        };
        assert!((mid.as_degrees() - 45.).abs() < 1e-3, "{mid:?}");
    }

    /// A shadow stack has no midpoint, and neither do two values of different
    /// kinds. Both land on the target rather than panicking.
    #[test]
    fn values_with_no_midpoint_land_on_the_target() {
        let empty = SlotValue::Shadow(&[]);
        let px = SlotValue::Val(Val::Px(4.));
        assert_eq!(SlotValue::lerp(empty, px, 0.5), px);
        assert_eq!(SlotValue::lerp(px, empty, 0.5), empty);
    }

    #[test]
    fn masks_compose() {
        let mask = PropMask::COLORS | PropMask::SHADOW;
        assert!(mask.contains(PropMask::COLORS));
        assert!(mask.contains(PropMask::SHADOW));
        assert!(!mask.contains(PropMask::TRANSFORM));
        assert!(PropMask::ALL.contains(mask));
        assert!(!PropMask::NONE.contains(PropMask::COLORS));
        assert_eq!(PropMask::from_bits(mask.bits()), mask);
        assert_eq!(PropMask::from_bits(u8::MAX), PropMask::ALL);
    }
}
