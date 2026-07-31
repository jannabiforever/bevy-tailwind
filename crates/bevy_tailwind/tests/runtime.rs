//! Tests for the state-variant engine.
//!
//! Everything here runs against a bare `World` and a hand-built `Schedule`
//! rather than a real `App` with `UiPlugin`. That is not laziness: a headless
//! `UiPlugin` app fails parameter validation the moment it runs —
//! `ui_focus_system` alone needs `ButtonInput<MouseButton>`, `Touches` and
//! `UiStack`, and satisfying those pulls in the asset, image, window, text and
//! sprite plugins in turn. Driving `Interaction` by hand tests exactly the
//! part of the pipeline this crate owns.

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::system::{Query, ResMut};
use bevy::ecs::world::World;
use bevy::text::TextColor;
use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, BoxShadow, Interaction, Node, Outline, ShadowStyle,
    Val, ZIndex,
};
use bevy_tailwind::{
    Set, Slot, SlotValue, TailwindPlugin, TwState, TwStyle, VariantIdx, apply_tw_style,
    sync_interaction,
};

/// The engine, in the order [`TailwindPlugin`] runs it.
fn engine() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems((sync_interaction, apply_tw_style).chain());
    schedule
}

/// Stands in for `ui_layout_system`, which gates its Taffy upsert on
/// `node.is_changed()`. Counting `Changed<Node>` is how we prove a paint-only
/// state change costs no layout work.
#[derive(Resource, Default, Debug)]
struct NodeDirtyCount(usize);

fn count_node_changes(query: Query<(), Changed<Node>>, mut count: ResMut<NodeDirtyCount>) {
    count.0 += query.iter().count();
}

fn engine_with_node_counter() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems((sync_interaction, apply_tw_style, count_node_changes).chain());
    schedule
}

fn background(world: &World, entity: bevy::ecs::entity::Entity) -> Color {
    world.get::<BackgroundColor>(entity).unwrap().0
}

fn set_interaction(world: &mut World, entity: bevy::ecs::entity::Entity, to: Interaction) {
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = to;
}

// `hover:bg-slate-700 active:bg-slate-900 active:rounded-2xl` over a base of
// `bg-slate-800 rounded-lg`, in the shape the macro will bake: `base` total
// over the union {Background, RadiusTopLeft}, variants sparse.
const BASE: &[Set] = &[
    (
        Slot::Background,
        SlotValue::Color(Color::Srgba(palette::SLATE_800)),
    ),
    (Slot::RadiusTopLeft, SlotValue::Val(Val::Px(8.))),
];
const HOVER: &[Set] = &[(
    Slot::Background,
    SlotValue::Color(Color::Srgba(palette::SLATE_700)),
)];
const ACTIVE: &[Set] = &[
    (
        Slot::Background,
        SlotValue::Color(Color::Srgba(palette::SLATE_900)),
    ),
    (Slot::RadiusTopLeft, SlotValue::Val(Val::Px(16.))),
];
const HOVER_ACTIVE: TwStyle = TwStyle::new(BASE, [None, Some(HOVER), None, None, Some(ACTIVE)]);

#[test]
fn hover_applies_and_reverts_without_spurious_node_changes() {
    let mut world = World::new();
    world.init_resource::<NodeDirtyCount>();
    let mut schedule = engine_with_node_counter();

    let entity = world
        .spawn((
            Node {
                border_radius: BorderRadius::all(Val::Px(8.)),
                ..Node::DEFAULT
            },
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            HOVER_ACTIVE,
        ))
        .id();

    // Frame 1. `Added` implies `Changed`, so the base is cascaded on the spawn
    // frame — writing values that already match, so nothing moves.
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));
    let after_spawn = world.resource::<NodeDirtyCount>().0;
    assert_eq!(after_spawn, 1, "spawning dirties Node exactly once");

    // Idle frames touch nothing: no state change means the query is empty.
    for _ in 0..3 {
        schedule.run(&mut world);
    }
    assert_eq!(
        world.resource::<NodeDirtyCount>().0,
        after_spawn,
        "idle frames must not dirty Node"
    );

    // Hover is paint-only. The radius resolves to the value already there, and
    // the guarded write leaves `Node` clean — so no Taffy upsert.
    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));
    assert_eq!(
        world.resource::<NodeDirtyCount>().0,
        after_spawn,
        "a paint-only variant must not dirty Node"
    );

    // Press. `active:` outranks `hover:` on Background, and it moves the
    // radius — so `Node` is dirtied, correctly.
    set_interaction(&mut world, entity, Interaction::Pressed);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_900));
    assert_eq!(
        world.get::<Node>(entity).unwrap().border_radius.top_left,
        Val::Px(16.)
    );
    assert_eq!(world.resource::<NodeDirtyCount>().0, after_spawn + 1);

    // Release. Reverting is just the padded base being written again.
    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));
    assert_eq!(
        world.get::<Node>(entity).unwrap().border_radius.top_left,
        Val::Px(8.)
    );
    assert_eq!(world.resource::<NodeDirtyCount>().0, after_spawn + 2);
}

