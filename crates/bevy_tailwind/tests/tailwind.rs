use bevy::camera::visibility::Visibility;
use bevy::color::palettes::tailwind as palette;
use bevy::color::{Color, Srgba};
use bevy::math::Vec2;
use bevy::text::{FontSize, FontStyle, FontWeight, Justify, TextColor, TextFont, TextLayout};
use bevy::ui::widget::TextShadow;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BoxShadow, Display, FlexDirection, GridAutoFlow,
    GridPlacement, JustifyContent, Node, Outline, Overflow, OverflowAxis, PositionType,
    RepeatedGridTrack, ShadowStyle, UiRect, Val, ZIndex,
};
use bevy_tailwind::{TwStyle, tailwind};

#[test]
fn empty_class_list_is_an_empty_bundle() {
    let _: () = tailwind!("");
}

#[test]
fn basic_flex_layout() {
    let node: Node = tailwind!("flex flex-col justify-center items-center gap-x-3");
    assert_eq!(node.display, Display::Flex);
    assert_eq!(node.flex_direction, FlexDirection::Column);
    assert_eq!(node.justify_content, JustifyContent::Center);
    assert_eq!(node.align_items, AlignItems::Center);
    assert_eq!(node.column_gap, Val::Px(12.0));
    // Untouched properties keep Bevy's defaults.
    assert_eq!(node.row_gap, Node::DEFAULT.row_gap);
    assert_eq!(node.padding, Node::DEFAULT.padding);
}

#[test]
fn hidden_maps_to_display_none() {
    let node: Node = tailwind!("hidden");
    assert_eq!(node.display, Display::None);
}

#[test]
fn later_classes_override_earlier_ones_per_side() {
    let node: Node = tailwind!("p-4 px-2 pt-1");
    assert_eq!(
        node.padding,
        UiRect {
            left: Val::Px(8.0),
            right: Val::Px(8.0),
            top: Val::Px(4.0),
            bottom: Val::Px(16.0),
        }
    );
}

#[test]
fn margins_support_auto_and_negatives() {
    let node: Node = tailwind!("mx-auto -mt-2");
    assert_eq!(node.margin.left, Val::Auto);
    assert_eq!(node.margin.right, Val::Auto);
    assert_eq!(node.margin.top, Val::Px(-8.0));
    assert_eq!(node.margin.bottom, Val::ZERO);
}

#[test]
fn sizing_scale_fractions_keywords_and_arbitrary_values() {
    let node: Node = tailwind!("w-1/2 h-screen min-h-4 max-w-[200px] basis-full");
    assert_eq!(node.width, Val::Percent(50.0));
    assert_eq!(node.height, Val::Vh(100.0));
    assert_eq!(node.min_height, Val::Px(16.0));
    assert_eq!(node.max_width, Val::Px(200.0));
    assert_eq!(node.flex_basis, Val::Percent(100.0));

    let node: Node = tailwind!("size-12");
    assert_eq!(node.width, Val::Px(48.0));
    assert_eq!(node.height, Val::Px(48.0));
}

#[test]
fn absolute_positioning_with_inset() {
    let node: Node = tailwind!("absolute inset-0 top-4");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(node.bottom, Val::Px(0.0));
    assert_eq!(node.top, Val::Px(16.0));
}

#[test]
fn flex_shorthands() {
    let node: Node = tailwind!("flex-1");
    assert_eq!(node.flex_grow, 1.0);
    assert_eq!(node.flex_shrink, 1.0);
    assert_eq!(node.flex_basis, Val::Percent(0.0));

    let node: Node = tailwind!("flex-none grow-[2.5]");
    assert_eq!(node.flex_grow, 2.5);
    assert_eq!(node.flex_shrink, 0.0);
}

