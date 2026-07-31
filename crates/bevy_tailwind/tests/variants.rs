//! What `hover:` / `active:` / `focus*:` classes expand to, and what the
//! engine then does with it.
//!
//! The expansion assertions read the baked tables directly, because they are
//! the contract between the macro and the runtime: `base` total over the union
//! of the variants' slots, each variant sparse. Get either wrong and the
//! symptom is a style that never reverts — visible only at runtime, and only
//! sometimes.

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::world::World;
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor, Interaction, Node, Outline, Val, ZIndex};
use bevy_tailwind::{
    Set, Slot, SlotValue, TwState, TwStyle, VariantIdx, apply_tw_style, sync_interaction, tailwind,
};

/// The engine, in the order `TailwindPlugin` runs it.
fn engine() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems((sync_interaction, apply_tw_style).chain());
    schedule
}

fn slots(sets: &[Set]) -> Vec<Slot> {
    sets.iter().map(|(slot, _)| *slot).collect()
}

fn value(sets: &[Set], wanted: Slot) -> SlotValue {
    sets.iter()
        .find(|(slot, _)| *slot == wanted)
        .unwrap_or_else(|| panic!("no {wanted:?} in {sets:?}"))
        .1
}

fn background(world: &World, entity: Entity) -> Color {
    world.get::<BackgroundColor>(entity).unwrap().0
}

/// The canonical class string, and the shape everything else rests on.
///
/// `rounded-lg` is deliberately in there: no variant names the radius, so it
/// must stay an ordinary `Node` field and stay *out* of every table. Carrying
/// unvaried slots would make the cascade rewrite them on every state change
/// for no reason.
#[test]
fn base_is_the_union_of_the_variants_and_variants_are_sparse() {
    let (node, background, style): (Node, BackgroundColor, TwStyle) =
        tailwind!("bg-slate-800 rounded-lg hover:bg-slate-700 active:bg-slate-900");

    // The ordinary components are unchanged by the presence of variants.
    assert_eq!(node.border_radius.top_left, Val::Px(8.0));
    assert_eq!(background.0, Color::Srgba(palette::SLATE_800));

    assert_eq!(slots(style.base), [Slot::Background]);
    assert_eq!(
        value(style.base, Slot::Background),
        SlotValue::Color(Color::Srgba(palette::SLATE_800))
    );

    let hover = style.variants[VariantIdx::Hover.index()].expect("no hover table");
    assert_eq!(slots(hover), [Slot::Background]);
    assert_eq!(
        value(hover, Slot::Background),
        SlotValue::Color(Color::Srgba(palette::SLATE_700))
    );

    let active = style.variants[VariantIdx::Active.index()].expect("no active table");
    assert_eq!(slots(active), [Slot::Background]);
    assert_eq!(
        value(active, Slot::Background),
        SlotValue::Color(Color::Srgba(palette::SLATE_900))
    );

    // The three variants nobody used are absent, not empty.
    for unused in [
        VariantIdx::FocusWithin,
        VariantIdx::Focus,
        VariantIdx::FocusVisible,
    ] {
        assert_eq!(style.variants[unused.index()], None, "{unused:?}");
    }
}

/// A slot a variant names but no base class sets is padded from the runtime's
/// own `Slot::default_value()`. That padding *is* the revert: without it the
/// slot would simply keep whatever the variant last wrote.
#[test]
fn slots_no_base_class_sets_are_padded_from_the_runtime_default() {
    // `border-2` sets four widths, which no variant names, so they stay out.
    // The four *colors* are named by the variant and pad to transparent.
    let (node, style): (Node, TwStyle) = tailwind!("border-2 hover:border-sky-400");
    assert_eq!(node.border.top, Val::Px(2.0));
    assert_eq!(
        slots(style.base),
        [
            Slot::BorderColorTop,
            Slot::BorderColorRight,
            Slot::BorderColorBottom,
            Slot::BorderColorLeft,
        ]
    );
    for slot in slots(style.base) {
        assert_eq!(value(style.base, slot), slot.default_value());
        assert_eq!(
            value(style.base, slot),
            SlotValue::Color(Color::Srgba(Srgba::NONE))
        );
    }

    // No base class at all: the whole expansion is the one component.
    let style: TwStyle = tailwind!("hover:bg-red-500");
    assert_eq!(
        value(style.base, Slot::Background),
        SlotValue::Color(Color::Srgba(Srgba::NONE)),
        "an unstyled background reverts to transparent, in sRGB"
    );

    // ...and where the base *does* declare the slot, that value is used.
    let (_background, style): (BackgroundColor, TwStyle) =
        tailwind!("bg-slate-800 hover:bg-slate-700");
    assert_eq!(
        value(style.base, Slot::Background),
        SlotValue::Color(Color::Srgba(palette::SLATE_800))
    );
}