/// The documented ownership contract: the slots a class string names belong to
/// this crate, and a write of your own into one of them lasts only until the
/// next state change. This is inherent to any revert scheme that does not
/// snapshot, and it is pinned here so nobody "fixes" it by accident.
#[test]
fn a_user_write_to_an_owned_slot_is_clobbered_on_revert() {
    let mut world = World::new();
    let mut schedule = engine();

    let entity = world
        .spawn((
            Node::DEFAULT,
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            Interaction::Hovered,
            HOVER_ACTIVE,
        ))
        .id();
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));

    world
        .entity_mut(entity)
        .get_mut::<BackgroundColor>()
        .unwrap()
        .0 = Color::Srgba(Srgba::WHITE);
    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_800),
        "reverting to base overwrites a user write to an owned slot"
    );
}

/// The regression that forbids a winner-takes-all engine.
///
/// Two variants are active at once on *disjoint* slots. Picking a single
/// winning list and writing it would leave the loser's slots holding stale
/// values — a focus ring that stays lit after the pointer leaves, or a hover
/// tint that survives losing focus. Only a per-slot cascade gets this right.
#[test]
fn deactivating_one_of_two_live_variants_reverts_only_its_own_slots() {
    const RING_BASE: &[Set] = &[
        (
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_800)),
        ),
        (Slot::OutlineWidth, SlotValue::Val(Val::Px(0.))),
        (
            Slot::OutlineColor,
            SlotValue::Color(Color::Srgba(Srgba::NONE)),
        ),
    ];
    const RING_HOVER: &[Set] = &[(
        Slot::Background,
        SlotValue::Color(Color::Srgba(palette::SLATE_700)),
    )];
    const RING_FOCUS: &[Set] = &[
        (Slot::OutlineWidth, SlotValue::Val(Val::Px(2.))),
        (
            Slot::OutlineColor,
            SlotValue::Color(Color::Srgba(palette::SKY_500)),
        ),
    ];

    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            Outline {
                width: Val::Px(0.),
                offset: Val::Px(0.),
                color: Color::Srgba(Srgba::NONE),
            },
            TwStyle::new(
                RING_BASE,
                [None, Some(RING_HOVER), Some(RING_FOCUS), None, None],
            ),
        ))
        .id();
    schedule.run(&mut world);

    // Hover and focus at once, on disjoint slots.
    set_interaction(&mut world, entity, Interaction::Hovered);
    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::Focus, true);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(palette::SKY_500)
    );
    assert_eq!(world.get::<Outline>(entity).unwrap().width, Val::Px(2.));

    // Pointer leaves, focus stays. The ring must survive.
    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_800),
        "the hover slot reverts"
    );
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(palette::SKY_500),
        "the focus ring must NOT be lost when hover ends"
    );

    // And the mirror image: hover again, then drop focus.
    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::Focus, false);
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_700),
        "the hover tint must NOT be lost when focus ends"
    );
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(Srgba::NONE),
        "the ring reverts to its padded base"
    );
    assert_eq!(world.get::<Outline>(entity).unwrap().width, Val::Px(0.));
}

/// Bevy has no "pressed but not hovered", so `Pressed` lights both bits. That
/// normalisation lives in the mirror, once, rather than in every baked table.
#[test]
fn pressed_lights_both_hover_and_active() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = world.spawn((Node::DEFAULT, HOVER_ACTIVE)).id();
    schedule.run(&mut world);
    assert_eq!(*world.get::<TwState>(entity).unwrap(), TwState::EMPTY);

    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    let state = *world.get::<TwState>(entity).unwrap();
    assert!(state.has(VariantIdx::Hover));
    assert!(!state.has(VariantIdx::Active));

    set_interaction(&mut world, entity, Interaction::Pressed);
    schedule.run(&mut world);
    let state = *world.get::<TwState>(entity).unwrap();
    assert!(state.has(VariantIdx::Hover), "pressed implies hovered");
    assert!(state.has(VariantIdx::Active));

    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    assert_eq!(*world.get::<TwState>(entity).unwrap(), TwState::EMPTY);
}

