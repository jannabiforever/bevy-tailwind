//! The plugin, the schedule, and the apply/revert cascade.

use bevy::app::{App, Plugin, PostUpdate};
use bevy::ecs::query::{Changed, Or};
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Local, Query};
use bevy::text::TextColor;
use bevy::ui::{
    BackgroundColor, BorderColor, BoxShadow, Node, Outline, UiSystems, UiTransform, ZIndex,
};

use crate::slot::{SLOT_COUNT, Set, Slot, SlotValue};
use crate::state::{TwState, VariantIdx, sync_interaction};
use crate::style::TwStyle;
use crate::write::{Targets, write_slot};

/// The phases `bevy_tailwind` runs in, so you can order your own systems
/// around them.
///
/// Both run in `PostUpdate`, chained, before `bevy_ui` touches anything.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub enum TailwindSystems {
    /// Variant state is mirrored into
    /// [`TwState`](crate::TwState). After this, `TwState` describes this
    /// frame's input.
    Sync,
    /// [`TwStyle`](crate::TwStyle) is cascaded into the components it names.
    /// After this, the styled components hold this frame's values.
    Apply,
}

/// Makes state-variant classes do something.
///
/// Without it, a class string with state variants still compiles and still
/// spawns its base style — the variants simply never fire.
///
/// ```no_run
/// use bevy::prelude::*;
/// use bevy_tailwind::TailwindPlugin;
///
/// App::new().add_plugins((DefaultPlugins, TailwindPlugin));
/// ```
///
/// # Schedule
///
/// Both systems run in `PostUpdate`, chained, `.before(UiSystems::Prepare)`
/// **and** `.before(UiSystems::Stack)`.
///
/// The second constraint is not redundant. `bevy_ui` chains
/// `Prepare → Propagate → Content → Layout → PostLayout`, but `UiSystems::Stack`
/// is *not* in that chain — `ui_stack_system` is added to it separately — so
/// ordering before `Prepare` says nothing about the stacking pass. A
/// `hover:z-*` write would race it.
///
/// `PostUpdate` rather than `PreUpdate` because it makes the contract
/// one-directional: your `Update` systems see the styles this crate wrote last
/// frame, and this crate writes last. Reading `Interaction` from `PostUpdate`
/// costs nothing — the `PreUpdate` write is visible in the same frame. It also
/// means a focus change made by one of your own `Update` systems takes effect
/// the same frame rather than the next one.
///
/// # Focus needs wiring of your own
///
/// `hover:` and `active:` work as soon as this plugin is added. `focus:` does
/// not, and that is Bevy's shape rather than this crate's: nothing focuses a UI
/// node automatically. Add
/// [`AutoFocus`](bevy::input_focus::AutoFocus) for the zero-config case, or
/// `TabNavigationPlugin` + `TabGroup` + `TabIndex` for real keyboard focus —
/// `TabNavigationPlugin` is **not** in `DefaultPlugins`. The README's "Making
/// focus work" section has the three tiers in full.
pub struct TailwindPlugin;

