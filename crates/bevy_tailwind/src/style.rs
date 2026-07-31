//! The one component the macro emits for state variants.

use bevy::ecs::component::Component;
use bevy::ui::Interaction;

use crate::animate::{Animate, AnimateBase, AnimatePhase};
use crate::slot::Set;
use crate::state::{TwState, VARIANT_COUNT};
use crate::tween::{Transition, Tweens};

/// The baked style tables for one entity.
///
/// This is the only extra component `tailwind!` emits for state variants,
/// however many variants a class string uses. Everything else the engine needs
/// — [`Interaction`] and [`TwState`] — arrives through `#[require]`, so the
/// emitted tuple grows by exactly one element.
///
/// Both tables are `&'static [Set]`, so a style lives in `.rodata` and the
/// component itself is a handful of pointers. Nothing here allocates and
/// nothing is parsed at runtime.
///
/// # The two invariants
///
/// The apply system's correctness rests on how the macro shapes these tables,
/// not on anything checked at runtime:
///
/// 1. **`base` is total** over the union of every slot any variant on this
///    entity names. Slots the class string never sets are padded with
///    [`Slot::default_value`](crate::Slot::default_value). That padding *is*
///    the revert mechanism — leaving a variant is an ordinary write of the
///    base value, not a snapshot restore.
/// 2. **`variants` are sparse** — each one lists exactly the slots it
///    declares, and nothing else. A variant that named the full union would
///    clobber slots it has no opinion about whenever it became active
///    alongside another variant.
///
/// # Ownership
///
/// The slots a class string names belong to `bevy_tailwind` for as long as
/// this component is present, and they are written in `PostUpdate`. If one of
/// your own systems writes such a slot, your write survives until the next
/// state change and is then overwritten by the cascade. Slots no class names
/// are never touched.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Interaction, TwState, Tweens, AnimatePhase, AnimateBase)]
pub struct TwStyle {
    /// The style with no variant active, total over the slot union.
    pub base: &'static [Set],
    /// Per-variant overrides, indexed by
    /// [`VariantIdx::index`](crate::VariantIdx::index). `None` means the
    /// variant never writes anything on this entity.
    pub variants: [Option<&'static [Set]>; VARIANT_COUNT],
    /// How the slots this style names travel when they change, from
    /// `transition-*` / `duration-*` / `delay-*` / `ease-*`. `None` — which is
    /// also what `transition-none` means — writes every change immediately.
    pub transition: Option<Transition>,
    /// The keyframe loop running on this entity, from `animate-*`. `None` —
    /// which is also what `animate-none` means — leaves the animated slots
    /// alone entirely.
    ///
    /// An animation is not a state, so it is unaffected by `variants`, and it
    /// runs *after* `transition`: in CSS an animation on a property wins over
    /// a transition on the same one.
    pub animate: Option<Animate>,
}

impl TwStyle {
    /// A `variants` table in which no variant writes anything.
    pub const NO_VARIANTS: [Option<&'static [Set]>; VARIANT_COUNT] = [None; VARIANT_COUNT];

    /// Builds a style from its two tables, with changes applied immediately.
    ///
    /// The caller owes the invariants described on [`TwStyle`]: `base` total
    /// over the slot union, `variants` sparse.
    pub const fn new(
        base: &'static [Set],
        variants: [Option<&'static [Set]>; VARIANT_COUNT],
    ) -> Self {
        Self {
            base,
            variants,
            transition: None,
            animate: None,
        }
    }

    /// The same style, with its changes travelling under `transition`.
    pub const fn with_transition(self, transition: Transition) -> Self {
        Self {
            transition: Some(transition),
            ..self
        }
    }

    /// The same style, with `animate` looping on top of it.
    pub const fn with_animate(self, animate: Animate) -> Self {
        Self {
            animate: Some(animate),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::palettes::tailwind as palette;
    use bevy::color::{Color, Srgba};
    use bevy::ecs::world::World;
    use bevy::ui::{Node, UiTransform, Val};

    use super::*;
    use crate::slot::{Slot, SlotValue};
    use crate::state::VariantIdx;

    const BASE: &[Set] = &[
        (
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_800)),
        ),
        (Slot::OutlineWidth, SlotValue::Val(Val::Px(0.))),
    ];
    const HOVER: &[Set] = &[(
        Slot::Background,
        SlotValue::Color(Color::Srgba(palette::SLATE_700)),
    )];

    /// The whole design assumes a style is `.rodata`, so this has to hold in a
    /// `const` item — not merely in a `let`.
    #[test]
    fn a_style_is_a_const() {
        const STYLE: TwStyle = TwStyle {
            base: BASE,
            variants: [None, Some(HOVER), None, None, None],
            transition: Some(Transition::DEFAULT),
            animate: Some(Animate::Spin),
        };
        assert_eq!(STYLE.base.len(), 2);
        assert_eq!(STYLE.variants[VariantIdx::Hover.index()], Some(HOVER));
        assert_eq!(STYLE.variants[VariantIdx::Active.index()], None);
        const VIA_NEW: TwStyle = TwStyle::new(BASE, TwStyle::NO_VARIANTS);
        assert_eq!(VIA_NEW.variants, TwStyle::NO_VARIANTS);
        assert_eq!(
            VIA_NEW.transition, None,
            "a style transitions nothing by default"
        );
        assert_eq!(VIA_NEW.animate, None, "and animates nothing");
        const TWEENED: TwStyle = VIA_NEW.with_transition(Transition::DEFAULT);
        assert_eq!(TWEENED.transition, Some(Transition::DEFAULT));
        const SPINNING: TwStyle = TWEENED.with_animate(Animate::Spin);
        assert_eq!(SPINNING.animate, Some(Animate::Spin));
        assert_eq!(
            SPINNING.transition,
            Some(Transition::DEFAULT),
            "the two are independent"
        );
    }

    #[test]
    fn the_driver_components_arrive_by_require() {
        let mut world = World::new();
        let entity = world
            .spawn((
                Node::DEFAULT,
                TwStyle::new(BASE, [None, Some(HOVER), None, None, None]),
            ))
            .id();
        assert_eq!(
            world.get::<Interaction>(entity),
            Some(&Interaction::None),
            "TwStyle must supply the Interaction that ui_focus_system writes"
        );
        assert_eq!(world.get::<TwState>(entity), Some(&TwState::EMPTY));
        assert!(
            world.get::<Tweens>(entity).is_some_and(Tweens::is_empty),
            "and the in-flight tween list a transition needs"
        );
        assert_eq!(
            world.get::<AnimatePhase>(entity),
            Some(&AnimatePhase::default()),
            "and the two an animation needs"
        );
        assert_eq!(
            world.get::<AnimateBase>(entity),
            Some(&AnimateBase::default())
        );
        // `UiTransform` is *not* required here, and does not need to be: `Node`
        // already requires it (`bevy_ui-0.19.0/src/ui_node.rs:472-486`), so
        // every UI node an animation could move has one, and a `TwStyle` on
        // something that is not a UI node does not gain a transform it has no
        // use for.
        assert!(
            world.get::<UiTransform>(entity).is_some(),
            "the transform the spin and bounce animations write comes from Node"
        );
    }

    /// Padding a slot the base never mentions is how a variant reverts.
    #[test]
    fn padding_uses_the_slot_default() {
        const PADDED: &[Set] = &[(Slot::OutlineColor, Slot::OutlineColor.default_value())];
        assert_eq!(
            PADDED[0].1,
            SlotValue::Color(Color::Srgba(Srgba::NONE)),
            "a `const fn` default is what lets the macro pad inside a const table"
        );
    }
}