/// The interaction mirror owns two bits and must leave the rest of the byte
/// alone — that is what lets a second mirror drive the focus bits into the
/// same component without either clobbering the other.
#[test]
fn the_interaction_mirror_only_touches_its_own_bits() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = world.spawn((Node::DEFAULT, HOVER_ACTIVE)).id();
    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::FocusWithin, true);

    set_interaction(&mut world, entity, Interaction::Pressed);
    schedule.run(&mut world);
    let state = *world.get::<TwState>(entity).unwrap();
    assert!(state.has(VariantIdx::FocusWithin), "foreign bit preserved");
    assert!(state.has(VariantIdx::Hover));
    assert!(state.has(VariantIdx::Active));

    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    let state = *world.get::<TwState>(entity).unwrap();
    assert!(state.has(VariantIdx::FocusWithin), "foreign bit preserved");
    assert!(!state.has(VariantIdx::Hover));
}

/// `Added` implies `Changed`, so an entity spawned already hovered is styled
/// on its very first frame rather than one frame late.
#[test]
fn styles_are_applied_on_the_spawn_frame() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            // Deliberately wrong: the cascade must correct it on frame one.
            BackgroundColor(Color::Srgba(palette::RED_500)),
            Interaction::Hovered,
            HOVER_ACTIVE,
        ))
        .id();

    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));
}

/// Higher-priority variants are layered over lower-priority ones, in
/// Tailwind's own registration order.
#[test]
fn variants_cascade_in_ascending_priority() {
    // Every variant fights over one slot, so the winner is unambiguous.
    const SHARED: Slot = Slot::Background;
    const P_BASE: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::SLATE_800)))];
    const P_FOCUS_WITHIN: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::RED_500)))];
    const P_HOVER: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::AMBER_500)))];
    const P_FOCUS: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::GREEN_500)))];
    const P_FOCUS_VISIBLE: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::SKY_500)))];
    const P_ACTIVE: &[Set] = &[(SHARED, SlotValue::Color(Color::Srgba(palette::VIOLET_500)))];

    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            TwStyle::new(
                P_BASE,
                [
                    Some(P_FOCUS_WITHIN),
                    Some(P_HOVER),
                    Some(P_FOCUS),
                    Some(P_FOCUS_VISIBLE),
                    Some(P_ACTIVE),
                ],
            ),
        ))
        .id();
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));

    // Switch the variants on one at a time, lowest priority first. Each one
    // must take over from the one below it.
    let expected = [
        (VariantIdx::FocusWithin, palette::RED_500),
        (VariantIdx::Hover, palette::AMBER_500),
        (VariantIdx::Focus, palette::GREEN_500),
        (VariantIdx::FocusVisible, palette::SKY_500),
        (VariantIdx::Active, palette::VIOLET_500),
    ];
    for (variant, color) in expected {
        world
            .entity_mut(entity)
            .get_mut::<TwState>()
            .unwrap()
            .set(variant, true);
        schedule.run(&mut world);
        assert_eq!(
            background(&world, entity),
            Color::Srgba(color),
            "{variant:?} must outrank everything below it"
        );
    }

    // Peel them off again, highest first.
    for (index, (variant, _)) in expected.iter().enumerate().rev() {
        world
            .entity_mut(entity)
            .get_mut::<TwState>()
            .unwrap()
            .set(*variant, false);
        schedule.run(&mut world);
        let expect = if index == 0 {
            palette::SLATE_800
        } else {
            expected[index - 1].1
        };
        assert_eq!(background(&world, entity), Color::Srgba(expect));
    }
}

/// Text lives on its own entity with no `Node`, and containers have a `Node`
/// with no `TextColor`. A slot whose component is missing is skipped rather
/// than panicking.
#[test]
fn slots_whose_component_is_absent_are_skipped() {
    const TEXT_BASE: &[Set] = &[
        (
            Slot::TextColor,
            SlotValue::Color(Color::Srgba(palette::SLATE_300)),
        ),
        // No `Outline` on this entity: this must be a no-op, not a panic.
        (
            Slot::OutlineColor,
            SlotValue::Color(Color::Srgba(Srgba::NONE)),
        ),
    ];
    const TEXT_HOVER: &[Set] = &[(
        Slot::TextColor,
        SlotValue::Color(Color::Srgba(Srgba::WHITE)),
    )];

    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            TextColor(Color::Srgba(palette::SLATE_300)),
            TwStyle::new(TEXT_BASE, [None, Some(TEXT_HOVER), None, None, None]),
        ))
        .id();

    schedule.run(&mut world);
    assert!(
        world.get::<Node>(entity).is_none(),
        "no Node on a text node"
    );
    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    assert_eq!(
        world.get::<TextColor>(entity).unwrap().0,
        Color::Srgba(Srgba::WHITE)
    );
}

