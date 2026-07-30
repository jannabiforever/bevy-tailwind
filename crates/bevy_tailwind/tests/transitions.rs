//! Tests for `transition-*`: the tween driver, and the retarget fork inside
//! the cascade.
//!
//! Same harness as `runtime.rs` — a bare `World` and a hand-built `Schedule`,
//! because a headless app with `UiPlugin` fails parameter validation the moment
//! it runs. Time is hand-advanced, which is both what makes the assertions
//! exact and what a real test of a duration has to do anyway.

use core::time::Duration;

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::system::{Query, ResMut};
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::math::cubic_splines::CubicSegment;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, Interaction, Node, Val};
use bevy_tailwind::{
    Easing, PropMask, Set, Slot, SlotValue, Transition, TwStyle, Tweens, apply_tw_style,
    drive_transitions, sync_interaction, tailwind,
};

/// The engine, in the order `TailwindPlugin` runs it.
fn engine() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems((sync_interaction, apply_tw_style, drive_transitions).chain());
    schedule
}

fn world() -> World {
    let mut world = World::new();
    world.init_resource::<Time>();
    world
}

/// Advances the clock by `seconds` and runs one frame.
fn tick(world: &mut World, schedule: &mut Schedule, seconds: f32) {
    world
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(seconds));
    schedule.run(world);
}

fn background(world: &World, entity: Entity) -> Srgba {
    match world.get::<BackgroundColor>(entity).unwrap().0 {
        Color::Srgba(color) => color,
        other => panic!("a tween between two sRGB colors left the color space: {other:?}"),
    }
}

fn set_interaction(world: &mut World, entity: Entity, to: Interaction) {
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = to;
}

/// `bg-slate-800 hover:bg-slate-400 transition-colors duration-150 ease-linear`,
/// in the shape the macro bakes. Linear easing so that a sample can be checked
/// against arithmetic rather than against a curve solver.
const BASE: &[Set] = &[(
    Slot::Background,
    SlotValue::Color(Color::Srgba(palette::SLATE_800)),
)];
const HOVER: &[Set] = &[(
    Slot::Background,
    SlotValue::Color(Color::Srgba(palette::SLATE_400)),
)];
const LINEAR_150MS: Transition = Transition {
    properties: PropMask::COLORS,
    duration: 0.15,
    delay: 0.0,
    easing: Easing::Linear,
};
const TWEENED: TwStyle =
    TwStyle::new(BASE, [None, Some(HOVER), None, None, None]).with_transition(LINEAR_150MS);

fn spawn_tweened(world: &mut World, style: TwStyle) -> Entity {
    world
        .spawn((
            Node::DEFAULT,
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            style,
        ))
        .id()
}

/// The load-bearing claim of the whole easing design: the coefficients the
/// macro bakes are the ones Bevy's own constructor computes, bit for bit.
///
/// The six curves are Tailwind's four (`ease-in`, `ease-out`, `ease-in-out` and
/// the CSS `ease` that `ease-initial` resets to) plus the two keyframe curves
/// its `@keyframes` declarations use. If Bevy ever changes its characteristic
/// matrix, this fails rather than the animations quietly going wrong.
#[test]
fn baked_beziers_match_bevys_own_constructor() {
    for (baked, p1, p2) in [
        (Easing::EASE_IN, (0.4, 0.0), (1.0, 1.0)),
        (Easing::EASE_OUT, (0.0, 0.0), (0.2, 1.0)),
        (Easing::EASE_IN_OUT, (0.4, 0.0), (0.2, 1.0)),
        (Easing::EASE, (0.25, 0.1), (0.25, 1.0)),
        // `animate-pulse` and the rising half of `animate-bounce`.
        (
            Easing::cubic_bezier(0.4, 0.0, 0.6, 1.0),
            (0.4, 0.0),
            (0.6, 1.0),
        ),
        (
            Easing::cubic_bezier(0.8, 0.0, 1.0, 1.0),
            (0.8, 0.0),
            (1.0, 1.0),
        ),
    ] {
        let Easing::Bezier(baked) = baked else {
            panic!("a cubic-bezier easing must use the bezier arm: {baked:?}")
        };
        let reference = CubicSegment::<Vec2>::new_bezier_easing(p1, p2);
        assert_eq!(baked.coeff, reference.coeff, "p1 = {p1:?}, p2 = {p2:?}");
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            assert!(
                (baked.ease(t) - reference.ease(t)).abs() < 1e-6,
                "p1 = {p1:?}, p2 = {p2:?}, t = {t}"
            );
        }
    }
}