#[test]
fn background_colors_from_the_palette() {
    let background: BackgroundColor = tailwind!("bg-red-500");
    assert_eq!(background.0, Color::Srgba(palette::RED_500));

    let background: BackgroundColor = tailwind!("bg-black/50");
    assert_eq!(background.0, Color::srgba(0.0, 0.0, 0.0, 0.5));

    let background: BackgroundColor = tailwind!("bg-sky-300/25");
    assert_eq!(
        background.0,
        Color::Srgba(Srgba {
            alpha: 0.25,
            ..palette::SKY_300
        })
    );

    let background: BackgroundColor = tailwind!("bg-[#22ccff]");
    assert_eq!(background.0, Color::srgba_u8(0x22, 0xcc, 0xff, 0xff));
}

#[test]
fn borders_merge_widths_and_colors() {
    let (node, border_color): (Node, BorderColor) = tailwind!("border-2 border-t-4 border-red-500");
    assert_eq!(
        node.border,
        UiRect {
            left: Val::Px(2.0),
            right: Val::Px(2.0),
            top: Val::Px(4.0),
            bottom: Val::Px(2.0),
        }
    );
    assert_eq!(
        border_color,
        BorderColor::all(Color::Srgba(palette::RED_500))
    );
}

#[test]
fn per_side_border_colors() {
    let border_color: BorderColor = tailwind!("border-t-red-500 border-b-blue-500");
    assert_eq!(border_color.top, Color::Srgba(palette::RED_500));
    assert_eq!(border_color.bottom, Color::Srgba(palette::BLUE_500));
    assert_eq!(border_color.left, BorderColor::DEFAULT.left);
    assert_eq!(border_color.right, BorderColor::DEFAULT.right);
}

#[test]
fn border_radius_with_corner_overrides() {
    let node: Node = tailwind!("rounded-lg rounded-tl-none");
    assert_eq!(node.border_radius.top_left, Val::Px(0.0));
    assert_eq!(node.border_radius.top_right, Val::Px(8.0));
    assert_eq!(node.border_radius.bottom_right, Val::Px(8.0));
    assert_eq!(node.border_radius.bottom_left, Val::Px(8.0));

    let node: Node = tailwind!("rounded-full");
    assert_eq!(node.border_radius.top_left, Val::Px(9999.0));
}

#[test]
fn z_index_positive_negative_and_arbitrary() {
    let z: ZIndex = tailwind!("z-10");
    assert_eq!(z.0, 10);

    let z: ZIndex = tailwind!("-z-[5]");
    assert_eq!(z.0, -5);
}

#[test]
fn text_styling() {
    let (font, layout, color): (TextFont, TextLayout, TextColor) =
        tailwind!("text-2xl font-bold italic text-center text-white");
    assert_eq!(font.font_size, FontSize::Px(24.0));
    assert_eq!(font.weight, FontWeight::BOLD);
    assert_eq!(font.style, FontStyle::Italic);
    assert_eq!(layout.justify, Justify::Center);
    // sRGB, not `Color::WHITE` — see `colors_always_use_the_srgba_variant`.
    assert_eq!(color.0, Color::Srgba(Srgba::WHITE));

    let font: TextFont = tailwind!("text-[1.5rem]");
    assert_eq!(font.font_size, FontSize::Rem(1.5));
}

#[test]
fn grid_layout() {
    let node: Node = tailwind!("grid grid-cols-3 grid-rows-2 gap-4 grid-flow-col");
    assert_eq!(node.display, Display::Grid);
    let columns: Vec<RepeatedGridTrack> = RepeatedGridTrack::flex(3, 1.0);
    let rows: Vec<RepeatedGridTrack> = RepeatedGridTrack::flex(2, 1.0);
    assert_eq!(node.grid_template_columns, columns);
    assert_eq!(node.grid_template_rows, rows);
    assert_eq!(node.row_gap, Val::Px(16.0));
    assert_eq!(node.column_gap, Val::Px(16.0));
    assert_eq!(node.grid_auto_flow, GridAutoFlow::Column);
}

#[test]
fn grid_placement_combinations() {
    let node: Node = tailwind!("col-span-2 row-start-1 row-end-3");
    assert_eq!(node.grid_column, GridPlacement::span(2));
    assert_eq!(node.grid_row, GridPlacement::start_end(1, 3));

    let node: Node = tailwind!("col-start-2 col-span-3");
    assert_eq!(node.grid_column, GridPlacement::start_span(2, 3));

    let node: Node = tailwind!("col-span-full");
    assert_eq!(node.grid_column, GridPlacement::start_end(1, -1));
}

