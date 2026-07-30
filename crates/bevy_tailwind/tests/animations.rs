//! Tests for `animate-*`: the four keyframe loops, the phase offset that
//! starts them, and the opacity reference the fading two are scaled against.
//!
//! Same harness as `runtime.rs` and `transitions.rs` — a bare `World` and a
//! hand-built `Schedule`, plus the observer the plugin would otherwise add,
//! because a headless app with `UiPlugin` fails parameter validation the moment
//! it runs. Time is hand-advanced, which is what makes an assertion about a
//! keyframe exact rather than approximate.

use core::time::Duration;

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Alpha, Color, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderColor, Interaction, Node, Outline, UiTransform, Val};
use bevy_tailwind::{
    Animate, AnimateBase, AnimatePhase, Slot, TwStyle, apply_tw_style, drive_animations,
    drive_transitions, on_add_animate, sync_interaction, tailwind,
};

/// The engine, in the order `TailwindPlugin` runs it.
fn engine() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            sync_interaction,
            apply_tw_style,
            drive_transitions,
            drive_animations,
        )
            .chain(),
    );
    schedule
}

/// A world with a clock and the observer that starts an animation's own.
fn world() -> World {
    let mut world = World::new();
    world.init_resource::<Time>();
    world.add_observer(on_add_animate);
    world
}

fn tick(world: &mut World, schedule: &mut Schedule, seconds: f32) {
    world
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(seconds));
    schedule.run(world);
}

fn transform(world: &World, entity: Entity) -> UiTransform {
    *world.get::<UiTransform>(entity).unwrap()
}

fn background(world: &World, entity: Entity) -> Srgba {
    match world.get::<BackgroundColor>(entity).unwrap().0 {
        Color::Srgba(color) => color,
        other => panic!("expected an sRGB background, got {other:?}"),
    }
}

fn set_interaction(world: &mut World, entity: Entity, to: Interaction) {
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = to;
}

/// A styled node with a background, in the shape the macro bakes.
fn spawn(world: &mut World, animate: Animate, color: Srgba) -> Entity {
    world
        .spawn((
            Node::DEFAULT,
            BackgroundColor(Color::Srgba(color)),
            TwStyle::new(&[], TwStyle::NO_VARIANTS).with_animate(animate),
        ))
        .id()
}

/// One clockwise turn a second, forever — and the "forever" is the load-bearing
/// half. `Rot2` cannot hold a full turn as an endpoint (`Rot2::degrees(360.)`
/// *is* `Rot2::IDENTITY`), so the rotation has to be recomputed from the clock
/// each frame rather than tweened towards anything.
#[test]
fn spin_turns_once_a_second_and_keeps_turning() {
    let mut world = world();
    let mut schedule = engine();
    let entity = spawn(&mut world, Animate::Spin, palette::SLATE_800);

    tick(&mut world, &mut schedule, 0.25);
    let quarter = transform(&world, entity).rotation;
    assert!(
        (quarter.as_degrees() - 90.0).abs() < 1e-2,
        "a quarter second in, a quarter turn: {quarter:?}"
    );

    tick(&mut world, &mut schedule, 0.75);
    assert!(
        transform(&world, entity).rotation.as_degrees().abs() < 1e-2,
        "and one full turn wraps back to where it started"
    );

    tick(&mut world, &mut schedule, 10.25);
    let later = transform(&world, entity).rotation;
    assert!(
        (later.as_degrees() - 90.0).abs() < 1e-2,
        "eleven turns later it is still exactly a quarter in: {later:?}"
    );
}

/// `Time`'s wrapped clock rolls over every hour, which puts `now` *behind* the
/// phase's start. A plain remainder would go negative there and the animation
/// would jump; the driver takes a Euclidean one.
#[test]
fn spin_survives_the_clock_wrapping_round() {
    let mut world = world();
    let mut schedule = engine();
    // Half an hour in, so the entity's phase starts at a large reading — and
    // half a second past a whole one, so the answer below is not zero by luck.
    world
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(1800.5));
    let entity = spawn(&mut world, Animate::Spin, palette::SLATE_800);
    assert_eq!(world.get::<AnimatePhase>(entity).unwrap().start, 1800.5);

    // Past the one-hour wrap period, landing a quarter second the other side,
    // so `now` is 0.25 while the phase started at 1800.5.
    tick(&mut world, &mut schedule, 1799.75);
    let after = transform(&world, entity).rotation;
    assert!(
        (after.as_degrees() - -90.0).abs() < 1e-2,
        "three quarters of a turn, not a jump back to the start: {after:?}"
    );
}