/// Bevy's built-in curves cannot stand in for the default one: this is the
/// measurement that makes the bezier arm necessary rather than tidy.
#[test]
fn no_built_in_curve_approximates_the_default_easing() {
    use bevy::math::curve::EaseFunction;

    let worst = |function: EaseFunction| {
        (0..=100)
            .map(|step| {
                let t = step as f32 / 100.0;
                (Easing::EASE_IN_OUT.sample(t) - Easing::Function(function).sample(t)).abs()
            })
            .fold(0.0f32, f32::max)
    };
    let best = [
        EaseFunction::QuadraticInOut,
        EaseFunction::CubicInOut,
        EaseFunction::SineInOut,
        EaseFunction::SmoothStep,
        EaseFunction::SmootherStep,
    ]
    .into_iter()
    .map(worst)
    .fold(f32::MAX, f32::min);
    assert!(
        best > 0.2,
        "a built-in curve got within {best} of `ease-in-out`; if one is now close enough, \
         the bezier arm deserves a second look"
    );
}

/// A hover travels, frame by frame, and lands exactly on the value the class
/// named.
#[test]
fn a_hover_tweens_the_background_and_completes() {
    let mut world = world();
    let mut schedule = engine();
    let entity = spawn_tweened(&mut world, TWEENED);

    tick(&mut world, &mut schedule, 0.0);
    assert_eq!(background(&world, entity), palette::SLATE_800);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.05);
    let third = background(&world, entity);
    assert!(
        third.red > palette::SLATE_800.red && third.red < palette::SLATE_400.red,
        "a third of the way in, the color is a third of the way there: {third:?}"
    );
    // Linear easing over a third of the duration, channel-wise in sRGB.
    let expected = palette::SLATE_800.red + (palette::SLATE_400.red - palette::SLATE_800.red) / 3.0;
    assert!((third.red - expected).abs() < 1e-3, "{third:?}");

    tick(&mut world, &mut schedule, 0.05);
    assert!(
        background(&world, entity).red > third.red,
        "and it kept going"
    );

    tick(&mut world, &mut schedule, 0.1);
    assert_eq!(
        background(&world, entity),
        palette::SLATE_400,
        "the tween lands exactly on the target rather than near it"
    );
    assert!(
        world.get::<Tweens>(entity).unwrap().is_empty(),
        "a finished tween is retired"
    );

    // And nothing moves once it is over.
    tick(&mut world, &mut schedule, 0.1);
    assert_eq!(background(&world, entity), palette::SLATE_400);
}

/// The reason the retarget lives inside the cascade rather than after it:
/// reversing mid-travel has to continue from the pixel on screen.
#[test]
fn reversing_mid_tween_starts_from_the_current_value() {
    let mut world = world();
    let mut schedule = engine();
    let entity = spawn_tweened(&mut world, TWEENED);
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.05);
    let interrupted_at = background(&world, entity);

    // Pointer leaves while the hover tween is still running. A zero-length
    // frame, so that what the assertions below see is the reversal itself and
    // not a frame of travel on top of it.
    set_interaction(&mut world, entity, Interaction::None);
    tick(&mut world, &mut schedule, 0.0);
    let tweens = world.get::<Tweens>(entity).unwrap();
    assert_eq!(tweens.len(), 1, "one tween per slot, replaced not stacked");
    let tween = tweens.get(Slot::Background).unwrap();
    let SlotValue::Color(Color::Srgba(from)) = tween.from else {
        panic!("{:?}", tween.from)
    };
    assert!(
        (from.red - interrupted_at.red).abs() < 1e-3,
        "the reversal starts where the pixel was ({}), not at the far end ({})",
        interrupted_at.red,
        palette::SLATE_400.red
    );
    assert_eq!(
        tween.to,
        SlotValue::Color(Color::Srgba(palette::SLATE_800)),
        "and heads for the base value"
    );
    // No snap: the value on screen did not jump when the direction changed.
    let after_reversal = background(&world, entity);
    assert!(
        (after_reversal.red - interrupted_at.red).abs() < 1e-3,
        "reversing must not jump: {interrupted_at:?} -> {after_reversal:?}"
    );

    tick(&mut world, &mut schedule, 0.2);
    assert_eq!(background(&world, entity), palette::SLATE_800);
}

