//! The `focus:` / `focus-visible:` / `focus-within:` mirror.
//!
//! Everything here needs the `focus` Cargo feature, which is what pulls
//! `bevy::input_focus` into scope; without it the whole file compiles away and
//! the crate still builds, which is the point of gating only the mirror.
//!
//! Like `runtime.rs`, these run against a bare `World` and a hand-built
//! `Schedule` rather than a real `App` with `UiPlugin` — see that file's header
//! for why. The exception is [`the_plugin_drives_autofocus_end_to_end`], which
//! builds a real `App` because the run condition and the `.ambiguous_with`
//! suppression only exist inside [`TailwindPlugin`].
#![cfg(feature = "focus")]

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::world::World;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::ui::{BackgroundColor, Interaction, Node, Outline, Val};
use bevy_tailwind::{TwState, VariantIdx, apply_tw_style, sync_focus, sync_interaction, tailwind};

/// The engine, in the order [`TailwindPlugin`](bevy_tailwind::TailwindPlugin)
/// runs it: both mirrors in `Sync`, then the cascade in `Apply`.
///
/// The plugin additionally gates `sync_focus` on either focus resource having
/// changed. That gate is left off here on purpose: running the mirror on every
/// frame has to be a no-op, and these tests are where that gets checked.
fn engine() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems(((sync_interaction, sync_focus), apply_tw_style).chain());
    schedule
}

/// A world with the two resources `InputFocusPlugin` would have created.
fn world() -> World {
    let mut world = World::new();
    world.init_resource::<InputFocus>();
    world.init_resource::<InputFocusVisible>();
    world
}

