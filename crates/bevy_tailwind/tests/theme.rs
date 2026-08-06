//! Theme colors from this crate's own `tailwind.theme.css` and `calc()`
//! folding, end to end through the real macro.

use bevy::color::palettes::tailwind as palette;
use bevy::color::{Alpha, Color, Srgba};
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::{BackgroundColor, Node, Val};
use bevy_tailwind::{TwStyle, tailwind};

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