/// `Val` interpolates within one unit only, and there is no way to find the
/// midpoint of `Px(100)` and `Percent(50)` without a layout pass. Snapping is
/// the sanctioned answer — `TryStableInterpolate`'s own documentation names it.
#[test]
fn a_cross_unit_length_snaps_instead_of_tweening() {
    const WIDE_BASE: &[Set] = &[(Slot::RadiusTopLeft, SlotValue::Val(Val::Px(100.)))];
    const WIDE_HOVER: &[Set] = &[(Slot::RadiusTopLeft, SlotValue::Val(Val::Percent(50.)))];
    const STYLE: TwStyle = TwStyle::new(WIDE_BASE, [None, Some(WIDE_HOVER), None, None, None])
        .with_transition(Transition {
            properties: PropMask::ALL,
            ..LINEAR_150MS
        });

    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node {
                border_radius: bevy::ui::BorderRadius::all(Val::Px(100.)),
                ..Node::DEFAULT
            },
            STYLE,
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.016);
    assert_eq!(
        world.get::<Node>(entity).unwrap().border_radius.top_left,
        Val::Percent(50.),
        "a unit mismatch lands on the target on the first frame"
    );
}

/// A delay holds the old value, then travels — it does not stretch the travel
/// over the whole of `delay + duration`.
#[test]
fn a_delay_holds_the_start_value_first() {
    const DELAYED: TwStyle = TwStyle::new(BASE, [None, Some(HOVER), None, None, None])
        .with_transition(Transition {
            duration: 0.1,
            delay: 0.1,
            ..LINEAR_150MS
        });

    let mut world = world();
    let mut schedule = engine();
    let entity = spawn_tweened(&mut world, DELAYED);
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.05);
    assert_eq!(
        background(&world, entity),
        palette::SLATE_800,
        "still inside the delay"
    );
    assert_eq!(world.get::<Tweens>(entity).unwrap().len(), 1, "but running");

    tick(&mut world, &mut schedule, 0.1);
    let midway = background(&world, entity);
    assert!(
        midway.red > palette::SLATE_800.red && midway.red < palette::SLATE_400.red,
        "half a duration after the delay, half way there: {midway:?}"
    );

    tick(&mut world, &mut schedule, 0.06);
    assert_eq!(background(&world, entity), palette::SLATE_400);
}

/// A zero duration is a write, not a one-frame tween.
#[test]
fn a_zero_duration_writes_immediately() {
    const INSTANT: TwStyle = TwStyle::new(BASE, [None, Some(HOVER), None, None, None])
        .with_transition(Transition {
            duration: 0.0,
            ..LINEAR_150MS
        });

    let mut world = world();
    let mut schedule = engine();
    let entity = spawn_tweened(&mut world, INSTANT);
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.016);
    assert_eq!(background(&world, entity), palette::SLATE_400);
    assert!(world.get::<Tweens>(entity).unwrap().is_empty());
}

/// A transition covers property *groups*. A slot outside them is written the
/// moment it changes, even on an entity that has other slots in flight.
#[test]
fn a_slot_outside_the_property_list_is_written_directly() {
    const MIXED_BASE: &[Set] = &[
        (
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_800)),
        ),
        (Slot::RadiusTopLeft, SlotValue::Val(Val::Px(4.))),
    ];
    const MIXED_HOVER: &[Set] = &[
        (
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_400)),
        ),
        (Slot::RadiusTopLeft, SlotValue::Val(Val::Px(16.))),
    ];
    // `transition-colors`: the radius is in the layout group, so it is not
    // covered.
    const STYLE: TwStyle = TwStyle::new(MIXED_BASE, [None, Some(MIXED_HOVER), None, None, None])
        .with_transition(LINEAR_150MS);

    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node {
                border_radius: bevy::ui::BorderRadius::all(Val::Px(4.)),
                ..Node::DEFAULT
            },
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            STYLE,
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.016);
    assert_eq!(
        world.get::<Node>(entity).unwrap().border_radius.top_left,
        Val::Px(16.),
        "an uncovered slot jumps"
    );
    assert!(
        background(&world, entity).red < palette::SLATE_400.red,
        "while a covered one is still travelling"
    );
}

/// Counts `Changed<Node>`, standing in for `ui_layout_system`, which gates its
/// Taffy upsert on exactly that. A color tween must never trip it — otherwise
/// every hover would re-run layout for the whole tree, every frame, for the
/// length of the transition.
#[derive(Resource, Default, Debug)]
struct NodeDirtyCount(usize);

fn count_node_changes(query: Query<(), Changed<Node>>, mut count: ResMut<NodeDirtyCount>) {
    count.0 += query.iter().count();
}

#[test]
fn a_color_tween_never_dirties_the_node() {
    let mut world = world();
    world.init_resource::<NodeDirtyCount>();
    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            sync_interaction,
            apply_tw_style,
            drive_transitions,
            count_node_changes,
        )
            .chain(),
    );

    let entity = spawn_tweened(&mut world, TWEENED);
    tick(&mut world, &mut schedule, 0.0);
    let after_spawn = world.resource::<NodeDirtyCount>().0;

    set_interaction(&mut world, entity, Interaction::Hovered);
    for _ in 0..20 {
        tick(&mut world, &mut schedule, 0.016);
    }
    assert_eq!(background(&world, entity), palette::SLATE_400);
    assert_eq!(
        world.resource::<NodeDirtyCount>().0,
        after_spawn,
        "a color-only tween must not dirty Node on any of its frames"
    );
}