/// Each variant writes into its own index of the table, in the runtime's
/// cascade order. A transposition here is silent: everything still compiles
/// and `hover:` simply behaves like `active:`.
#[test]
fn each_variant_lands_in_its_own_table_slot() {
    let focus_within: TwStyle = tailwind!("focus-within:bg-red-500");
    let hover: TwStyle = tailwind!("hover:bg-red-500");
    let focus: TwStyle = tailwind!("focus:bg-red-500");
    let focus_visible: TwStyle = tailwind!("focus-visible:bg-red-500");
    let active: TwStyle = tailwind!("active:bg-red-500");

    for (style, expected) in [
        (focus_within, VariantIdx::FocusWithin),
        (hover, VariantIdx::Hover),
        (focus, VariantIdx::Focus),
        (focus_visible, VariantIdx::FocusVisible),
        (active, VariantIdx::Active),
    ] {
        for variant in VariantIdx::ALL {
            assert_eq!(
                style.variants[variant.index()].is_some(),
                variant == expected,
                "{expected:?} leaked into {variant:?}"
            );
        }
    }
}

/// Every slot family the MVP supports, end to end through the macro.
#[test]
fn the_variantable_slot_set() {
    // The `Outline` comes along because a variant names one and no base class
    // did — the cascade writes components, it never inserts them. See
    // `an_outline_variant_brings_its_own_component`.
    let (outline, style): (Outline, TwStyle) = tailwind!(
        "hover:bg-red-500 hover:border-t-sky-400 hover:border-b-4 \
         hover:rounded-tl-lg hover:text-white hover:z-50 \
         hover:outline-2 hover:outline-offset-2 hover:outline-sky-500"
    );
    assert_eq!(outline.width, Val::Px(0.0));
    let hover = style.variants[VariantIdx::Hover.index()].unwrap();
    assert_eq!(
        slots(hover),
        [
            Slot::Background,
            Slot::BorderColorTop,
            Slot::BorderWidthBottom,
            Slot::RadiusTopLeft,
            Slot::TextColor,
            Slot::ZIndex,
            Slot::OutlineWidth,
            Slot::OutlineOffset,
            Slot::OutlineColor,
        ]
    );
    assert_eq!(
        value(hover, Slot::BorderWidthBottom),
        SlotValue::Val(Val::Px(4.0))
    );
    assert_eq!(
        value(hover, Slot::RadiusTopLeft),
        SlotValue::Val(Val::Px(8.0))
    );
    // The runtime keeps a z-index in the `F32` arm.
    assert_eq!(value(hover, Slot::ZIndex), SlotValue::F32(50.0));
    // And the base is padded across all nine.
    assert_eq!(slots(style.base), slots(hover));
}

/// Baked tables are `&'static [Set]`, so every value in them has to survive
/// const evaluation — including the two color spellings that are `const fn`
/// calls rather than constants (`Color::srgba` for a hex-plus-opacity color,
/// `Color::srgba_u8` for a plain hex one).
#[test]
fn variant_values_are_const() {
    const BUNDLE: (BackgroundColor, TwStyle) =
        tailwind!("bg-[#22ccff]/50 hover:bg-[#22ccff] active:bg-white/50");
    const STYLE: TwStyle = BUNDLE.1;
    assert_eq!(
        value(STYLE.base, Slot::Background),
        SlotValue::Color(Color::srgba(
            0x22 as f32 / 255.0,
            0xcc as f32 / 255.0,
            0xff as f32 / 255.0,
            0.5,
        ))
    );
    let hover = STYLE.variants[VariantIdx::Hover.index()].unwrap();
    assert_eq!(
        value(hover, Slot::Background),
        SlotValue::Color(Color::srgba_u8(0x22, 0xcc, 0xff, 0xff))
    );
    let active = STYLE.variants[VariantIdx::Active.index()].unwrap();
    assert_eq!(
        value(active, Slot::Background),
        SlotValue::Color(Color::srgba(1.0, 1.0, 1.0, 0.5))
    );
}

/// A class string with no variants expands exactly as it did before variants
/// existed — in particular a one-component result is still emitted bare, so
/// these bindings keep compiling.
#[test]
fn zero_variant_strings_emit_no_tw_style() {
    let _: () = tailwind!("");
    let node: Node = tailwind!("flex");
    assert_eq!(node.display, bevy::ui::Display::Flex);
    let background: BackgroundColor = tailwind!("bg-red-500");
    assert_eq!(background.0, Color::Srgba(palette::RED_500));

    let mut world = World::new();
    let entity = world.spawn(tailwind!("flex bg-red-500 rounded-lg")).id();
    assert!(
        world.get::<TwStyle>(entity).is_none(),
        "a variant-free class string must not emit a TwStyle"
    );
    // ...and therefore does not drag in the components TwStyle requires.
    assert!(world.get::<TwState>(entity).is_none());
}