impl Plugin for TailwindPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            PostUpdate,
            (TailwindSystems::Sync, TailwindSystems::Apply)
                .chain()
                .before(UiSystems::Prepare)
                // `UiSystems::Stack` is absent from bevy_ui's `configure_sets`
                // chain, so `.before(Prepare)` does not imply this.
                .before(UiSystems::Stack),
        )
        .add_systems(
            PostUpdate,
            (
                sync_interaction.in_set(TailwindSystems::Sync),
                apply_tw_style.in_set(TailwindSystems::Apply),
            ),
        );

        // The focus mirror is the *only* feature-gated thing in the crate, and
        // it is a second system in the same set rather than a change to the
        // first: `TwState` is a bitmask, so the two mirrors share one byte
        // without either clobbering the other.
        #[cfg(feature = "focus")]
        app.add_systems(
            PostUpdate,
            crate::state::sync_focus
                .in_set(TailwindSystems::Sync)
                .run_if(crate::state::focus_changed)
                // `process_recorded_focus_changes` holds `ResMut<InputFocus>`
                // but only mutates private bookkeeping through
                // `bypass_change_detection`, so the conflict with our
                // `Res<InputFocus>` is a false positive. Suppressed exactly as
                // `bevy_ui_widgets` does it
                // (`bevy_ui_widgets-0.19.0/src/text_input.rs:515-517`, with the
                // rationale spelled out at `bevy_ui-0.19.0/src/lib.rs:274-282`).
                .ambiguous_with(bevy::input_focus::InputFocusSystems::FocusChangeEvents)
                // The two mirrors both write `TwState`, and deliberately in no
                // fixed order: each masks off only the bits it owns before
                // writing, so the two writes commute and the resulting byte is
                // the same whichever runs first. Ordering them would say the
                // opposite. `the_schedule_has_no_unresolved_ambiguities` in
                // `tests/focus.rs` keeps both suppressions honest.
                .ambiguous_with(sync_interaction),
        );
    }
}

/// A style plus every component a cascade can write into.
///
/// All the write targets are optional: text lives on entities with a
/// `TextColor` and no `Node`, containers have the reverse, and `Outline` is
/// never inserted by Bevy on its own.
type StyleAndTargets = (
    &'static TwStyle,
    &'static TwState,
    Option<&'static mut Node>,
    Option<&'static mut BackgroundColor>,
    Option<&'static mut BorderColor>,
    Option<&'static mut TextColor>,
    Option<&'static mut Outline>,
    Option<&'static mut UiTransform>,
    Option<&'static mut ZIndex>,
    Option<&'static mut BoxShadow>,
);

/// The one filter term the apply system will ever need: every variant family
/// is a bit in the same `TwState` byte, so adding one adds no query terms.
type StateOrStyleChanged = Or<(Changed<TwState>, Changed<TwStyle>)>;

/// Resolves each entity's active variants and writes the result.
///
/// Runs in [`TailwindSystems::Apply`].
///
/// The cascade is per *slot*, not per variant: the base is laid down first and
/// then each active variant is layered over it in ascending priority. Two
/// variants active at once on disjoint slots therefore both take effect, and
/// when one of them switches off only the slots *it* named fall back. A
/// winner-takes-all scheme — pick the highest-priority active variant, write
/// its list — would instead leave the loser's slots stale.
///
/// The query filter is `Or<(Changed<TwState>, Changed<TwStyle>)>`, one term per
/// component and no more however many variant families exist, because every
/// variant is a bit in the same `TwState` byte. `Added` implies `Changed`, so
/// a freshly spawned entity is cascaded on its spawn frame.
pub fn apply_tw_style(
    mut scratch: Local<[Option<SlotValue>; SLOT_COUNT]>,
    mut query: Query<StyleAndTargets, StateOrStyleChanged>,
) {
    for (
        style,
        state,
        node,
        background,
        border_color,
        text_color,
        outline,
        transform,
        z_index,
        box_shadow,
    ) in &mut query
    {
        scratch.fill(None);
        // `base` is total over the slot union, so every slot any variant can
        // touch gets a value here — that is what makes reverting a plain write.
        cascade(style.base, &mut scratch);
        for variant in VariantIdx::ALL {
            if state.has(variant)
                && let Some(sets) = style.variants[variant.index()]
            {
                cascade(sets, &mut scratch);
            }
        }

        let mut targets = Targets {
            node,
            background,
            border_color,
            text_color,
            outline,
            transform,
            z_index,
            box_shadow,
        };
        for (index, resolved) in scratch.iter().enumerate() {
            if let Some(value) = *resolved {
                write_slot(Slot::ALL[index], value, &mut targets);
            }
        }
    }
}

/// Layers one style table over the scratch buffer, last write winning.
fn cascade(sets: &'static [Set], scratch: &mut [Option<SlotValue>; SLOT_COUNT]) {
    for &(slot, value) in sets {
        scratch[slot.index()] = Some(value);
    }
}