/// The bounce trap, in one assertion: every frame has to stay in
/// `Val::Percent`. `Val` interpolates within one unit only, so a single
/// `Val::Px` keyframe — which is what `Val::ZERO`, `Val2::ZERO` and
/// `UiTransform::IDENTITY` all spell — would make every later transition on
/// this slot snap instead of travel.
#[test]
fn bounce_stays_in_the_percent_domain_for_a_whole_loop() {
    let mut world = world();
    let mut schedule = engine();
    let entity = spawn(&mut world, Animate::Bounce, palette::SLATE_800);
    assert_eq!(
        transform(&world, entity).translation.y,
        Val::Px(0.0),
        "the untouched transform starts in px, which is the whole hazard"
    );

    let mut lowest = 0.0f32;
    for _ in 0..60 {
        tick(&mut world, &mut schedule, 1.0 / 60.0);
        let offset = transform(&world, entity).translation.y;
        let Val::Percent(percent) = offset else {
            panic!("a bounce keyframe left the percent domain: {offset:?}")
        };
        assert!(
            (-25.0..=0.0).contains(&percent),
            "and it stayed inside its keyframes: {percent}"
        );
        lowest = lowest.min(percent);
    }
    assert!(
        lowest < -24.0,
        "the hop reaches translateY(-25%) at some point: {lowest}"
    );
    // `translation.x` is never touched, so it keeps its own default.
    assert_eq!(transform(&world, entity).translation.x, Val::Px(0.0));
}

/// `@keyframes ping { 75%, 100% { transform: scale(2); opacity: 0 } }` — the
/// travel finishes at 75% and the last quarter *holds*, which is what makes the
/// ripple pause before it restarts.
#[test]
fn ping_holds_its_end_state_for_the_last_quarter() {
    // One world per sample: a keyframe read is about *where* in the loop the
    // clock is, and starting each one from zero says that plainly.
    let at = |offset: f32| {
        let mut world = world();
        let mut schedule = engine();
        let entity = spawn(&mut world, Animate::Ping, palette::SKY_400);
        tick(&mut world, &mut schedule, offset);
        (transform(&world, entity).scale, background(&world, entity))
    };

    let (scale, color) = at(0.375);
    assert!(
        scale.x > 1.0 && scale.x < 2.0,
        "mid-travel it is somewhere between: {scale:?}"
    );
    assert!(color.alpha > 0.0 && color.alpha < 1.0, "{color:?}");

    for offset in [0.75, 0.80, 0.99] {
        let (scale, color) = at(offset);
        assert_eq!(
            scale,
            Vec2::splat(2.0),
            "held at exactly 2x from {offset} on"
        );
        assert!(color.alpha < 1e-4, "and fully faded at {offset}: {color:?}");
    }
}

/// `animate-pulse` fades to *half its own opacity* and back. Reading the live
/// alpha each frame instead of a fixed reference would compound — halving what
/// the last frame already halved — and the node would vanish within a second.
#[test]
fn pulse_round_trips_the_base_alpha_without_decaying() {
    let mut world = world();
    let mut schedule = engine();
    let entity = spawn(&mut world, Animate::Pulse, palette::SKY_400);
    assert_eq!(
        world
            .get::<AnimateBase>(entity)
            .unwrap()
            .alpha(Slot::Background),
        Some(1.0),
        "the observer captured the color the style spawned with"
    );

    tick(&mut world, &mut schedule, 0.0);
    assert_eq!(background(&world, entity).alpha, 1.0);

    tick(&mut world, &mut schedule, 1.0);
    assert!(
        (background(&world, entity).alpha - 0.5).abs() < 1e-5,
        "half way through the two-second loop, half opacity: {:?}",
        background(&world, entity)
    );

    tick(&mut world, &mut schedule, 1.0);
    assert!(
        (background(&world, entity).alpha - 1.0).abs() < 1e-5,
        "and back"
    );

    // Ten more loops. A driver reading the live alpha would be at 2^-20 by now.
    for _ in 0..200 {
        tick(&mut world, &mut schedule, 0.1);
    }
    assert!(
        (background(&world, entity).alpha - 1.0).abs() < 1e-5,
        "twenty seconds later it still returns to full: {:?}",
        background(&world, entity)
    );
    // And the hue never moved: only alpha is animated.
    assert_eq!(background(&world, entity).red, palette::SKY_400.red);
}