#[test]
fn overflow_per_axis() {
    let node: Node = tailwind!("overflow-hidden overflow-x-scroll");
    assert_eq!(
        node.overflow,
        Overflow {
            x: OverflowAxis::Scroll,
            y: OverflowAxis::Hidden,
        }
    );
}

#[test]
fn aspect_ratios() {
    let node: Node = tailwind!("aspect-video");
    assert_eq!(node.aspect_ratio, Some(16.0 / 9.0));

    let node: Node = tailwind!("aspect-[21/9]");
    assert_eq!(node.aspect_ratio, Some(21.0 / 9.0));

    let node: Node = tailwind!("aspect-square aspect-auto");
    assert_eq!(node.aspect_ratio, None);
}

#[test]
fn visibility_component() {
    let visibility: Visibility = tailwind!("invisible");
    assert_eq!(visibility, Visibility::Hidden);
}

/// Tailwind's `shadow-sm` is `0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px
/// rgb(0 0 0 / 0.1)` — two layers, one shared alpha.
///
/// Bevy draws the `Vec` **back-to-front** while CSS paints the first-listed
/// shadow on top, so the list comes out reversed: the last element here is
/// CSS's first layer. Getting that backwards is silent, because every
/// Tailwind size uses a uniform alpha, so it is pinned explicitly.
#[test]
fn shadow_sm_layers_are_exact_and_reversed() {
    let shadow: BoxShadow = tailwind!("shadow-sm");
    let black = Color::srgba(0.0, 0.0, 0.0, 0.1);
    assert_eq!(
        shadow.0,
        vec![
            // CSS layer 2: `0 1px 2px -1px`. blur 2 -> 1, spread -1 -> -2.
            ShadowStyle {
                color: black,
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(1.0),
                spread_radius: Val::Px(-2.0),
                blur_radius: Val::Px(1.0),
            },
            // CSS layer 1: `0 1px 3px 0`. blur 3 -> 1.5, spread 0 -> 0.
            ShadowStyle {
                color: black,
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(1.0),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(1.5),
            },
        ]
    );

    // Bare `shadow` is a deprecated v4 alias for `shadow-sm`.
    let bare: BoxShadow = tailwind!("shadow");
    assert_eq!(bare.0, shadow.0);
}

#[test]
fn shadow_2xl_is_one_layer() {
    // CSS: `0 25px 50px -12px rgb(0 0 0 / 0.25)`.
    let shadow: BoxShadow = tailwind!("shadow-2xl");
    assert_eq!(
        shadow.0,
        vec![ShadowStyle {
            color: Color::srgba(0.0, 0.0, 0.0, 0.25),
            x_offset: Val::Px(0.0),
            y_offset: Val::Px(25.0),
            spread_radius: Val::Px(-24.0),
            blur_radius: Val::Px(25.0),
        }]
    );
}

/// Size and color are separate slots, so either order works — and the size
/// class's alpha applies to the color unless the color names its own.
#[test]
fn shadow_color_and_alpha_resolution() {
    let shadow: BoxShadow = tailwind!("shadow-lg shadow-red-500/40");
    let red = Color::Srgba(Srgba {
        alpha: 0.4,
        ..palette::RED_500
    });
    assert_eq!(shadow.0.len(), 2);
    assert!(shadow.0.iter().all(|layer| layer.color == red));
    // Geometry still comes from `lg`, reversed.
    assert_eq!(shadow.0[0].y_offset, Val::Px(4.0));
    assert_eq!(shadow.0[1].y_offset, Val::Px(10.0));

    let flipped: BoxShadow = tailwind!("shadow-red-500/40 shadow-lg");
    assert_eq!(flipped.0, shadow.0);

    // No modifier on the color: the size class's alpha wins over the scale's.
    let sized: BoxShadow = tailwind!("shadow-lg/25 shadow-red-500");
    assert!(sized.0.iter().all(|layer| layer.color
        == Color::Srgba(Srgba {
            alpha: 0.25,
            ..palette::RED_500
        })));

    // Neither: the scale's own alpha, on black.
    let plain: BoxShadow = tailwind!("shadow-lg");
    assert!(
        plain
            .0
            .iter()
            .all(|layer| layer.color == Color::srgba(0.0, 0.0, 0.0, 0.1))
    );
}

