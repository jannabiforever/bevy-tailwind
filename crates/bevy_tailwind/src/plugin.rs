//! The plugin, the schedule, and the apply/revert cascade.

use bevy::app::{App, Plugin, PostUpdate};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::query::{Changed, Or};
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Local, Query, Res};
use bevy::time::Time;
use bevy::ui::UiSystems;

use crate::animate::{Animate, AnimateBase, drive_animations, on_add_animate, resnapshot};
use crate::slot::{SLOT_COUNT, Set, Slot, SlotValue};
use crate::state::{TwState, VariantIdx, sync_interaction};
use crate::style::TwStyle;
use crate::tween::{Tween, Tweens};
use crate::write::{Targets, TargetsQuery, read_slot, write_slot};

/// The phases `bevy_tailwind` runs in, so you can order your own systems
/// around them.
///
/// All of them run in `PostUpdate`, chained, before `bevy_ui` touches anything.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub enum TailwindSystems {
    /// Variant state is mirrored into
    /// [`TwState`](crate::TwState). After this, `TwState` describes this
    /// frame's input.
    Sync,
    /// [`TwStyle`](crate::TwStyle) is cascaded into the components it names.
    /// After this, the styled components hold this frame's values — except the
    /// slots a `transition-*` put in flight, which hold last frame's.
    Apply,
    /// In-flight tweens are advanced and written. After this, everything holds
    /// this frame's values.
    Transition,
    /// Keyframe loops are played, overwriting whatever the two phases above
    /// wrote into the slots they animate. Last, because in CSS an animation on
    /// a property beats a transition on the same one.
    Animate,
}

/// Makes state variants, transitions and animations do something.
///
/// Without it, a class string that uses them still compiles and still spawns
/// its base style — the variants simply never fire, nothing travels, and
/// nothing loops.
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
/// Every system runs in `PostUpdate`, chained, `.before(UiSystems::Prepare)`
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
            (
                TailwindSystems::Sync,
                TailwindSystems::Apply,
                TailwindSystems::Transition,
                TailwindSystems::Animate,
            )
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
                drive_transitions.in_set(TailwindSystems::Transition),
                drive_animations.in_set(TailwindSystems::Animate),
            ),
        )
        // Starts an animated entity's clock and captures the opacity it counts
        // as full. Both have to happen when the style arrives rather than on
        // the first frame it is played, which is what makes this an observer.
        .add_observer(on_add_animate);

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