/// The whole loop: what the macro bakes, spawned into a world, driven by
/// `Interaction`, applied and reverted by the engine.
#[test]
fn a_hover_style_applies_and_reverts_in_a_world() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "bg-slate-800 rounded-lg hover:bg-slate-700 active:bg-slate-900"
        ))
        .id();

    // `TwStyle` requires both driver components, so nothing else is emitted.
    assert_eq!(world.get::<Interaction>(entity), Some(&Interaction::None));
    assert_eq!(world.get::<TwState>(entity), Some(&TwState::EMPTY));

    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_800));

    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_700));

    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Pressed;
    schedule.run(&mut world);
    assert_eq!(background(&world, entity), Color::Srgba(palette::SLATE_900));

    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::None;
    schedule.run(&mut world);
    assert_eq!(
        background(&world, entity),
        Color::Srgba(palette::SLATE_800),
        "reverting is the padded base being written back"
    );
}

/// A variant on a slot the base never mentions reverts to the pad, which is
/// how `hover:` on an otherwise unstyled node behaves.
#[test]
fn a_padded_slot_reverts_to_the_bevy_default() {
    let mut world = World::new();
    let mut schedule = engine();
    // No hand-written `Outline` here: the macro supplies the invisible one,
    // because a variant names an outline slot and no base class does.
    let entity = world
        .spawn((
            Node::DEFAULT,
            tailwind!("focus-visible:outline-2 focus-visible:outline-sky-500 hover:z-50"),
        ))
        .id();
    schedule.run(&mut world);

    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::FocusVisible, true);
    schedule.run(&mut world);
    let outline = *world.get::<Outline>(entity).unwrap();
    assert_eq!(outline.width, Val::Px(2.0));
    assert_eq!(outline.color, Color::Srgba(palette::SKY_500));
    assert_eq!(world.get::<ZIndex>(entity).unwrap().0, 0);

    // Hover is a disjoint slot, so switching it on leaves the ring alone.
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);
    assert_eq!(world.get::<ZIndex>(entity).unwrap().0, 50);
    assert_eq!(
        world.get::<Outline>(entity).unwrap().color,
        Color::Srgba(palette::SKY_500)
    );

    world
        .entity_mut(entity)
        .get_mut::<TwState>()
        .unwrap()
        .set(VariantIdx::FocusVisible, false);
    schedule.run(&mut world);
    let outline = *world.get::<Outline>(entity).unwrap();
    assert_eq!(outline.width, Val::Px(0.0), "reverted to the pad");
    assert_eq!(outline.color, Color::Srgba(Srgba::NONE));
    assert_eq!(world.get::<ZIndex>(entity).unwrap().0, 50, "hover survives");
}

/// Text colors live on the text entity itself — there is no `TextColor`
/// inheritance in Bevy — so this is the shape the docs recommend.
#[test]
fn text_color_variants_work_on_a_text_entity() {
    let mut world = World::new();
    let mut schedule = engine();
    let (color, style): (TextColor, TwStyle) = tailwind!("text-slate-300 hover:text-white");
    assert_eq!(color.0, Color::Srgba(palette::SLATE_300));
    assert_eq!(slots(style.base), [Slot::TextColor]);

    let entity = world.spawn((color, style)).id();
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);
    assert_eq!(
        world.get::<TextColor>(entity).unwrap().0,
        Color::Srgba(Srgba::WHITE)
    );
}

/// Per-side border colors keep their sides. The macro's own vocabulary splits
/// widths and colors differently from the runtime's, so this is the pin on
/// the mapping between them.
#[test]
fn per_side_border_variants_keep_their_side() {
    let mut world = World::new();
    let mut schedule = engine();
    let entity = world
        .spawn(tailwind!(
            "border-2 border-slate-600 hover:border-t-sky-400"
        ))
        .id();
    schedule.run(&mut world);
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);

    let border = *world.get::<BorderColor>(entity).unwrap();
    assert_eq!(border.top, Color::Srgba(palette::SKY_400));
    assert_eq!(
        border.bottom,
        Color::Srgba(palette::SLATE_600),
        "only the top edge is varied"
    );

    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::None;
    schedule.run(&mut world);
    assert_eq!(
        world.get::<BorderColor>(entity).unwrap().top,
        Color::Srgba(palette::SLATE_600)
    );
}