/// `shadow-none` is an empty component, not a missing one: Bevy skips an
/// empty `BoxShadow` before doing any work, so it is inert.
#[test]
fn shadow_none_is_empty_and_inert() {
    let shadow: BoxShadow = tailwind!("shadow-none");
    assert!(shadow.0.is_empty());

    let shadow: BoxShadow = tailwind!("shadow-xl shadow-none");
    assert!(shadow.0.is_empty());
}

/// A color with no size emits nothing at all, exactly like upstream, whose
/// color utility writes no `box-shadow` declaration.
#[test]
fn a_shadow_color_alone_emits_nothing() {
    let _: () = tailwind!("shadow-red-500");
    let _: () = tailwind!("text-shadow-red-500");
}

#[test]
fn text_shadow_collapses_to_one_layer() {
    // CSS: three layers at rgb(0 0 0 / 0.1), the largest offset 2px down.
    let shadow: TextShadow = tailwind!("text-shadow-md");
    assert_eq!(
        shadow,
        TextShadow {
            offset: Vec2::new(0.0, 2.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.271),
        }
    );

    // `text-shadow-2xs` is the one size that survives the collapse exactly:
    // CSS `0px 1px 0px rgb(0 0 0 / 0.15)`.
    let shadow: TextShadow = tailwind!("text-shadow-2xs");
    assert_eq!(
        shadow,
        TextShadow {
            offset: Vec2::new(0.0, 1.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.15),
        }
    );

    let shadow: TextShadow = tailwind!("text-shadow-lg text-shadow-sky-300");
    assert_eq!(shadow.offset, Vec2::new(0.0, 4.0));
    assert_eq!(
        shadow.color,
        Color::Srgba(Srgba {
            alpha: 0.271,
            ..palette::SKY_300
        })
    );
}

/// Unlike `BoxShadow`, `TextShadow` has no inert value — the text extractor
/// has no fully-transparent early-out — so `text-shadow-none` removes the
/// component rather than emptying it.
#[test]
fn text_shadow_none_emits_nothing() {
    let _: () = tailwind!("text-shadow-none");
    let _: () = tailwind!("text-shadow-lg text-shadow-none");
}

/// The three `Outline` fields are three independent slots, and naming any one
/// of them emits the component with the other two at `Outline`'s own defaults
/// — one pixel wide, flush against the node, white.
#[test]
fn outline_width_offset_and_color() {
    let outline: Outline = tailwind!("outline-2 outline-offset-2 outline-sky-500");
    assert_eq!(
        outline,
        Outline {
            width: Val::Px(2.0),
            offset: Val::Px(2.0),
            color: Color::Srgba(palette::SKY_500),
        }
    );

    // Bare `outline` is Tailwind's `outline-width: 1px`, and the two unnamed
    // fields match `Outline::default()` — except that white is spelled in
    // sRGB, like every other color this crate emits.
    let outline: Outline = tailwind!("outline");
    assert_eq!(outline.width, Val::Px(1.0));
    assert_eq!(outline.offset, Val::Px(0.0));
    assert_eq!(outline.color, Color::Srgba(Srgba::WHITE));
    assert_eq!(outline.width, Outline::default().width);
    assert_eq!(outline.offset, Outline::default().offset);

    // Widths are literal pixels, like border widths.
    let outline: Outline = tailwind!("outline-4");
    assert_eq!(outline.width, Val::Px(4.0));
    let outline: Outline = tailwind!("outline-[3px]");
    assert_eq!(outline.width, Val::Px(3.0));

    // A color alone still emits the component, at the default width.
    let outline: Outline = tailwind!("outline-red-500/50");
    assert_eq!(outline.width, Val::Px(1.0));
    assert_eq!(
        outline.color,
        Color::Srgba(Srgba {
            alpha: 0.5,
            ..palette::RED_500
        })
    );

    // A negative offset tucks the ring inside the node's edge.
    let outline: Outline = tailwind!("-outline-offset-2");
    assert_eq!(outline.offset, Val::Px(-2.0));
    let outline: Outline = tailwind!("outline-offset-[0.5rem]");
    assert_eq!(outline.offset, Val::Px(8.0));

    // The whole expression is `const`-evaluable, like every color.
    const RING: Outline = tailwind!("outline-2 outline-offset-2 outline-sky-500");
    assert_eq!(RING.width, Val::Px(2.0));
}