/// A transition describes how a value *changes*, and an entity's first style is
/// not a change — so nothing travels on the frame a style appears. That is CSS's
/// rule, and without it every styled node would fade in from its component
/// defaults.
#[test]
fn nothing_travels_on_the_frame_the_style_appears() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            // Deliberately wrong, and hovered from the start.
            BackgroundColor(Color::Srgba(palette::RED_500)),
            Interaction::Hovered,
            TWEENED,
        ))
        .id();

    tick(&mut world, &mut schedule, 0.016);
    assert_eq!(
        background(&world, entity),
        palette::SLATE_400,
        "the spawn frame writes the resolved style outright"
    );
    assert!(world.get::<Tweens>(entity).unwrap().is_empty());
}

/// Without `TimePlugin` there is no `Res<Time>`, and a system that took it
/// unconditionally would fail parameter validation rather than degrade.
#[test]
fn the_driver_does_nothing_without_a_clock() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = spawn_tweened(&mut world, TWEENED);
    schedule.run(&mut world);

    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        palette::SLATE_800,
        "the tween was created but nothing advances it"
    );
    assert_eq!(world.get::<Tweens>(entity).unwrap().len(), 1);
}

/// The whole feature, through the macro, on the class string a user would
/// actually write.
#[test]
fn a_class_string_transitions_end_to_end() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-400 \
             transition-colors duration-300 ease-linear"
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);
    assert_eq!(background(&world, entity), palette::SLATE_800);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.15);
    let midway = background(&world, entity);
    assert!(
        midway.red > palette::SLATE_800.red && midway.red < palette::SLATE_400.red,
        "half of `duration-300` in, half way there: {midway:?}"
    );

    tick(&mut world, &mut schedule, 0.15);
    assert_eq!(background(&world, entity), palette::SLATE_400);
}

/// `transition-none` names an empty property list, so the emitted style carries
/// no transition at all and every change is a write.
#[test]
fn transition_none_emits_no_transition() {
    let mut world = world();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "bg-slate-800 hover:bg-slate-400 transition-none duration-300"
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);
    assert_eq!(
        world.get::<TwStyle>(entity).unwrap().transition,
        None,
        "`transition-none` bakes no Transition"
    );

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.016);
    assert_eq!(
        background(&world, entity),
        palette::SLATE_400,
        "so the hover jumps"
    );
    assert!(world.get::<Tweens>(entity).unwrap().is_empty());
}

/// Every paint slot pads to transparent, so a `hover:bg-*` over an unpainted
/// node is the *common* case rather than an edge one — and fading it through
/// transparent black would put a grey smudge in the middle of it.
#[test]
fn fading_in_from_nothing_does_not_go_through_black() {
    let mut world = world();
    let mut schedule = engine();
    // `flex` is there for the `Node`, which is what brings the
    // `BackgroundColor` the variant writes into: the cascade never inserts.
    let entity = world
        .spawn(tailwind!(
            "flex hover:bg-red-500 transition-colors duration-100 ease-linear"
        ))
        .id();
    tick(&mut world, &mut schedule, 0.0);

    set_interaction(&mut world, entity, Interaction::Hovered);
    tick(&mut world, &mut schedule, 0.05);
    let midway = background(&world, entity);
    assert!(
        (midway.red - palette::RED_500.red).abs() < 1e-3,
        "the hue is there from the first frame: {midway:?}"
    );
    assert!(
        (midway.alpha - 0.5).abs() < 0.05,
        "and only the alpha travels: {midway:?}"
    );

    tick(&mut world, &mut schedule, 0.06);
    assert_eq!(background(&world, entity), palette::RED_500);
}

/// The plugin has to schedule the driver alongside everything else and then
/// actually run, on a `bevy` with neither picking nor rendering.
#[test]
fn the_plugin_runs_the_driver() {
    use bevy::app::App;
    use bevy_tailwind::TailwindPlugin;

    let mut app = App::new();
    app.add_plugins(TailwindPlugin);
    app.world_mut().init_resource::<Time>();
    let entity = spawn_tweened(app.world_mut(), TWEENED);
    app.update();

    app.world_mut()
        .entity_mut(entity)
        .insert(Interaction::Hovered);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(0.05));
    app.update();
    let color = background(app.world(), entity);
    assert!(
        color.red > palette::SLATE_800.red && color.red < palette::SLATE_400.red,
        "the plugin's own PostUpdate chain advanced a tween: {color:?}"
    );
}
