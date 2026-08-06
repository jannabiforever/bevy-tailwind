//! Theme colors from this crate's own `tailwind.theme.css` and `calc()`
//! folding, end to end through the real macro.

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Alpha, Color, Srgba};
use bevy::text::{FontSize, FontWeight, TextColor, TextFont};
use bevy::ui::{BackgroundColor, Node, Val};
use bevy_tailwind::{Easing, TwStyle, tailwind};

#[test]
fn theme_tokens_are_utility_colors() {
    let background: BackgroundColor = tailwind!("bg-primary");
    assert_eq!(background.0, Color::srgba_u8(0x38, 0xbd, 0xf8, 0xff));

    // In any color position, like every built-in color.
    let text: TextColor = tailwind!("text-primary");
    assert_eq!(text.0, background.0);
}

#[test]
fn var_chains_resolve_in_file_and_into_the_palette() {
    let accent: BackgroundColor = tailwind!("bg-accent");
    assert_eq!(accent.0, Color::srgba_u8(0x38, 0xbd, 0xf8, 0xff));

    let link: BackgroundColor = tailwind!("bg-link");
    assert_eq!(link.0, Color::Srgba(palette::SKY_500));
}

#[test]
fn theme_colors_take_opacity_modifiers_and_carry_their_own_alpha() {
    let faded: BackgroundColor = tailwind!("bg-primary/50");
    assert_eq!(
        faded.0,
        Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.5)
    );

    // `rgb(239 68 68 / 0.9)` keeps its baked alpha...
    let danger: BackgroundColor = tailwind!("bg-danger");
    assert_eq!(
        danger.0,
        Color::srgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.9)
    );
    // ...unless a modifier overrides it, the same rule hex colors follow.
    let dangerish: BackgroundColor = tailwind!("bg-danger/25");
    assert_eq!(dangerish.0.alpha(), 0.25);
}

#[test]
fn hsl_and_oklch_tokens_fold_to_srgb() {
    // Both spell Tailwind's blue-500 (#3b82f6); the conversions land within
    // rounding of the hex form.
    for color in [tailwind!("bg-surface"), tailwind!("bg-brand-500")]
        .map(|background: BackgroundColor| background.0)
    {
        let Color::Srgba(Srgba {
            red, green, blue, ..
        }) = color
        else {
            panic!("theme colors expand to Color::Srgba, got {color:?}");
        };
        for (channel, expected) in [(red, 0x3bu8), (green, 0x82), (blue, 0xf6)] {
            let expected = f32::from(expected) / 255.0;
            assert!((channel - expected).abs() < 2.5 / 255.0, "{color:?}");
        }
    }
}

#[test]
fn theme_colors_ride_variants() {
    let (background, style): (BackgroundColor, TwStyle) = tailwind!("bg-primary hover:bg-accent");
    assert_eq!(background.0, Color::srgba_u8(0x38, 0xbd, 0xf8, 0xff));
    // hover is variant slot 1; the table itself is pinned byte-for-byte in
    // the macro crate's golden tests.
    assert!(style.variants[1].is_some());
}

#[test]
fn calc_expressions_fold_at_compile_time() {
    let node: Node = tailwind!(
        "w-[calc(100%/3)] h-[calc(1rem+4px)] -mt-[calc(2*4px)] max-w-[calc(100vw-10vw)] \
         p-[calc(100%_-_25%)]"
    );
    assert_eq!(node.width, Val::Percent(100.0 / 3.0));
    assert_eq!(node.height, Val::Px(20.0));
    assert_eq!(node.margin.top, Val::Px(-8.0));
    assert_eq!(node.max_width, Val::Vw(90.0));
    assert_eq!(node.padding.top, Val::Percent(75.0));

    let font: TextFont = tailwind!("text-[calc(16px*2)]");
    assert_eq!(font.font_size, FontSize::Px(32.0));
}

