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

#[cfg(feature = "focus")]
use bevy::ecs::change_detection::DetectChanges;
#[cfg(feature = "focus")]
use bevy::ecs::entity::Entity;
#[cfg(feature = "focus")]
use bevy::ecs::hierarchy::ChildOf;
#[cfg(feature = "focus")]
use bevy::ecs::system::{Local, Res};
#[cfg(feature = "focus")]
use bevy::input_focus::{InputFocus, InputFocusVisible};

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

/// The three bits [`sync_focus`] owns, and the only ones it writes.
#[cfg(feature = "focus")]
const FOCUS_BITS: u8 =
    VariantIdx::FocusWithin.mask() | VariantIdx::Focus.mask() | VariantIdx::FocusVisible.mask();

/// Mirrors [`InputFocus`] and [`InputFocusVisible`] into the `focus:`,
/// `focus-visible:` and `focus-within:` bits.
///
/// Runs in [`TailwindSystems::Sync`](crate::TailwindSystems::Sync), behind the
/// `focus` Cargo feature (on by default). Nothing else about the crate is
/// gated: the bits, the table slots and the macro's output all exist either
/// way, so a `focus`-less build compiles `focus:` classes and simply never
/// fires them.
///
/// # Why a mirror at all
///
/// Focus in Bevy 0.19 is a *global resource* holding at most one entity —
/// there is no `Focused` marker component, unlike `bevy_picking`'s `Hovered`.
/// Transposing it into a per-entity component is what lets the apply system
/// filter on one `Changed<TwState>` term and touch no resources at all.
///
/// The cost is two `Query::get_mut` calls plus one ancestor walk per focus
/// change, and nothing on an idle frame — not a scan over styled entities.
///
/// # Semantics, taken from Bevy rather than invented
///
/// [`IsFocused`](bevy::input_focus::IsFocused) defines all three
/// (`bevy_input_focus-0.19.0/src/lib.rs:423/430/440`):
///
/// - `focus:` — `InputFocus::get() == Some(entity)`
/// - `focus-visible:` — that **and** `InputFocusVisible.0`, so it is a strict
///   subset of `focus:`, never a sibling. The subset is enforced here, at
///   mirror time, so the cascade never has to know about it.
/// - `focus-within:` — the focused entity *or* any of its ancestors.
///
/// # Never drive this off `FocusGained` / `FocusLost`
///
/// Both bubble (`#[entity_event(auto_propagate)]`) and the propagation loop
/// **rewrites the event's target field** at every hop
/// (`bevy_ecs-0.19.0/src/event/trigger.rs:314`), so a global observer keyed on
/// `.entity` silently implements `focus-within:` while claiming to be `focus:`.
/// Worse, `InputFocusSystems::FocusChangeEvents` runs in `PostUpdate` *after*
/// UI layout — `bevy_ui` orders `UiSystems::PostLayout` before it at
/// `bevy_ui-0.19.0/src/lib.rs:283` — so any geometry a `focus:` class touched
/// would land a frame late. Polling the resources before
/// `UiSystems::Prepare` avoids both.
///
/// # Why `Local<Option<Entity>>` and not just change detection
///
/// A redundant `InputFocus::set` to the already-focused entity still trips
/// resource change detection, and widget code does exactly that
/// (`bevy_ui_widgets-0.19.0/src/checkbox.rs:103` sets focus unconditionally on
/// press). `is_changed()` is therefore only good enough to *gate* the system;
/// the old-versus-new decision has to come from state we keep ourselves.
///
/// # Known limits
///
/// Because the walk is driven by focus *changes*, an entity spawned into an
/// already-focused subtree does not pick up its `focus-within:` bit until
/// focus next moves. Reparenting under a focused node has the same shape.
/// Both are the price of O(1); a correct fix would scan every styled entity
/// every frame.
///
/// The resources are `Option`al so that [`TailwindPlugin`] works without
/// `InputFocusPlugin` — the same degradation
/// [`IsFocusedHelper`](bevy::input_focus::IsFocusedHelper) does.
///
/// [`TailwindPlugin`]: crate::TailwindPlugin
#[cfg(feature = "focus")]
pub fn sync_focus(
    focus: Option<Res<InputFocus>>,
    visible: Option<Res<InputFocusVisible>>,
    parents: Query<&ChildOf>,
    mut previous: Local<Option<Entity>>,
    mut states: Query<&mut TwState>,
) {
    let (Some(focus), Some(visible)) = (focus, visible) else {
        return;
    };
    let current = focus.get();

    // Clear the old chain before lighting the new one: the two overlap
    // whenever focus moves between an entity and one of its own ancestors.
    if *previous != current
        && let Some(old) = *previous
    {
        write_focus_chain(old, 0, 0, &parents, &mut states);
    }
    *previous = current;

    if let Some(entity) = current {
        // `focus-visible:` is only ever lit together with `focus:` — that is
        // `IsFocused::is_focus_visible`, verified at lib.rs:440.
        let mut own = VariantIdx::Focus.mask() | VariantIdx::FocusWithin.mask();
        if visible.0 {
            own |= VariantIdx::FocusVisible.mask();
        }
        write_focus_chain(
            entity,
            own,
            VariantIdx::FocusWithin.mask(),
            &parents,
            &mut states,
        );
    }
}

/// Writes `own` onto `entity` and `ancestor` onto every entity above it.
///
/// O(tree depth), and only entities that actually carry a [`TwState`] are
/// touched — the focused entity is very often a plain widget with no
/// `bevy_tailwind` styling at all, and at startup it is the primary window
/// (`set_initial_focus`, `bevy_input_focus-0.19.0/src/lib.rs:327`). A miss is
/// a no-op, which is also what makes a despawned focused entity harmless.
#[cfg(feature = "focus")]
fn write_focus_chain(
    entity: Entity,
    own: u8,
    ancestor: u8,
    parents: &Query<&ChildOf>,
    states: &mut Query<&mut TwState>,
) {
    set_focus_bits(entity, own, states);
    for above in parents.iter_ancestors(entity) {
        set_focus_bits(above, ancestor, states);
    }
}

/// Replaces this mirror's three bits, leaving `hover:` and `active:` alone.
#[cfg(feature = "focus")]
fn set_focus_bits(entity: Entity, bits: u8, states: &mut Query<&mut TwState>) {
    if let Ok(mut state) = states.get_mut(entity) {
        state.set_if_neq(TwState((state.bits() & !FOCUS_BITS) | bits));
    }
}

/// Whether either focus resource moved this frame.
///
/// A run condition only — see [`sync_focus`] for why `is_changed()` cannot be
/// the old-versus-new decision itself. Missing resources mean no
/// `InputFocusPlugin`, so there is nothing to mirror.
#[cfg(feature = "focus")]
pub(crate) fn focus_changed(
    focus: Option<Res<InputFocus>>,
    visible: Option<Res<InputFocusVisible>>,
) -> bool {
    focus.is_some_and(|focus| focus.is_changed()) || visible.is_some_and(|vis| vis.is_changed())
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