fn focus(world: &mut World, entity: Entity) {
    world
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

fn blur(world: &mut World) {
    world.resource_mut::<InputFocus>().clear();
}

fn set_visible(world: &mut World, to: bool) {
    world.resource_mut::<InputFocusVisible>().0 = to;
}

fn state(world: &World, entity: Entity) -> TwState {
    *world.get::<TwState>(entity).unwrap()
}

fn background(world: &World, entity: Entity) -> Color {
    world.get::<BackgroundColor>(entity).unwrap().0
}

/// `focus-within:` covers the focused entity *and* every ancestor, which is
/// `IsFocused::is_focus_within` verbatim
/// (`bevy_input_focus-0.19.0/src/lib.rs:430`: `focus == entity` first, then
/// `iter_ancestors(focus).any(..)`). Only the ancestors are walked — a sibling
/// never lights up, and neither does a descendant.
#[test]
fn the_mirror_lights_focus_and_walks_the_ancestor_chain() {
    let mut world = world();
    let mut schedule = engine();

    let style = tailwind!("bg-slate-800 focus:bg-sky-900");
    let grandparent = world.spawn((Node::DEFAULT, style)).id();
    let parent = world
        .spawn((Node::DEFAULT, style, ChildOf(grandparent)))
        .id();
    let child = world.spawn((Node::DEFAULT, style, ChildOf(parent))).id();
    let sibling = world.spawn((Node::DEFAULT, style, ChildOf(parent))).id();
    schedule.run(&mut world);
    assert_eq!(state(&world, child), TwState::EMPTY);

    focus(&mut world, child);
    schedule.run(&mut world);

    let focused = state(&world, child);
    assert!(focused.has(VariantIdx::Focus));
    assert!(
        focused.has(VariantIdx::FocusWithin),
        "the focused entity is also `focus-within`"
    );
    assert!(
        !focused.has(VariantIdx::FocusVisible),
        "InputFocusVisible is still false"
    );
    for ancestor in [parent, grandparent] {
        let above = state(&world, ancestor);
        assert!(above.has(VariantIdx::FocusWithin), "{ancestor:?}");
        assert!(!above.has(VariantIdx::Focus), "{ancestor:?} is not focused");
    }
    assert_eq!(
        state(&world, sibling),
        TwState::EMPTY,
        "a sibling is neither focused nor focus-within"
    );

    // Idle frames re-run the mirror and must change nothing.
    for _ in 0..3 {
        schedule.run(&mut world);
    }
    assert_eq!(state(&world, child), focused);

    blur(&mut world);
    schedule.run(&mut world);
    for entity in [child, parent, grandparent, sibling] {
        assert_eq!(state(&world, entity), TwState::EMPTY, "{entity:?}");
    }
}

/// Moving focus between an entity and its own ancestor is the case that forces
/// the old chain to be cleared *before* the new one is written: the two chains
/// overlap, so setting first and clearing second would wipe what was just set.
#[test]
fn focus_moving_along_the_chain_clears_before_it_sets() {
    let mut world = world();
    let mut schedule = engine();

    let style = tailwind!("focus:bg-sky-900");
    let parent = world.spawn((Node::DEFAULT, style)).id();
    let child = world.spawn((Node::DEFAULT, style, ChildOf(parent))).id();

    focus(&mut world, child);
    schedule.run(&mut world);
    assert!(state(&world, parent).has(VariantIdx::FocusWithin));
    assert!(!state(&world, parent).has(VariantIdx::Focus));

    // Child -> parent: the parent was already focus-within, and must now be
    // focused as well, while the child drops to nothing.
    focus(&mut world, parent);
    schedule.run(&mut world);
    assert!(state(&world, parent).has(VariantIdx::Focus));
    assert!(state(&world, parent).has(VariantIdx::FocusWithin));
    assert_eq!(state(&world, child), TwState::EMPTY);

    // And back down again.
    focus(&mut world, child);
    schedule.run(&mut world);
    assert!(state(&world, child).has(VariantIdx::Focus));
    assert!(state(&world, parent).has(VariantIdx::FocusWithin));
    assert!(!state(&world, parent).has(VariantIdx::Focus));
}

/// `focus-visible:` is `InputFocusVisible.0 && is_focused(entity)`
/// (`bevy_input_focus-0.19.0/src/lib.rs:440`) — a strict subset of `focus:`,
/// never a sibling. The subset is enforced in the mirror, so the cascade never
/// has to know: no entity can ever hold the visible bit without the focus bit.
#[test]
fn focus_visible_is_never_lit_without_focus() {
    let mut world = world();
    let mut schedule = engine();

    let style = tailwind!("focus:bg-sky-900 focus-visible:outline-2");
    let focused = world.spawn((Node::DEFAULT, style)).id();
    let other = world.spawn((Node::DEFAULT, style)).id();

    // The flag is global, so it is on for both entities — but only one of them
    // is focused, and only that one may carry the bit.
    set_visible(&mut world, true);
    focus(&mut world, focused);
    schedule.run(&mut world);
    assert!(state(&world, focused).has(VariantIdx::Focus));
    assert!(state(&world, focused).has(VariantIdx::FocusVisible));
    assert_eq!(state(&world, other), TwState::EMPTY);

    // A visible-only flip re-resolves the focused entity in the same frame:
    // `InputFocusVisible` is an independent resource and moves on its own, e.g.
    // a click sets it false without touching focus (`tab_navigation.rs:411`).
    set_visible(&mut world, false);
    schedule.run(&mut world);
    assert!(state(&world, focused).has(VariantIdx::Focus));
    assert!(!state(&world, focused).has(VariantIdx::FocusVisible));

    // Blurring with the flag still on must not strand the visible bit.
    set_visible(&mut world, true);
    schedule.run(&mut world);
    assert!(state(&world, focused).has(VariantIdx::FocusVisible));
    blur(&mut world);
    schedule.run(&mut world);
    assert_eq!(state(&world, focused), TwState::EMPTY);
}

/// The layering `focus-visible:` demands. Under keyboard focus both `focus:`
/// and `focus-visible:` are live at once, so a class string that tints with one
/// and rings with the other gets **both** — getting this wrong drops the
/// background the moment the ring appears.
///
/// Note there is no hand-written `Outline` here: `focus-visible:outline-*` with
/// no base outline class brings its own, because nothing in Bevy requires the
/// component and the cascade only ever writes.
#[test]
fn focus_and_focus_visible_layer_rather_than_replace() {
    let mut world = world();
    let mut schedule = engine();

    let entity = world
        .spawn((
            Node::DEFAULT,
            tailwind!(
                "bg-slate-800 focus:bg-sky-900 \
                 focus-visible:outline-2 focus-visible:outline-sky-500"
            ),
        ))
        .id();
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));
    assert_eq!(
        world.get::<Outline>(entity).unwrap().width,
        Val::Px(0.0),
        "the macro-supplied outline starts invisible"
    );

    // Mouse focus: `focus:` only. A ring here would be the CSS bug
    // `:focus-visible` exists to fix.
    focus(&mut world, entity);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SKY_900));
    assert_eq!(world.get::<Outline>(entity).unwrap().width, Val::Px(0.0));
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(Srgba::NONE)
    );

    // Keyboard focus: both.
    set_visible(&mut world, true);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SKY_900),
        "focus: must survive focus-visible: layering on top of it"
    );
    let outline = *world.get::<Outline>(entity).unwrap();
    assert_eq!(outline.width, Val::Px(2.0));
    assert_eq!(outline.color, Color::Srgba(palette::SKY_500));

    // Blur reverts both, through the base pads.
    blur(&mut world);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));
    assert_eq!(world.get::<Outline>(entity).unwrap().width, Val::Px(0.0));
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(Srgba::NONE),
        "the base pad for the outline slots is what turns the ring off"
    );
}