#[test]
fn text_tokens_shadow_and_extend_the_size_table() {
    // `--text-huge` invents a size; rem stays rem, as with `text-[2.5rem]`.
    let font: TextFont = tailwind!("text-huge");
    assert_eq!(font.font_size, FontSize::Rem(2.5));
    // `--text-sm: 15px` shadows the built-in 14px...
    let font: TextFont = tailwind!("text-sm");
    assert_eq!(font.font_size, FontSize::Px(15.0));
    // ...and the sizes the file doesn't name keep their defaults.
    let font: TextFont = tailwind!("text-base");
    assert_eq!(font.font_size, FontSize::Px(16.0));
}

#[test]
fn radius_tokens_cover_names_sides_and_the_bare_default() {
    let node: Node = tailwind!("rounded-card");
    assert_eq!(node.border_radius.top_left, Val::Px(12.0));
    assert_eq!(node.border_radius.bottom_right, Val::Px(12.0));

    // Side splitting happens before the token lookup, so names work there too.
    let node: Node = tailwind!("rounded-t-card");
    assert_eq!(node.border_radius.top_left, Val::Px(12.0));
    assert_eq!(node.border_radius.bottom_left, Val::ZERO);

    // Bare `rounded` (and side-only `rounded-t`) read `--radius`...
    let node: Node = tailwind!("rounded");
    assert_eq!(node.border_radius.top_left, Val::Px(6.0));

    // ...and a preset-style derived token folds through var() into calc().
    let node: Node = tailwind!("rounded-derived");
    assert_eq!(node.border_radius.top_left, Val::Px(8.0));

    // Built-in names the file doesn't shadow stay put.
    let node: Node = tailwind!("rounded-lg");
    assert_eq!(node.border_radius.top_left, Val::Px(8.0));
}

#[test]
fn the_spacing_token_drives_the_scale() {
    // The fixture spells out the default `--spacing: 0.25rem`, so every
    // spacing class in this whole test crate runs through the token path.
    let node: Node = tailwind!("p-4 gap-3.5 w-11");
    assert_eq!(node.padding.top, Val::Px(16.0));
    assert_eq!(node.column_gap, Val::Px(14.0));
    assert_eq!(node.width, Val::Px(44.0));
    // `p-px` stays one physical pixel regardless of the unit.
    let node: Node = tailwind!("p-px");
    assert_eq!(node.padding.top, Val::Px(1.0));
}

#[test]
fn named_spacing_steps_join_the_scale() {
    let node: Node = tailwind!("p-big w-big -mt-big gap-x-big");
    assert_eq!(node.padding.top, Val::Px(48.0));
    assert_eq!(node.width, Val::Px(48.0));
    assert_eq!(node.margin.top, Val::Px(-48.0));
    assert_eq!(node.column_gap, Val::Px(48.0));
}

#[test]
fn aspect_and_font_weight_tokens() {
    let node: Node = tailwind!("aspect-cinema");
    assert_eq!(node.aspect_ratio, Some(21.0 / 9.0));
    // Built-in names the file doesn't shadow stay put.
    let node: Node = tailwind!("aspect-video");
    assert_eq!(node.aspect_ratio, Some(16.0 / 9.0));

    let font: TextFont = tailwind!("font-thick");
    assert_eq!(font.weight, FontWeight(550));
    let font: TextFont = tailwind!("font-bold");
    assert_eq!(font.weight, FontWeight::BOLD);
}

#[test]
fn ease_tokens_and_transition_defaults() {
    let style: TwStyle = tailwind!("transition-colors ease-snappy");
    let transition = style.transition.expect("a named property list emits one");
    assert_eq!(transition.easing, Easing::cubic_bezier(0.2, 0.0, 0.0, 1.0));

    // The fixture pins `--default-transition-duration` / `-timing-function`
    // to Tailwind's own defaults, so the unset slots here read the tokens.
    let style: TwStyle = tailwind!("transition-colors");
    let transition = style.transition.expect("a named property list emits one");
    assert_eq!(transition.duration, 0.15);
    assert_eq!(transition.easing, Easing::EASE_IN_OUT);
}