/// Bevy has no opacity, so a fade is the alpha of *every* paint component on
/// the entity — and only those. A slot whose component is absent is skipped
/// rather than inserted, like everywhere else in the crate.
#[test]
fn a_fade_reaches_every_paint_component_the_entity_has() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "flex border-2 border-red-500 bg-sky-400 outline-2 outline-white animate-pulse"
        ))
        .id();
    let text = world.spawn(tailwind!("text-amber-300 animate-pulse")).id();

    // The trough of the loop: everything at half its own opacity.
    tick(&mut world, &mut schedule, 1.0);
    let half = |alpha: f32| (alpha - 0.5).abs() < 1e-5;

    assert!(half(background(&world, entity).alpha));
    let border = world.get::<BorderColor>(entity).unwrap();
    for side in [border.top, border.right, border.bottom, border.left] {
        assert!(half(side.alpha()), "every border side fades: {side:?}");
    }
    let outline = world.get::<Outline>(entity).unwrap();
    assert!(half(outline.color.alpha()), "{:?}", outline.color);
    // ...and the hues are untouched throughout.
    assert_eq!(
        background(&world, entity).red,
        palette::SKY_400.red,
        "only the alpha is animated"
    );

    // A text entity has no `Node` at all, so it has no background to fade and
    // no transform to move — and that is not an error, just nothing to do.
    let color = world.get::<TextColor>(text).unwrap().0;
    assert!(half(color.alpha()), "{color:?}");
    assert!(world.get::<UiTransform>(text).is_none());
}

/// The interaction the two features have with each other: a variant that
/// changes the color underneath a fading animation has to become the new
/// reference, or the animation goes on scaling a fresh color by a stale
/// opacity and drifts away from what either of them asked for.
#[test]
fn a_variant_colour_change_re_references_the_pulse() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!("bg-slate-800 hover:bg-red-500/40 animate-pulse"))
        .id();

    tick(&mut world, &mut schedule, 0.0);
    assert_eq!(background(&world, entity).alpha, 1.0);

    // The hover's color is 40% opaque, so *that* is what the pulse must now
    // treat as full.
    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.0);
    let hovered = background(&world, entity);
    assert_eq!(hovered.red, palette::RED_500.red);
    assert!(
        (hovered.alpha - 0.4).abs() < 1e-5,
        "at the top of the loop the hovered color is at its own opacity: {hovered:?}"
    );
    assert_eq!(
        world
            .get::<AnimateBase>(entity)
            .unwrap()
            .alpha(Slot::Background),
        Some(0.4)
    );

    tick(&mut world, &mut schedule, 1.0);
    assert!(
        (background(&world, entity).alpha - 0.2).abs() < 1e-5,
        "and half way down the loop it is half of that, not half of 1.0: {:?}",
        background(&world, entity)
    );

    // Leaving the hover puts the reference back where it was.
    set_interaction(&mut world, entity, Interaction::None);
    tick(&mut world, &mut schedule, 1.0);
    assert_eq!(
        world
            .get::<AnimateBase>(entity)
            .unwrap()
            .alpha(Slot::Background),
        Some(1.0)
    );
    assert!((background(&world, entity).alpha - 1.0).abs() < 1e-5);
}

/// CSS gives an animation precedence over a transition on the same property,
/// which here is a matter of running the drivers in that order.
#[test]
fn an_animation_overwrites_what_a_transition_wrote() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "bg-slate-800 hover:bg-slate-400 animate-pulse \
             transition-colors duration-2000 ease-linear"
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    // Half way through the two-second tween, and at the trough of the
    // two-second pulse. Both endpoints of the tween are fully opaque, so an
    // alpha of anything but 1 can only have come from the animation.
    tick(&mut world, &mut schedule, 1.0);
    let midway = background(&world, entity);
    let expected = (palette::SLATE_800.red + palette::SLATE_400.red) / 2.0;
    assert!(
        (midway.red - expected).abs() < 1e-3,
        "the tween is still travelling: {midway:?}"
    );
    assert!(
        (midway.alpha - 0.5).abs() < 1e-5,
        "and the pulse owns the alpha, whatever the tween wrote: {midway:?}"
    );
}