/// Bevy's `Outline` documentation asks callers to hide an outline by setting
/// its color rather than by removing the component, because inserting and
/// removing one moves the entity between archetype tables. Both hiding
/// utilities therefore emit a component that draws nothing.
#[test]
fn outline_none_and_hidden_are_inert_components() {
    let outline: Outline = tailwind!("outline-none");
    assert_eq!(outline.width, Val::Px(0.0));
    assert_eq!(outline.color, Color::Srgba(Srgba::NONE));

    // `outline-hidden` keeps the 2px ring in place, transparent.
    let outline: Outline = tailwind!("outline-hidden");
    assert_eq!(
        outline,
        Outline {
            width: Val::Px(2.0),
            offset: Val::Px(2.0),
            color: Color::Srgba(Srgba::NONE),
        }
    );

    // Per-slot last-one-wins: a later width does not bring the color back.
    let outline: Outline = tailwind!("outline-sky-500 outline-none outline-4");
    assert_eq!(outline.width, Val::Px(4.0));
    assert_eq!(outline.color, Color::Srgba(Srgba::NONE));
}

/// The emitted tuple's order and length are a public contract: user code
/// destructures it by position and type, exactly as below.
///
/// The eleven positions here are frozen. Future components may only be
/// **appended** — inserting, reordering or removing one silently
/// mis-assigns every binding in every downstream destructuring, and it
/// compiles wherever two adjacent types happen to be interchangeable.
#[test]
fn components_come_out_in_a_fixed_order() {
    let (node, background, border_color, z, font, layout, color, visibility): (
        Node,
        BackgroundColor,
        BorderColor,
        ZIndex,
        TextFont,
        TextLayout,
        TextColor,
        Visibility,
    ) = tailwind!(
        "flex p-2 bg-slate-900 border border-slate-600 z-50 \
         text-xl text-center text-white visible"
    );
    assert_eq!(node.padding, UiRect::all(Val::Px(8.0)));
    assert_eq!(background.0, Color::Srgba(palette::SLATE_900));
    assert_eq!(
        border_color,
        BorderColor::all(Color::Srgba(palette::SLATE_600))
    );
    assert_eq!(node.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(z.0, 50);
    assert_eq!(font.font_size, FontSize::Px(20.0));
    assert_eq!(layout.justify, Justify::Center);
    assert_eq!(color.0, Color::Srgba(Srgba::WHITE));
    assert_eq!(visibility, Visibility::Visible);
}

/// Positions 9 and 10, appended in a later release than the eight above.
///
/// Both destructurings must keep working: the shorter one is what code
/// written before `text-shadow-*` existed looks like, and it still binds
/// `BoxShadow` at 9.
#[test]
fn shadow_components_are_appended_after_the_original_eight() {
    let (_node, _background, _border, _z, _font, _layout, _color, _visibility, box_shadow): (
        Node,
        BackgroundColor,
        BorderColor,
        ZIndex,
        TextFont,
        TextLayout,
        TextColor,
        Visibility,
        BoxShadow,
    ) = tailwind!(
        "flex p-2 bg-slate-900 border border-slate-600 z-50 \
         text-xl text-center text-white visible shadow-md"
    );
    assert_eq!(box_shadow.0.len(), 2);

    let (
        _node,
        _background,
        _border,
        _z,
        _font,
        _layout,
        _color,
        _visibility,
        box_shadow,
        text_shadow,
    ): (
        Node,
        BackgroundColor,
        BorderColor,
        ZIndex,
        TextFont,
        TextLayout,
        TextColor,
        Visibility,
        BoxShadow,
        TextShadow,
    ) = tailwind!(
        "flex p-2 bg-slate-900 border border-slate-600 z-50 \
         text-xl text-center text-white visible shadow-md text-shadow-lg"
    );
    assert_eq!(box_shadow.0.len(), 2);
    assert_eq!(text_shadow.offset, Vec2::new(0.0, 4.0));
}

/// Position 11, appended after both shadows. As above, the older, shorter
/// destructurings keep working — this one is added, not edited into them.
#[test]
fn outline_is_appended_after_the_shadows() {
    let (
        _node,
        _background,
        _border,
        _z,
        _font,
        _layout,
        _color,
        _visibility,
        _box_shadow,
        _text_shadow,
        outline,
    ): (
        Node,
        BackgroundColor,
        BorderColor,
        ZIndex,
        TextFont,
        TextLayout,
        TextColor,
        Visibility,
        BoxShadow,
        TextShadow,
        Outline,
    ) = tailwind!(
        "flex p-2 bg-slate-900 border border-slate-600 z-50 \
         text-xl text-center text-white visible shadow-md text-shadow-lg \
         outline-2 outline-sky-500"
    );
    assert_eq!(outline.width, Val::Px(2.0));
    assert_eq!(outline.color, Color::Srgba(palette::SKY_500));

    // `Node` does not require `Outline`, so an outline class is the only
    // reason the component is there at all.
    let (node, outline): (Node, Outline) = tailwind!("flex outline-2");
    assert_eq!(node.display, Display::Flex);
    assert_eq!(outline.width, Val::Px(2.0));
}

/// Position 12, appended after `Outline`, and emitted only when a class
/// string uses a state variant. As before, the shorter destructurings above
/// are added to rather than edited — that is what proves code written against
/// an earlier release still compiles.
#[test]
fn tw_style_is_appended_after_the_outline() {
    let (
        _node,
        _background,
        _border,
        _z,
        _font,
        _layout,
        _color,
        _visibility,
        _box_shadow,
        _text_shadow,
        _outline,
        style,
    ): (
        Node,
        BackgroundColor,
        BorderColor,
        ZIndex,
        TextFont,
        TextLayout,
        TextColor,
        Visibility,
        BoxShadow,
        TextShadow,
        Outline,
        TwStyle,
    ) = tailwind!(
        "flex p-2 bg-slate-900 border border-slate-600 z-50 \
         text-xl text-center text-white visible shadow-md text-shadow-lg \
         outline-2 outline-sky-500 hover:bg-slate-700"
    );
    assert_eq!(style.base.len(), 1);
}

/// Every color class must land in the same color space.
///
/// `Color::WHITE`, `Color::BLACK` and `Color::NONE` are `LinearRgba`
/// constants while the palette is sRGB, so emitting them would make
/// `bg-white` compare unequal to a visually identical palette color and
/// would make any future interpolation between the two fail outright
/// (`try_interpolate_stable` errors across color spaces).
#[test]
fn colors_always_use_the_srgba_variant() {
    fn srgba(color: Color) -> Srgba {
        match color {
            Color::Srgba(srgba) => srgba,
            other => panic!("expected Color::Srgba, got {other:?}"),
        }
    }

    let cases: [BackgroundColor; 10] = [
        tailwind!("bg-white"),
        tailwind!("bg-white/50"),
        tailwind!("bg-black"),
        tailwind!("bg-black/50"),
        tailwind!("bg-transparent"),
        tailwind!("bg-red-500"),
        tailwind!("bg-sky-300/25"),
        tailwind!("bg-[#22ccff]"),
        tailwind!("bg-[#22ccff80]"),
        tailwind!("bg-[#22ccff]/50"),
    ];
    for case in cases {
        srgba(case.0);
    }

    let text: TextColor = tailwind!("text-white");
    srgba(text.0);
    let border: BorderColor = tailwind!("border-black");
    srgba(border.top);

    assert_eq!(srgba(cases[0].0), Srgba::WHITE);
    assert_eq!(srgba(cases[2].0), Srgba::BLACK);
    assert_eq!(srgba(cases[4].0), Srgba::NONE);
}

/// Every color expression must be `const`-evaluable.
///
/// State variants bake their values into `'static` tables, so a color that
/// only works at runtime is a color that cannot be a variant. The
/// hex-with-opacity form used to expand through `Srgba::rgb_u8`, which is
/// not a `const fn` (E0015) — this test is what keeps it from coming back.
#[test]
fn colors_are_const_expressions() {
    const PALETTE: BackgroundColor = tailwind!("bg-red-500");
    const PALETTE_ALPHA: BackgroundColor = tailwind!("bg-sky-300/25");
    const WHITE: BackgroundColor = tailwind!("bg-white");
    const WHITE_ALPHA: BackgroundColor = tailwind!("bg-white/50");
    const BLACK: BackgroundColor = tailwind!("bg-black");
    const TRANSPARENT: BackgroundColor = tailwind!("bg-transparent");
    const HEX: BackgroundColor = tailwind!("bg-[#22ccff]");
    const HEX_CHANNEL_ALPHA: BackgroundColor = tailwind!("bg-[#22ccff80]");
    const HEX_MODIFIER_ALPHA: BackgroundColor = tailwind!("bg-[#22ccff]/50");
    const TEXT: TextColor = tailwind!("text-amber-300/80");

    assert_eq!(PALETTE.0, Color::Srgba(palette::RED_500));
    assert_eq!(
        PALETTE_ALPHA.0,
        Color::Srgba(Srgba {
            alpha: 0.25,
            ..palette::SKY_300
        })
    );
    assert_eq!(WHITE.0, Color::Srgba(Srgba::WHITE));
    assert_eq!(WHITE_ALPHA.0, Color::srgba(1.0, 1.0, 1.0, 0.5));
    assert_eq!(BLACK.0, Color::Srgba(Srgba::BLACK));
    assert_eq!(TRANSPARENT.0, Color::Srgba(Srgba::NONE));
    assert_eq!(HEX.0, Color::srgba_u8(0x22, 0xcc, 0xff, 0xff));
    assert_eq!(HEX_CHANNEL_ALPHA.0, Color::srgba_u8(0x22, 0xcc, 0xff, 0x80));
    // The precomputed channels must be bit-identical to what dividing by 255
    // at runtime would have produced.
    assert_eq!(
        HEX_MODIFIER_ALPHA.0,
        Color::srgba(
            0x22 as f32 / 255.0,
            0xcc as f32 / 255.0,
            0xff as f32 / 255.0,
            0.5,
        )
    );
    assert_eq!(
        TEXT.0,
        Color::Srgba(Srgba {
            alpha: 0.8,
            ..palette::AMBER_300
        })
    );
}

#[test]
fn bundles_can_be_spawned() {
    use bevy::ecs::world::World;

    let mut world = World::new();
    let entity = world
        .spawn(tailwind!(
            "flex flex-col gap-2 p-4 bg-slate-900 rounded-lg shadow-lg text-shadow-sm \
             outline-2 outline-offset-2 outline-sky-500"
        ))
        .id();
    let node = world.get::<Node>(entity).unwrap();
    assert_eq!(node.padding, UiRect::all(Val::Px(16.0)));
    assert!(world.get::<BackgroundColor>(entity).is_some());
    // The shadow components are ordinary components in an ordinary bundle;
    // nothing but `bevy_ui` is needed to spawn them. Drawing them is
    // `bevy_ui_render`'s job, and it is not in this crate's dev-dependency.
    assert_eq!(world.get::<BoxShadow>(entity).unwrap().0.len(), 2);
    assert!(world.get::<TextShadow>(entity).is_some());
    assert_eq!(world.get::<Outline>(entity).unwrap().width, Val::Px(2.0));
}
