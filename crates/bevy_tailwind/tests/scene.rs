//! Tests for `tw`, the `bsn!` bridge, behind the `bsn` feature.
//!
//! Unlike the other suites here, these need a real `App`: resolving a scene
//! reads an `AssetServer` out of the world, so `ScenePlugin` and `AssetPlugin`
//! have to be present. Neither runs a schedule, so nothing else is pulled in.

#![cfg(feature = "bsn")]

use bevy::app::App;
use bevy::asset::AssetPlugin;
use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::ecs::hierarchy::Children;
use bevy::ecs::name::Name;
use bevy::prelude::bsn;
use bevy::scene::{ScenePlugin, WorldSceneExt};
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, Display, Node, Val, percent};
use bevy_tailwind::{TwState, TwStyle, tailwind, tw};

/// A world that can resolve scenes, and nothing more.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), ScenePlugin));
    app
}

/// The bundle lands whole, variant tables and `#[require]`d state included,
/// and children get their own.
#[test]
fn a_scene_spawns_what_the_class_string_names() {
    let mut app = app();
    let world = app.world_mut();

    let root = world
        .spawn_scene(bsn! {
            {tw(tailwind!("flex flex-col gap-4 p-6 bg-slate-800 hover:bg-slate-700"))}
            Name::new("panel")
            Children [
                (Text::new("Hello, Tailwind!") {tw(tailwind!("text-2xl font-bold text-white"))})
            ]
        })
        .unwrap()
        .id();

    let node = world.get::<Node>(root).unwrap();
    assert_eq!(node.display, Display::Flex);
    assert_eq!(node.row_gap, Val::Px(16.0));
    assert_eq!(node.padding.left, Val::Px(24.0));
    assert_eq!(
        world.get::<BackgroundColor>(root).unwrap().0,
        Color::Srgba(palette::SLATE_800)
    );

    // The variant table rode along, and so did the state component it requires.
    assert!(world.get::<TwStyle>(root).is_some());
    assert!(world.get::<TwState>(root).is_some());

    // A component `tailwind!` does not emit is untouched by the bundle.
    assert_eq!(world.get::<Name>(root).unwrap().as_str(), "panel");

    let child = world.get::<Children>(root).unwrap()[0];
    assert_eq!(
        world.get::<TextFont>(child).unwrap().font_size,
        FontSize::Px(24.0)
    );
    // sRGB, not `Color::WHITE` — see the crate's own color tests.
    assert_eq!(
        world.get::<TextColor>(child).unwrap().0,
        Color::Srgba(Srgba::WHITE)
    );
}

/// The documented collision, pinned so that it stays a documented one: `bsn!`
/// patches a component from its `Default` and are applied after bundle
/// templates, so naming a component on both sides keeps only the `bsn!` side —
/// whichever came first in the block.
#[test]
fn a_bsn_patch_of_the_same_component_wins_in_either_order() {
    let mut app = app();
    let world = app.world_mut();

    let patch_first = world
        .spawn_scene(bsn! {
            Node { width: percent(50.0) }
            {tw(tailwind!("flex p-4"))}
        })
        .unwrap()
        .id();

    let patch_last = world
        .spawn_scene(bsn! {
            {tw(tailwind!("flex p-4"))}
            Node { width: percent(50.0) }
        })
        .unwrap()
        .id();

    for entity in [patch_first, patch_last] {
        let node = world.get::<Node>(entity).unwrap();
        assert_eq!(node.width, Val::Percent(50.0));
        // `p-4` and `flex` are both gone: the patch replaced the whole `Node`.
        assert_eq!(node.padding.left, Val::Px(0.0));
        assert_eq!(node.display, Display::default());
    }
}

/// The other half of that rule: a component the class string does not name is
/// left to `bsn!` entirely, so the two compose on one entity as long as they
/// do not overlap.
#[test]
fn disjoint_components_compose() {
    let mut app = app();
    let world = app.world_mut();

    let entity = world
        .spawn_scene(bsn! {
            {tw(tailwind!("flex p-4"))}
            BackgroundColor(Color::WHITE)
        })
        .unwrap()
        .id();

    assert_eq!(
        world.get::<Node>(entity).unwrap().padding.left,
        Val::Px(16.0)
    );
    assert_eq!(
        world.get::<BackgroundColor>(entity).unwrap().0,
        Color::WHITE
    );
}