/// The stale-ring regression, now driven by the real focus mirror rather than
/// by hand-set bits: hover and focus-visible are live at once on *disjoint*
/// slots, and losing focus must revert only the ring.
#[test]
fn blur_reverts_the_ring_and_leaves_hover_alone() {
    let mut world = world();
    let mut schedule = engine();

    let entity = world
        .spawn((
            Node::DEFAULT,
            tailwind!(
                "bg-slate-800 hover:bg-slate-700 \
                 focus-visible:outline-2 focus-visible:outline-sky-500"
            ),
        ))
        .id();
    schedule.run(&mut world);

    set_visible(&mut world, true);
    focus(&mut world, entity);
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(palette::SKY_500)
    );

    // Blur while still hovered.
    blur(&mut world);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_700),
        "the hover tint must survive losing focus"
    );
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(Srgba::NONE),
        "the ring must not outlive focus"
    );

    // Unhover last, to the fully-reverted base.
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::None;
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));
}

/// The two mirrors share one byte, each masking off only the bits it owns.
/// This is the focus half of `runtime.rs`'s interaction-side twin.
#[test]
fn the_focus_mirror_only_touches_its_own_bits() {
    let mut world = world();
    let mut schedule = engine();

    let entity = world
        .spawn((
            Node::DEFAULT,
            tailwind!("bg-slate-800 hover:bg-slate-700 focus:bg-sky-900"),
        ))
        .id();
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Pressed;
    focus(&mut world, entity);
    set_visible(&mut world, true);
    schedule.run(&mut world);

    let both = state(&world, entity);
    for variant in VariantIdx::ALL {
        assert!(both.has(variant), "{variant:?} should be live");
    }

    // Losing focus leaves the interaction bits exactly where they were.
    blur(&mut world);
    schedule.run(&mut world);
    let after = state(&world, entity);
    assert!(after.has(VariantIdx::Hover), "hover bit preserved");
    assert!(after.has(VariantIdx::Active), "active bit preserved");
    assert!(!after.has(VariantIdx::Focus));
    assert!(!after.has(VariantIdx::FocusVisible));
    assert!(!after.has(VariantIdx::FocusWithin));
}