/// The remaining write paths, one assertion each: per-side border colour, the
/// integer `ZIndex` slot, and the allocating `BoxShadow` slot.
#[test]
fn every_component_family_has_a_write_path() {
    const LAYER: ShadowStyle = ShadowStyle {
        color: Color::Srgba(Srgba::BLACK),
        x_offset: Val::Px(0.),
        y_offset: Val::Px(4.),
        spread_radius: Val::Px(-8.),
        blur_radius: Val::Px(3.),
    };
    const MIXED_BASE: &[Set] = &[
        (
            Slot::BorderColorTop,
            SlotValue::Color(Color::Srgba(Srgba::NONE)),
        ),
        (Slot::BorderWidthTop, SlotValue::Val(Val::Px(0.))),
        (Slot::ZIndex, SlotValue::F32(0.)),
        (Slot::BoxShadow, SlotValue::Shadow(&[])),
    ];
    const MIXED_HOVER: &[Set] = &[
        (
            Slot::BorderColorTop,
            SlotValue::Color(Color::Srgba(palette::SKY_400)),
        ),
        (Slot::BorderWidthTop, SlotValue::Val(Val::Px(2.))),
        (Slot::ZIndex, SlotValue::F32(50.)),
        (Slot::BoxShadow, SlotValue::Shadow(&[LAYER])),
    ];

    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            BoxShadow(Vec::new()),
            TwStyle::new(MIXED_BASE, [None, Some(MIXED_HOVER), None, None, None]),
        ))
        .id();
    schedule.run(&mut world);

    set_interaction(&mut world, entity, Interaction::Hovered);
    schedule.run(&mut world);
    let border = world.get::<BorderColor>(entity).unwrap();
    assert_eq!(border.top, Color::Srgba(palette::SKY_400));
    assert_eq!(
        border.left,
        Color::NONE,
        "a slot no table names is never written"
    );
    assert_eq!(world.get::<Node>(entity).unwrap().border.top, Val::Px(2.));
    assert_eq!(world.get::<ZIndex>(entity).unwrap().0, 50);
    assert_eq!(world.get::<BoxShadow>(entity).unwrap().0, vec![LAYER]);

    set_interaction(&mut world, entity, Interaction::None);
    schedule.run(&mut world);
    assert_eq!(
        world.get::<BorderColor>(entity).unwrap().top,
        Color::Srgba(Srgba::NONE)
    );
    assert_eq!(world.get::<ZIndex>(entity).unwrap().0, 0);
    assert!(world.get::<BoxShadow>(entity).unwrap().0.is_empty());
}

/// Macro output never varies with Cargo features, which is what lets a class
/// string written against one build keep compiling against another. This test
/// carries no `cfg` of its own on purpose: it must pass identically with and
/// without `--no-default-features`, so the `focus` feature can only decide
/// whether a mirror *writes* the bits, never whether they exist.
///
/// The schedule below deliberately has no focus mirror in it — that is the
/// `focus`-less build, simulated. The base still cascades, and a hand-written
/// bit still resolves, because the tables and the state byte are unconditional.
#[test]
fn focus_variants_are_inert_without_a_mirror_but_still_compile() {
    use bevy_tailwind::tailwind;

    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn((
            Node::DEFAULT,
            tailwind!(
                "bg-slate-800 focus:bg-sky-900 focus-within:bg-sky-800 \
                 focus-visible:outline-2 focus-visible:outline-sky-500"
            ),
        ))
        .id();

    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_800),
        "no mirror means no focus bits, so only the base applies"
    );
    assert_eq!(
        *world.get::<TwState>(entity).unwrap(),
        TwState::EMPTY,
        "nothing in a mirror-less build can light a focus bit"
    );

    // The slots are real, though — anything that writes the bit gets the style.
    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::Focus, true);
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SKY_900));
}

/// The plugin has to build its schedule against `bevy_ui`'s system sets and
/// then actually run, on a `bevy` with neither picking nor rendering.
///
/// With the `focus` feature on — the default — this also covers the mirror
/// being scheduled into an app that has no `InputFocusPlugin` at all: the
/// resources are missing, so the run condition never lets it fire.
#[test]
fn the_plugin_builds_and_runs() {
    use bevy::app::App;

    let mut app = App::new();
    app.add_plugins(TailwindPlugin);
    let entity = app
        .world_mut()
        .spawn((
            Node::DEFAULT,
            BackgroundColor(Color::Srgba(palette::SLATE_800)),
            Interaction::Hovered,
            HOVER_ACTIVE,
        ))
        .id();

    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::Srgba(palette::SLATE_700),
        "the plugin's own PostUpdate chain ran"
    );
}