/// CSS starts an element's animation when the element appears. Driving straight
/// off the clock instead would lock every spinner in an app together.
#[test]
fn two_spinners_spawned_apart_stay_out_of_step() {
    let mut world = world();
    let mut schedule = engine();
    let first = spawn(&mut world, Animate::Spin, palette::SLATE_800);

    tick(&mut world, &mut schedule, 0.5);
    let second = spawn(&mut world, Animate::Spin, palette::SLATE_800);
    assert_eq!(world.get::<AnimatePhase>(second).unwrap().start, 0.5);

    tick(&mut world, &mut schedule, 0.25);
    let first = transform(&world, first).rotation;
    let second = transform(&world, second).rotation;
    assert!((first.as_degrees() - -90.0).abs() < 1e-2, "{first:?}");
    assert!((second.as_degrees() - 90.0).abs() < 1e-2, "{second:?}");
}

/// Without `TimePlugin` there is no `Res<Time>`, and a driver that took it
/// unconditionally would fail parameter validation rather than degrade.
#[test]
fn an_animation_does_nothing_without_a_clock() {
    let mut world = World::new();
    world.add_observer(on_add_animate);
    let mut schedule = engine();
    let entity = spawn(&mut world, Animate::Spin, palette::SLATE_800);
    schedule.run(&mut world);
    schedule.run(&mut world);

    assert_eq!(
        transform(&world, entity),
        UiTransform::IDENTITY,
        "nothing moved, and nothing panicked"
    );
    assert_eq!(world.get::<AnimatePhase>(entity).unwrap().start, 0.0);
}

/// The whole feature, through the macro, on the class string a user would
/// actually write — including the `UiTransform` the scale keyframes need, which
/// arrives because `Node` requires it rather than because the tuple grew.
#[test]
fn a_class_string_animates_end_to_end() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!("size-3 rounded-full bg-sky-400 animate-ping"))
        .id();
    assert_eq!(
        world.get::<TwStyle>(entity).unwrap().animate,
        Some(Animate::Ping)
    );

    tick(&mut world, &mut schedule, 0.375);
    let scale = transform(&world, entity).scale;
    assert!(scale.x > 1.0 && scale.x < 2.0, "{scale:?}");
    assert_eq!(scale.x, scale.y, "the ripple is uniform");
    assert!(background(&world, entity).alpha < 1.0);
}

/// `animate-none` names an empty animation, so the style carries none — and on
/// its own it emits no `TwStyle` at all.
#[test]
fn animate_none_emits_no_animation() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world.spawn(tailwind!("flex animate-none")).id();
    tick(&mut world, &mut schedule, 0.5);

    assert!(
        world.get::<TwStyle>(entity).is_none(),
        "nothing to animate means nothing to emit"
    );
    assert_eq!(transform(&world, entity), UiTransform::IDENTITY);

    // A variant alongside it still emits the style, with no animation in it.
    let varied = world
        .spawn(tailwind!("bg-slate-800 hover:bg-slate-700 animate-none"))
        .id();
    tick(&mut world, &mut schedule, 0.5);
    assert_eq!(world.get::<TwStyle>(varied).unwrap().animate, None);
}

/// An entity with no animation must cost nothing beyond the branch that skips
/// it — in particular the driver must not write the transform of every styled
/// node in the world.
#[test]
fn a_style_without_an_animation_is_left_alone() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!("flex bg-slate-800 hover:bg-slate-700"))
        .id();
    for _ in 0..30 {
        tick(&mut world, &mut schedule, 0.05);
    }
    assert_eq!(transform(&world, entity), UiTransform::IDENTITY);
    assert_eq!(background(&world, entity), palette::SLATE_800);
}

/// The plugin has to schedule the driver *and* register the observer, on a
/// `bevy` with neither picking nor rendering.
#[test]
fn the_plugin_runs_the_animation_driver() {
    use bevy::app::App;
    use bevy_tailwind::TailwindPlugin;

    let mut app = App::new();
    app.add_plugins(TailwindPlugin);
    app.world_mut().init_resource::<Time>();
    let entity = app.world_mut().spawn(tailwind!("flex animate-spin")).id();
    app.update();

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(0.25));
    app.update();
    let rotation = app.world().get::<UiTransform>(entity).unwrap().rotation;
    assert!(
        (rotation.as_degrees() - 90.0).abs() < 1e-2,
        "the plugin's own PostUpdate chain played a loop: {rotation:?}"
    );
}