/// Bevy leaves `InputFocus` pointing at a despawned entity until the next input
/// event clears it, so the mirror's `prev` holds a dangling id for at least one
/// frame. `Query::get_mut` fails cleanly on it, which is also what makes the
/// focused entity being an unstyled widget — or the primary window, where
/// `set_initial_focus` parks it — a no-op rather than an error.
#[test]
fn despawning_the_focused_entity_is_safe() {
    let mut world = world();
    let mut schedule = engine();

    let style = tailwind!("bg-slate-800 focus:bg-sky-900");
    let entity = world.spawn((Node::DEFAULT, style)).id();
    focus(&mut world, entity);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SKY_900));

    world.entity_mut(entity).despawn();
    assert_eq!(
        world.resource::<InputFocus>().get(),
        Some(entity),
        "bevy keeps the stale id until the next input event"
    );
    schedule.run(&mut world);
    schedule.run(&mut world);

    // A focus target with no `TwState` at all is equally harmless.
    let plain = world.spawn_empty().id();
    focus(&mut world, plain);
    schedule.run(&mut world);

    // And the mirror recovers for the next real entity.
    let next = world.spawn((Node::DEFAULT, style)).id();
    focus(&mut world, next);
    schedule.run(&mut world);
    assert_eq!(background(&world, next), Color::Srgba(palette::SKY_900));
}

/// The one tier that needs no plugins beyond ours and no `TabIndex`:
/// `AutoFocus` is a component hook, so it focuses at spawn. This is also the
/// only test that exercises the real plugin wiring — the `TailwindSystems::Sync`
/// membership, the resource-change run condition, and the `.ambiguous_with`
/// suppression against `InputFocusSystems::FocusChangeEvents`.
#[test]
fn the_plugin_drives_autofocus_end_to_end() {
    use bevy::app::App;
    use bevy::input_focus::{AutoFocus, InputFocusPlugin};
    use bevy_tailwind::TailwindPlugin;

    let mut app = App::new();
    app.add_plugins((InputFocusPlugin, TailwindPlugin));
    app.update();

    let entity = app
        .world_mut()
        .spawn((
            Node::DEFAULT,
            tailwind!("bg-slate-800 focus:bg-sky-900"),
            AutoFocus,
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::Srgba(palette::SKY_900),
        "AutoFocus's on_add hook sets InputFocus, so focus: lands on frame one"
    );

    // Nothing moves while focus sits still — the run condition keeps the mirror
    // from even being called.
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::Srgba(palette::SKY_900)
    );

    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::Srgba(palette::SLATE_800)
    );
}

/// Both `.ambiguous_with` suppressions in [`TailwindPlugin`], checked rather
/// than asserted in a comment: build the real `PostUpdate` graph with ambiguity
/// detection promoted to an error and require it to come out clean.
///
/// Two conflicts are being suppressed, and this test fails if either
/// suppression is dropped. `sync_focus` reads `InputFocus` while
/// `process_recorded_focus_changes` holds it mutably — a documented false
/// positive, since that system only touches private bookkeeping through
/// `bypass_change_detection`. And the two mirrors both write `TwState`, which
/// is safe because each masks off only its own bits, so they commute.
#[test]
fn the_schedule_has_no_unresolved_ambiguities() {
    use bevy::app::{App, PostUpdate};
    use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings, Schedules};
    use bevy::input_focus::InputFocusPlugin;
    use bevy_tailwind::TailwindPlugin;

    let mut app = App::new();
    app.add_plugins((InputFocusPlugin, TailwindPlugin));
    app.finish();
    app.cleanup();
    app.edit_schedule(PostUpdate, |schedule| {
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
    });

    let mut schedules = app.world_mut().remove_resource::<Schedules>().unwrap();
    let post_update = schedules.get_mut(PostUpdate).unwrap();
    let outcome = post_update.initialize(app.world_mut()).err();
    assert!(
        outcome.is_none(),
        "PostUpdate has an unresolved ambiguity (component ids are in the \
         message; look them up with `World::component_id`): {outcome:?}"
    );
}