/// A style, the state it resolves against, its in-flight tweens, the opacity
/// reference of any animation on it, and every component a cascade can write
/// into.
///
/// The style is a `Ref` so the cascade can tell a spawn from a state change:
/// see [`apply_tw_style`]. `Tweens` and `AnimateBase` are optional only for
/// robustness — `TwStyle` requires both — and their absence means "write
/// everything directly" and "do not re-reference" respectively.
type StyleAndTargets = (
    Ref<'static, TwStyle>,
    &'static TwState,
    Option<&'static mut Tweens>,
    Option<&'static mut AnimateBase>,
    TargetsQuery,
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
///
/// # Where transitions plug in
///
/// At exactly one point: the flush at the bottom. A slot the style's
/// [`Transition`](crate::Transition) covers is not written but *retargeted* —
/// a tween is started from whatever the slot holds right now towards the
/// resolved value, and [`drive_transitions`] walks it there over the next few
/// frames.
///
/// Reading the current value has to happen here, in the same system, before
/// anything is written. A separate retarget pass running after the cascade
/// would find the slot already holding its destination and animate nothing.
/// And when a tween is already in flight, its *sample* is the current value —
/// which is what makes reversing mid-travel continue from where the pixel
/// visibly is instead of jumping back to the far end.
///
/// Nothing travels on the frame the style appears: a transition describes how
/// a value *changes*, and an entity's first style is not a change. That is CSS's
/// rule too, and it is why the style is queried as a `Ref`.
///
/// # Where animations plug in
///
/// Only to be told what "fully opaque" now means. `animate-pulse` and
/// `animate-ping` fade a *proportion* of each paint slot's alpha, so every
/// alpha this resolves is recorded in
/// [`AnimateBase`](crate::AnimateBase) before it is written or retargeted.
/// Otherwise a variant that changed the color would leave the animation
/// scaling it by whatever opacity the entity happened to spawn with.
/// [`drive_animations`](crate::drive_animations) then overwrites whatever this
/// wrote into the slots it animates, which is CSS's precedence.
pub fn apply_tw_style(
    mut scratch: Local<[Option<SlotValue>; SLOT_COUNT]>,
    mut query: Query<StyleAndTargets, StateOrStyleChanged>,
) {
    for (style, state, mut tweens, mut animate_base, target_components) in &mut query {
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

        let transition = style.transition.filter(|_| !style.is_added());
        // A fading animation scales each paint slot's alpha by the one the
        // class asked for, so the cascade has to hand it every alpha it
        // resolves — otherwise `animate-pulse hover:bg-red-500` would pulse the
        // hovered color around the *unhovered* one's opacity.
        let fades = style.animate.is_some_and(Animate::fades);
        let mut targets = Targets::new(target_components);
        for (index, resolved) in scratch.iter().enumerate() {
            let Some(value) = *resolved else { continue };
            let slot = Slot::ALL[index];

            if fades && let Some(base) = animate_base.as_mut() {
                resnapshot(base, slot, value);
            }

            if let Some(transition) = transition.as_ref()
                && transition.covers(slot)
                && let Some(tweens) = tweens.as_deref_mut()
                && let Some(current) = read_slot(slot, &targets)
            {
                // An in-flight tween's sample beats the component's value:
                // the driver has not written this frame's sample yet.
                let from = tweens
                    .get(slot)
                    .map(|tween| tween.sample(transition))
                    .unwrap_or(current);
                if from == value {
                    tweens.retire(slot);
                } else {
                    tweens.upsert(Tween::new(slot, from, value));
                }
                continue;
            }

            write_slot(slot, value, &mut targets);
        }
    }
}

/// Advances every in-flight tween and writes what it currently reads.
///
/// Runs in [`TailwindSystems::Transition`], after the cascade has decided what
/// is travelling where.
///
/// This is the one system in the crate with no `Changed` filter — a tween moves
/// because time passed, not because anything was written — so the first thing
/// it does per entity is bail out on an empty tween list. That is the
/// overwhelmingly common case: an entity is only in flight for the length of
/// one transition after a state change.
///
/// `Time` is optional so that a bare `App` with no `TimePlugin` (or a `World`
/// in a test that has not inserted one) does not fail parameter validation.
/// Without it nothing advances.
pub fn drive_transitions(
    time: Option<Res<Time>>,
    mut query: Query<(&TwStyle, &mut Tweens, TargetsQuery)>,
) {
    let Some(time) = time else { return };
    let delta = time.delta_secs();

    for (style, mut tweens, target_components) in &mut query {
        if tweens.is_empty() {
            continue;
        }
        let Some(transition) = style.transition else {
            // The style lost its transition mid-flight. Whatever was travelling
            // has nothing to travel under; the next cascade writes it directly.
            tweens.clear();
            continue;
        };

        // Nothing filters on `Changed<Tweens>`, and marking it every frame of
        // every tween is exactly the churn the guarded writes below avoid.
        let tweens = tweens.bypass_change_detection();
        let mut targets = Targets::new(target_components);
        for tween in tweens.iter_mut() {
            tween.elapsed += delta;
            // The last frame writes the target itself rather than a sample of
            // it: interpolation at t = 1 is not bit-exact for every value kind,
            // and a transition that ends a hair short of the value the class
            // named would leave the next state change with nothing to compare.
            let value = if tween.finished(&transition) {
                tween.to
            } else {
                tween.sample(&transition)
            };
            write_slot(tween.slot, value, &mut targets);
        }
        tweens.retire_finished(&transition);
    }
}

/// Layers one style table over the scratch buffer, last write winning.
fn cascade(sets: &'static [Set], scratch: &mut [Option<SlotValue>; SLOT_COUNT]) {
    for &(slot, value) in sets {
        scratch[slot.index()] = Some(value);
    }
}
