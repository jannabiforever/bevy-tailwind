//! Which state variants are currently active on an entity.
//!
//! Everything that can switch a variant on is folded into a single byte, so
//! the apply system filters on one `Changed<TwState>` term no matter how many
//! variant families exist. Adding `focus:`, `disabled:` or `group-hover:`
//! later adds bits, not query terms.

use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::query::Changed;
use bevy::ecs::system::Query;
use bevy::ui::Interaction;

/// A state variant, and its priority in the cascade.
///
/// The discriminants are indices into [`TwStyle::variants`] and bit positions
/// in [`TwState`], and they are ordered by *ascending* cascade priority:
/// `active:` beats `focus-visible:` beats `focus:` beats `hover:` beats
/// `focus-within:`.
///
/// That order is Tailwind's own variant registration order — in CSS, later
/// registration means a later rule and therefore a win among equally specific
/// selectors. It is copied here rather than invented, so `active:bg-red-500`
/// and `hover:bg-blue-500` on one element resolve exactly as they would in a
/// browser.
///
/// [`TwStyle::variants`]: crate::TwStyle::variants
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum VariantIdx {
    /// `focus-within:` — this entity or a descendant holds input focus.
    FocusWithin = 0,
    /// `hover:` — the pointer is over this entity.
    Hover = 1,
    /// `focus:` — this entity holds input focus.
    Focus = 2,
    /// `focus-visible:` — focused *and* the focus ring should be shown. A
    /// strict subset of `focus:`; it layers on top rather than replacing it.
    FocusVisible = 3,
    /// `active:` — this entity is being pressed.
    Active = 4,
}

/// The number of [`VariantIdx`] variants.
pub const VARIANT_COUNT: usize = 5;

impl VariantIdx {
    /// Every variant, in ascending cascade priority.
    pub const ALL: [VariantIdx; VARIANT_COUNT] = [
        VariantIdx::FocusWithin,
        VariantIdx::Hover,
        VariantIdx::Focus,
        VariantIdx::FocusVisible,
        VariantIdx::Active,
    ];

    /// This variant's index into [`VariantIdx::ALL`] and into
    /// [`TwStyle::variants`](crate::TwStyle::variants).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// This variant's bit in [`TwState`].
    pub const fn mask(self) -> u8 {
        1 << (self as usize)
    }
}

/// The set of state variants currently active on an entity.
///
/// Inserted automatically by [`TwStyle`](crate::TwStyle) and kept up to date
/// by the mirror systems in [`TailwindSystems::Sync`]. Write to it yourself
/// only if you are driving a variant Bevy does not model.
///
/// [`TailwindSystems::Sync`]: crate::TailwindSystems::Sync
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TwState(u8);

impl TwState {
    /// No variant active — the plain, unstyled state.
    pub const EMPTY: Self = Self(0);

    /// Whether `variant` is currently active.
    pub const fn has(self, variant: VariantIdx) -> bool {
        self.0 & variant.mask() != 0
    }

    /// This state with `variant` switched on or off.
    pub const fn with(self, variant: VariantIdx, active: bool) -> Self {
        if active {
            Self(self.0 | variant.mask())
        } else {
            Self(self.0 & !variant.mask())
        }
    }

    /// Switches `variant` on or off in place.
    pub const fn set(&mut self, variant: VariantIdx, active: bool) {
        *self = self.with(variant, active);
    }

    /// The raw bits, one per [`VariantIdx`].
    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// Mirrors [`Interaction`] into the `hover:` and `active:` bits.
///
/// Runs in [`TailwindSystems::Sync`](crate::TailwindSystems::Sync).
///
/// `Interaction` is written by `ui_focus_system`, which `bevy_ui` registers
/// unconditionally in `PreUpdate` — no picking backend and no extra Cargo
/// features — and which feeds touch input as well as the mouse.
///
/// # Pressed implies hovered
///
/// Bevy has no "pressed but not hovered" state: dragging off a pressed node
/// clears `Hovered` but leaves `Pressed` set, so `Interaction::Pressed` is the
/// only thing left to read. CSS would drop `:hover` there and keep `:active`.
/// Rather than bake the divergence into every generated style table, it is
/// normalised here, once: `Pressed` lights both `hover:` and `active:`.
pub fn sync_interaction(mut query: Query<(&Interaction, &mut TwState), Changed<Interaction>>) {
    const OWNED: u8 = VariantIdx::Hover.mask() | VariantIdx::Active.mask();

    for (interaction, mut state) in &mut query {
        let bits = match *interaction {
            Interaction::None => 0,
            Interaction::Hovered => VariantIdx::Hover.mask(),
            Interaction::Pressed => OWNED,
        };
        // Only the two bits this mirror owns are touched: `focus:` and friends
        // are written by a different system into the same byte.
        state.set_if_neq(TwState((state.bits() & !OWNED) | bits));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_indexed_by_discriminant_in_ascending_priority() {
        assert_eq!(VariantIdx::ALL.len(), VARIANT_COUNT);
        for (index, variant) in VariantIdx::ALL.iter().enumerate() {
            assert_eq!(variant.index(), index);
            assert_eq!(variant.mask(), 1 << index);
        }
        // Tailwind's registration order, which is also the cascade order.
        assert!(VariantIdx::Active.index() > VariantIdx::FocusVisible.index());
        assert!(VariantIdx::FocusVisible.index() > VariantIdx::Focus.index());
        assert!(VariantIdx::Focus.index() > VariantIdx::Hover.index());
        assert!(VariantIdx::Hover.index() > VariantIdx::FocusWithin.index());
    }

    #[test]
    fn bits_are_independent() {
        let mut state = TwState::EMPTY;
        assert!(!state.has(VariantIdx::Hover));
        state.set(VariantIdx::Hover, true);
        state.set(VariantIdx::Focus, true);
        assert!(state.has(VariantIdx::Hover));
        assert!(state.has(VariantIdx::Focus));
        assert!(!state.has(VariantIdx::Active));
        state.set(VariantIdx::Hover, false);
        assert!(!state.has(VariantIdx::Hover));
        assert!(
            state.has(VariantIdx::Focus),
            "clearing one bit kept the other"
        );
    }

    /// One byte per entity is the whole point of folding every variant family
    /// into a single component.
    #[test]
    fn state_is_one_byte() {
        assert_eq!(core::mem::size_of::<TwState>(), 1);
    }
}
