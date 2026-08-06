//! The class dispatcher: maps a single Tailwind utility class onto
//! [`Styles`].

use crate::animate::try_animate;
use crate::color::{ColorKind, ColorValue, parse_color};
use crate::shadow::{set_bare_box_shadow, try_shadow};
use crate::style::{NodeProp, Styles};
use crate::transition::try_transition;
use crate::value::{FontSize, FontWeight, Value};
use crate::values::{
    Length, LengthOpts, ScreenAxis, arbitrary, parse_calc, parse_css_length, parse_length,
    parse_number,
};

use NodeProp::*;

const MARGIN_ALL: &[NodeProp] = &[MarginLeft, MarginRight, MarginTop, MarginBottom];
const PADDING_ALL: &[NodeProp] = &[PaddingLeft, PaddingRight, PaddingTop, PaddingBottom];
const BORDER_ALL: &[NodeProp] = &[BorderLeft, BorderRight, BorderTop, BorderBottom];
const INSET_ALL: &[NodeProp] = &[Left, Right, Top, Bottom];
const RADIUS_ALL: &[NodeProp] = &[
    RadiusTopLeft,
    RadiusTopRight,
    RadiusBottomRight,
    RadiusBottomLeft,
];

/// Applies one utility class to `styles`, or explains why it can't.
pub fn apply_class(styles: &mut Styles, class: &str) -> Result<(), String> {
    if let Some(rest) = class.strip_prefix('-') {
        return apply_negative(styles, rest, class);
    }
    if try_exact(styles, class) {
        return Ok(());
    }
    try_family(styles, class)
}

/// A fieldless variant of a `bevy::ui` enum, e.g. `Display::Flex`.
fn ui(ty: &'static str, variant: &'static str) -> Value {
    Value::Variant(ty, variant)
}

fn px(value: f32) -> Value {
    Value::Val(Length::Px(value))
}

/// The fully transparent color, for the classes that hide rather than paint.
fn transparent() -> Value {
    Value::Color(ColorValue {
        kind: ColorKind::Transparent,
        alpha: None,
    })
}

/// Every fixed-name class. Kept in sync with [`try_exact`] (checked by a
/// unit test) and used for typo suggestions.
pub const KNOWN_EXACT: &[&str] = &[
    "flex",
    "grid",
    "block",
    "hidden",
    "relative",
    "absolute",
    "visible",
    "invisible",
    "box-border",
    "box-content",
    "flex-row",
    "flex-row-reverse",
    "flex-col",
    "flex-col-reverse",
    "flex-wrap",
    "flex-wrap-reverse",
    "flex-nowrap",
    "flex-1",
    "flex-auto",
    "flex-initial",
    "flex-none",
    "grow",
    "grow-0",
    "shrink",
    "shrink-0",
    "justify-normal",
    "justify-start",
    "justify-end",
    "justify-center",
    "justify-between",
    "justify-around",
    "justify-evenly",
    "justify-stretch",
    "items-start",
    "items-end",
    "items-center",
    "items-baseline",
    "items-stretch",
    "content-normal",
    "content-start",
    "content-end",
    "content-center",
    "content-between",
    "content-around",
    "content-evenly",
    "content-stretch",
    "self-auto",
    "self-start",
    "self-end",
    "self-center",
    "self-stretch",
    "self-baseline",
    "justify-items-normal",
    "justify-items-start",
    "justify-items-end",
    "justify-items-center",
    "justify-items-stretch",
    "justify-self-auto",
    "justify-self-start",
    "justify-self-end",
    "justify-self-center",
    "justify-self-stretch",
    "place-content-center",
    "place-content-start",
    "place-content-end",
    "place-content-between",
    "place-content-around",
    "place-content-evenly",
    "place-content-stretch",
    "place-items-start",
    "place-items-end",
    "place-items-center",
    "place-items-baseline",
    "place-items-stretch",
    "place-self-auto",
    "place-self-start",
    "place-self-end",
    "place-self-center",
    "place-self-stretch",
    "grid-flow-row",
    "grid-flow-col",
    "grid-flow-dense",
    "grid-flow-row-dense",
    "grid-flow-col-dense",
    "aspect-square",
    "aspect-video",
    "aspect-auto",
    "border",
    "rounded",
    // As with the shadow sizes below, only bare `outline` is dispatched by
    // `try_exact`; the other two are family-dispatched and listed here so
    // that typos suggest them.
    "outline",
    "outline-none",
    "outline-hidden",
    // Only bare `shadow` is dispatched by `try_exact`; the sizes below are
    // family-dispatched and listed purely so that typos suggest them. That
    // works because this list's exhaustiveness test goes through
    // `apply_class`, not `try_exact`.
    "shadow",
    "shadow-2xs",
    "shadow-xs",
    "shadow-sm",
    "shadow-md",
    "shadow-lg",
    "shadow-xl",
    "shadow-2xl",
    "shadow-none",
    "text-shadow-2xs",
    "text-shadow-xs",
    "text-shadow-sm",
    "text-shadow-md",
    "text-shadow-lg",
    "text-shadow-none",
    // Family-dispatched as well, and listed for the same reason. Note the
    // absence of `transition-transform`: it is rejected with a reason, and
    // suggesting it would be suggesting a compile error.
    "transition",
    "transition-all",
    "transition-colors",
    "transition-opacity",
    "transition-shadow",
    "transition-none",
    "duration-initial",
    "ease-linear",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "ease-initial",
    "animate-spin",
    "animate-ping",
    "animate-pulse",
    "animate-bounce",
    "animate-none",
    "italic",
    "not-italic",
    "font-thin",
    "font-extralight",
    "font-light",
    "font-normal",
    "font-medium",
    "font-semibold",
    "font-bold",
    "font-extrabold",
    "font-black",
    "text-left",
    "text-center",
    "text-right",
    "text-justify",
    "text-start",
    "text-end",
];

fn try_exact(s: &mut Styles, class: &str) -> bool {
    match class {
        "flex" => s.set(Display, ui("Display", "Flex")),
        "grid" => s.set(Display, ui("Display", "Grid")),
        "block" => s.set(Display, ui("Display", "Block")),
        "hidden" => s.set(Display, ui("Display", "None")),

        "relative" => s.set(PositionType, ui("PositionType", "Relative")),
        "absolute" => s.set(PositionType, ui("PositionType", "Absolute")),

        "visible" => s.visibility = Some("Visible"),
        "invisible" => s.visibility = Some("Hidden"),

        "box-border" => s.set(BoxSizing, ui("BoxSizing", "BorderBox")),
        "box-content" => s.set(BoxSizing, ui("BoxSizing", "ContentBox")),

        "flex-row" => s.set(FlexDirection, ui("FlexDirection", "Row")),
        "flex-row-reverse" => s.set(FlexDirection, ui("FlexDirection", "RowReverse")),
        "flex-col" => s.set(FlexDirection, ui("FlexDirection", "Column")),
        "flex-col-reverse" => s.set(FlexDirection, ui("FlexDirection", "ColumnReverse")),

        "flex-wrap" => s.set(FlexWrap, ui("FlexWrap", "Wrap")),
        "flex-wrap-reverse" => s.set(FlexWrap, ui("FlexWrap", "WrapReverse")),
        "flex-nowrap" => s.set(FlexWrap, ui("FlexWrap", "NoWrap")),

        "flex-1" => flex_shorthand(s, 1.0, 1.0, Length::Percent(0.0)),
        "flex-auto" => flex_shorthand(s, 1.0, 1.0, Length::Auto),
        "flex-initial" => flex_shorthand(s, 0.0, 1.0, Length::Auto),
        "flex-none" => flex_shorthand(s, 0.0, 0.0, Length::Auto),

        "grow" => s.set(FlexGrow, Value::F32(1.0)),
        "grow-0" => s.set(FlexGrow, Value::F32(0.0)),
        "shrink" => s.set(FlexShrink, Value::F32(1.0)),
        "shrink-0" => s.set(FlexShrink, Value::F32(0.0)),

        "justify-normal" => s.set(JustifyContent, ui("JustifyContent", "Default")),
        "justify-start" => s.set(JustifyContent, ui("JustifyContent", "FlexStart")),
        "justify-end" => s.set(JustifyContent, ui("JustifyContent", "FlexEnd")),
        "justify-center" => s.set(JustifyContent, ui("JustifyContent", "Center")),
        "justify-between" => s.set(JustifyContent, ui("JustifyContent", "SpaceBetween")),
        "justify-around" => s.set(JustifyContent, ui("JustifyContent", "SpaceAround")),
        "justify-evenly" => s.set(JustifyContent, ui("JustifyContent", "SpaceEvenly")),
        "justify-stretch" => s.set(JustifyContent, ui("JustifyContent", "Stretch")),

        "items-start" => s.set(AlignItems, ui("AlignItems", "FlexStart")),
        "items-end" => s.set(AlignItems, ui("AlignItems", "FlexEnd")),
        "items-center" => s.set(AlignItems, ui("AlignItems", "Center")),
        "items-baseline" => s.set(AlignItems, ui("AlignItems", "Baseline")),
        "items-stretch" => s.set(AlignItems, ui("AlignItems", "Stretch")),

        "content-normal" => s.set(AlignContent, ui("AlignContent", "Default")),
        "content-start" => s.set(AlignContent, ui("AlignContent", "FlexStart")),
        "content-end" => s.set(AlignContent, ui("AlignContent", "FlexEnd")),
        "content-center" => s.set(AlignContent, ui("AlignContent", "Center")),
        "content-between" => s.set(AlignContent, ui("AlignContent", "SpaceBetween")),
        "content-around" => s.set(AlignContent, ui("AlignContent", "SpaceAround")),
        "content-evenly" => s.set(AlignContent, ui("AlignContent", "SpaceEvenly")),
        "content-stretch" => s.set(AlignContent, ui("AlignContent", "Stretch")),

        "self-auto" => s.set(AlignSelf, ui("AlignSelf", "Auto")),
        "self-start" => s.set(AlignSelf, ui("AlignSelf", "FlexStart")),
        "self-end" => s.set(AlignSelf, ui("AlignSelf", "FlexEnd")),
        "self-center" => s.set(AlignSelf, ui("AlignSelf", "Center")),
        "self-stretch" => s.set(AlignSelf, ui("AlignSelf", "Stretch")),
        "self-baseline" => s.set(AlignSelf, ui("AlignSelf", "Baseline")),

        "justify-items-normal" => s.set(JustifyItems, ui("JustifyItems", "Default")),
        "justify-items-start" => s.set(JustifyItems, ui("JustifyItems", "Start")),
        "justify-items-end" => s.set(JustifyItems, ui("JustifyItems", "End")),
        "justify-items-center" => s.set(JustifyItems, ui("JustifyItems", "Center")),
        "justify-items-stretch" => s.set(JustifyItems, ui("JustifyItems", "Stretch")),

        "justify-self-auto" => s.set(JustifySelf, ui("JustifySelf", "Auto")),
        "justify-self-start" => s.set(JustifySelf, ui("JustifySelf", "Start")),
        "justify-self-end" => s.set(JustifySelf, ui("JustifySelf", "End")),
        "justify-self-center" => s.set(JustifySelf, ui("JustifySelf", "Center")),
        "justify-self-stretch" => s.set(JustifySelf, ui("JustifySelf", "Stretch")),

        "place-content-center" => place_content(s, "Center"),
        "place-content-start" => place_content(s, "Start"),
        "place-content-end" => place_content(s, "End"),
        "place-content-between" => place_content(s, "SpaceBetween"),
        "place-content-around" => place_content(s, "SpaceAround"),
        "place-content-evenly" => place_content(s, "SpaceEvenly"),
        "place-content-stretch" => place_content(s, "Stretch"),

        "place-items-start" => place_items(s, "Start"),
        "place-items-end" => place_items(s, "End"),
        "place-items-center" => place_items(s, "Center"),
        "place-items-baseline" => place_items(s, "Baseline"),
        "place-items-stretch" => place_items(s, "Stretch"),

        "place-self-auto" => place_self(s, "Auto"),
        "place-self-start" => place_self(s, "Start"),
        "place-self-end" => place_self(s, "End"),
        "place-self-center" => place_self(s, "Center"),
        "place-self-stretch" => place_self(s, "Stretch"),

        "grid-flow-row" => s.set(GridAutoFlow, ui("GridAutoFlow", "Row")),
        "grid-flow-col" => s.set(GridAutoFlow, ui("GridAutoFlow", "Column")),
        "grid-flow-dense" => s.set(GridAutoFlow, ui("GridAutoFlow", "RowDense")),
        "grid-flow-row-dense" => s.set(GridAutoFlow, ui("GridAutoFlow", "RowDense")),
        "grid-flow-col-dense" => s.set(GridAutoFlow, ui("GridAutoFlow", "ColumnDense")),

        "border" => s.set_all(BORDER_ALL, px(1.0)),
        // Tailwind's bare `outline` is `outline-width: 1px`.
        "outline" => s.outline_width = Some(px(1.0)),

        // Bare `shadow` has no `-`, so unlike the rest of the family it
        // cannot be dispatched by prefix.
        "shadow" => set_bare_box_shadow(s),

        "italic" => s.font_style = Some("Italic"),
        "not-italic" => s.font_style = Some("Normal"),

        "text-left" => s.text_justify = Some("Left"),
        "text-center" => s.text_justify = Some("Center"),
        "text-right" => s.text_justify = Some("Right"),
        "text-justify" => s.text_justify = Some("Justified"),
        "text-start" => s.text_justify = Some("Start"),
        "text-end" => s.text_justify = Some("End"),

        _ => return false,
    }
    true
}

fn flex_shorthand(s: &mut Styles, grow: f32, shrink: f32, basis: Length) {
    s.set(FlexGrow, Value::F32(grow));
    s.set(FlexShrink, Value::F32(shrink));
    s.set(FlexBasis, Value::Val(basis));
}

fn place_content(s: &mut Styles, variant: &'static str) {
    s.set(AlignContent, ui("AlignContent", variant));
    s.set(JustifyContent, ui("JustifyContent", variant));
}

fn place_items(s: &mut Styles, variant: &'static str) {
    s.set(AlignItems, ui("AlignItems", variant));
    s.set(JustifyItems, ui("JustifyItems", variant));
}

fn place_self(s: &mut Styles, variant: &'static str) {
    s.set(AlignSelf, ui("AlignSelf", variant));
    s.set(JustifySelf, ui("JustifySelf", variant));
}

fn aspect_ratio(ratio: f32) -> Value {
    Value::AspectRatio(Some(ratio))
}

/// Length-valued utility families: `(prefix, target slots, accepted values)`.
///
/// Order matters: longer prefixes must come before their shorter siblings
/// (`px-` before `p-`, `inset-x-` before `inset-`).
const LENGTH_FAMILIES: &[(&str, &[NodeProp], LengthOpts)] = &[
    (
        "min-w-",
        &[MinWidth],
        LengthOpts::SIZE.with_screen(ScreenAxis::X),
    ),
    (
        "min-h-",
        &[MinHeight],
        LengthOpts::SIZE.with_screen(ScreenAxis::Y),
    ),
    (
        "max-w-",
        &[MaxWidth],
        LengthOpts::SIZE.with_screen(ScreenAxis::X),
    ),
    (
        "max-h-",
        &[MaxHeight],
        LengthOpts::SIZE.with_screen(ScreenAxis::Y),
    ),
    ("w-", &[Width], LengthOpts::SIZE.with_screen(ScreenAxis::X)),
    ("h-", &[Height], LengthOpts::SIZE.with_screen(ScreenAxis::Y)),
    ("size-", &[Width, Height], LengthOpts::SIZE),
    ("basis-", &[FlexBasis], LengthOpts::SIZE),
    ("gap-x-", &[ColumnGap], LengthOpts::SPACING),
    ("gap-y-", &[RowGap], LengthOpts::SPACING),
    ("gap-", &[RowGap, ColumnGap], LengthOpts::SPACING),
    ("px-", &[PaddingLeft, PaddingRight], LengthOpts::SPACING),
    ("py-", &[PaddingTop, PaddingBottom], LengthOpts::SPACING),
    ("pt-", &[PaddingTop], LengthOpts::SPACING),
    ("pr-", &[PaddingRight], LengthOpts::SPACING),
    ("pb-", &[PaddingBottom], LengthOpts::SPACING),
    ("pl-", &[PaddingLeft], LengthOpts::SPACING),
    ("p-", PADDING_ALL, LengthOpts::SPACING),
    ("mx-", &[MarginLeft, MarginRight], LengthOpts::MARGIN),
    ("my-", &[MarginTop, MarginBottom], LengthOpts::MARGIN),
    ("mt-", &[MarginTop], LengthOpts::MARGIN),
    ("mr-", &[MarginRight], LengthOpts::MARGIN),
    ("mb-", &[MarginBottom], LengthOpts::MARGIN),
    ("ml-", &[MarginLeft], LengthOpts::MARGIN),
    ("m-", MARGIN_ALL, LengthOpts::MARGIN),
    ("inset-x-", &[Left, Right], LengthOpts::INSET),
    ("inset-y-", &[Top, Bottom], LengthOpts::INSET),
    ("inset-", INSET_ALL, LengthOpts::INSET),
    ("top-", &[Top], LengthOpts::INSET),
    ("right-", &[Right], LengthOpts::INSET),
    ("bottom-", &[Bottom], LengthOpts::INSET),
    ("left-", &[Left], LengthOpts::INSET),
];

fn try_family(s: &mut Styles, class: &str) -> Result<(), String> {
    // The shadow families are intercepted first, and must stay first:
    // `inset-shadow-*` and `inset-ring-*` are otherwise eaten by the
    // `inset-` entry of `LENGTH_FAMILIES` just below, and `text-shadow-*` by
    // the `text-` handler further down. Both collisions fail as a misleading
    // "invalid value" rather than as a missing feature.
    if let Some(result) = try_shadow(s, class) {
        return result;
    }

    // The motion families collide with nothing, but they are grouped with the
    // interceptor above because they too are whole families dispatched from one
    // module rather than one prefix at a time.
    if let Some(result) = try_transition(s, class) {
        return result;
    }
    if let Some(result) = try_animate(s, class) {
        return result;
    }

    // Length-valued families.
    for (prefix, props, opts) in LENGTH_FAMILIES {
        if let Some(value) = class.strip_prefix(prefix) {
            return match parse_length(value, *opts) {
                Some(len) => {
                    s.set_all(props, Value::Val(len));
                    Ok(())
                }
                None => Err(invalid_value(class, value)),
            };
        }
    }

    if let Some(value) = class.strip_prefix("bg-") {
        return match parse_color(value) {
            Some(color) => {
                s.background = Some(Value::Color(color));
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }

    if let Some(value) = class.strip_prefix("text-") {
        return text_value(s, class, value);
    }

    if let Some(value) = class.strip_prefix("font-") {
        return font_value(s, class, value);
    }

    if let Some(value) = class.strip_prefix("overflow-") {
        return overflow_value(s, class, value);
    }

    // Bare `rounded` rides along so its default can read the theme's
    // `--radius`; it lives here rather than in `try_exact`, which cannot
    // report a broken token.
    if class == "rounded" || class.starts_with("rounded-") {
        let rest = class.strip_prefix("rounded-").unwrap_or("");
        return rounded_value(s, class, rest);
    }

    if let Some(rest) = class.strip_prefix("border-") {
        return border_value(s, class, rest);
    }

    if let Some(rest) = class.strip_prefix("outline-") {
        return outline_value(s, class, rest);
    }

    if let Some(value) = class.strip_prefix("grow-") {
        return match parse_float(value) {
            Some(v) => {
                s.set(FlexGrow, Value::F32(v));
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }
    if let Some(value) = class.strip_prefix("shrink-") {
        return match parse_float(value) {
            Some(v) => {
                s.set(FlexShrink, Value::F32(v));
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }

    if let Some(value) = class.strip_prefix("z-") {
        return z_value(s, class, value, false);
    }

    if let Some(value) = class.strip_prefix("aspect-") {
        return aspect_value(s, class, value);
    }

    if let Some(value) = class.strip_prefix("grid-cols-") {
        return match grid_template(value) {
            Some(tracks) => {
                s.set(GridTemplateColumns, tracks);
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }
    if let Some(value) = class.strip_prefix("grid-rows-") {
        return match grid_template(value) {
            Some(tracks) => {
                s.set(GridTemplateRows, tracks);
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }

    if let Some(value) = class.strip_prefix("col-") {
        return grid_placement_value(&mut s.grid_column, class, value);
    }
    if let Some(value) = class.strip_prefix("row-") {
        return grid_placement_value(&mut s.grid_row, class, value);
    }

    Err(unknown_class(class))
}

fn parse_float(value: &str) -> Option<f32> {
    if let Some(inner) = arbitrary(value) {
        return parse_number(inner);
    }
    parse_number(value)
}

fn text_value(s: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    // `--text-*` theme tokens shadow the built-in sizes and add new ones
    // (`--text-huge` enables `text-huge`).
    if let Some(resolved) = crate::theme::token(&format!("text-{value}")) {
        let token = resolved?;
        return match font_size_value(&token) {
            Some(size) => {
                s.font_size = Some(size);
                Ok(())
            }
            None => Err(format!(
                "theme token `--text-{value}` has unsupported value `{token}`; \
                 use px, rem, or a viewport unit"
            )),
        };
    }
    const SIZES: &[(&str, f32)] = &[
        ("xs", 12.0),
        ("sm", 14.0),
        ("base", 16.0),
        ("lg", 18.0),
        ("xl", 20.0),
        ("2xl", 24.0),
        ("3xl", 30.0),
        ("4xl", 36.0),
        ("5xl", 48.0),
        ("6xl", 60.0),
        ("7xl", 72.0),
        ("8xl", 96.0),
        ("9xl", 128.0),
    ];
    if let Some((_, size)) = SIZES.iter().find(|(name, _)| *name == value) {
        s.font_size = Some(Value::FontSize(FontSize::Px(*size)));
        return Ok(());
    }
    // Arbitrary font sizes: `text-[18px]`, `text-[1.5rem]`, `text-[4vw]`.
    if let Some(inner) = arbitrary(value)
        && !inner.starts_with('#')
    {
        return match font_size_value(inner) {
            Some(size) => {
                s.font_size = Some(size);
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }
    match parse_color(value) {
        Some(color) => {
            s.text_color = Some(Value::Color(color));
            Ok(())
        }
        None => Err(invalid_value(class, value)),
    }
}

/// A font size from a CSS-ish length: `rem` stays `FontSize::Rem`, the rest
/// go through [`parse_css_length`], so `calc()` folds here too.
fn font_size_value(inner: &str) -> Option<Value> {
    if let Some(rem) = inner.strip_suffix("rem")
        && let Some(v) = parse_number(rem)
    {
        return Some(Value::FontSize(FontSize::Rem(v)));
    }
    let size = match parse_css_length(inner)? {
        Length::Px(v) => FontSize::Px(v),
        Length::Vw(v) => FontSize::Vw(v),
        Length::Vh(v) => FontSize::Vh(v),
        Length::VMin(v) => FontSize::VMin(v),
        Length::VMax(v) => FontSize::VMax(v),
        _ => return None,
    };
    Some(Value::FontSize(size))
}

fn overflow_value(s: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    let (axes, value): (&[NodeProp], &str) = if let Some(rest) = value.strip_prefix("x-") {
        (&[OverflowX], rest)
    } else if let Some(rest) = value.strip_prefix("y-") {
        (&[OverflowY], rest)
    } else {
        (&[OverflowX, OverflowY], value)
    };
    let variant = match value {
        "visible" => "Visible",
        "hidden" => "Hidden",
        "clip" => "Clip",
        // Bevy has no auto overflow; scrolling is the closest behavior.
        "scroll" | "auto" => "Scroll",
        _ => return Err(invalid_value(class, value)),
    };
    s.set_all(axes, ui("OverflowAxis", variant));
    Ok(())
}

fn rounded_value(s: &mut Styles, class: &str, rest: &str) -> Result<(), String> {
    let (corners, size): (&[NodeProp], &str) = match rest.split_once('-') {
        Some((side, size)) => match corner_props(side) {
            Some(corners) => (corners, size),
            None => (RADIUS_ALL, rest),
        },
        None => match corner_props(rest) {
            Some(corners) => (corners, ""),
            None => (RADIUS_ALL, rest),
        },
    };
    // `--radius-*` theme tokens shadow the scale and add names; bare
    // `rounded` (and side-only `rounded-t`) read `--radius`, the token
    // preset files use for their base radius.
    let token_key = if size.is_empty() {
        "radius".to_string()
    } else {
        format!("radius-{size}")
    };
    if let Some(resolved) = crate::theme::token(&token_key) {
        let token = resolved?;
        return match parse_css_length(&token) {
            Some(len) => {
                s.set_all(corners, Value::Val(len));
                Ok(())
            }
            None => Err(format!(
                "theme token `--{token_key}` has unsupported value `{token}`"
            )),
        };
    }
    let radius = match size {
        "" => px(4.0),
        "none" => px(0.0),
        "xs" => px(2.0),
        "sm" => px(4.0),
        "md" => px(6.0),
        "lg" => px(8.0),
        "xl" => px(12.0),
        "2xl" => px(16.0),
        "3xl" => px(24.0),
        "4xl" => px(32.0),
        "full" => px(9999.0),
        _ => match arbitrary(size).and_then(parse_css_length) {
            Some(len) => Value::Val(len),
            None => return Err(invalid_value(class, size)),
        },
    };
    s.set_all(corners, radius);
    Ok(())
}

fn corner_props(side: &str) -> Option<&'static [NodeProp]> {
    Some(match side {
        "t" => &[RadiusTopLeft, RadiusTopRight],
        "r" => &[RadiusTopRight, RadiusBottomRight],
        "b" => &[RadiusBottomRight, RadiusBottomLeft],
        "l" => &[RadiusTopLeft, RadiusBottomLeft],
        "tl" => &[RadiusTopLeft],
        "tr" => &[RadiusTopRight],
        "br" => &[RadiusBottomRight],
        "bl" => &[RadiusBottomLeft],
        _ => return None,
    })
}

/// `top, right, bottom, left` indices into [`Styles::border_color`].
fn border_side(side: &str) -> Option<(&'static [NodeProp], &'static [usize])> {
    Some(match side {
        "t" => (&[BorderTop], &[0]),
        "r" => (&[BorderRight], &[1]),
        "b" => (&[BorderBottom], &[2]),
        "l" => (&[BorderLeft], &[3]),
        "x" => (&[BorderLeft, BorderRight], &[1, 3]),
        "y" => (&[BorderTop, BorderBottom], &[0, 2]),
        _ => return None,
    })
}

fn border_value(s: &mut Styles, class: &str, rest: &str) -> Result<(), String> {
    let (width_props, color_slots, value): (&[NodeProp], &[usize], &str) =
        match rest.split_once('-') {
            Some((side, value)) => match border_side(side) {
                Some((props, slots)) => (props, slots, value),
                None => (BORDER_ALL, &[0, 1, 2, 3], rest),
            },
            None => match border_side(rest) {
                Some((props, slots)) => (props, slots, ""),
                None => (BORDER_ALL, &[0, 1, 2, 3], rest),
            },
        };

    // Bare side (`border-x`) means a one-pixel border, like bare `border`.
    if value.is_empty() {
        s.set_all(width_props, px(1.0));
        return Ok(());
    }
    // Widths are literal pixel counts in Tailwind: `border-2` is 2px.
    if let Some(width) = parse_number(value) {
        s.set_all(width_props, px(width));
        return Ok(());
    }
    if let Some(len) = arbitrary(value).and_then(parse_css_length) {
        s.set_all(width_props, Value::Val(len));
        return Ok(());
    }
    if let Some(color) = parse_color(value) {
        let color = Value::Color(color);
        for &slot in color_slots {
            s.border_color[slot] = Some(color.clone());
        }
        return Ok(());
    }
    Err(invalid_value(class, value))
}

/// Everything after `outline-`.
///
/// Width and color share one prefix, and are told apart exactly the way
/// [`border_value`] tells them apart: a bare number is a literal pixel count
/// (`outline-2` is 2px, not the 8px the spacing scale would give), an
/// arbitrary value is a CSS length, and anything left over is tried as a
/// color.
fn outline_value(s: &mut Styles, class: &str, rest: &str) -> Result<(), String> {
    if let Some(value) = rest.strip_prefix("offset-") {
        return match outline_length(value) {
            Some(len) => {
                s.outline_offset = Some(Value::Val(len));
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }

    match rest {
        // `outline-style: none`. Bevy has no outline style, so "no outline"
        // is a zero-width transparent one -- inert either way, since the
        // layout pass clamps a resolved outline width at zero. It stays a
        // component on purpose: Bevy's own `Outline` documentation asks
        // callers to hide an outline by color rather than by removing it,
        // because inserting and removing one moves the entity between
        // archetype tables.
        "none" => {
            s.outline_width = Some(px(0.0));
            s.outline_color = Some(transparent());
            return Ok(());
        }
        // `outline: 2px solid transparent; outline-offset: 2px` -- the
        // utility that keeps an outline in the layout while hiding it.
        "hidden" => {
            s.outline_width = Some(px(2.0));
            s.outline_offset = Some(px(2.0));
            s.outline_color = Some(transparent());
            return Ok(());
        }
        "solid" | "dashed" | "dotted" | "double" => {
            return Err(format!(
                "unsupported class `{class}`: Bevy's `Outline` has no style field, \
                 so every outline is solid"
            ));
        }
        "current" | "inherit" => {
            return Err(format!(
                "unsupported class `{class}`: Bevy has no `currentColor` or `inherit`; \
                 name a color explicitly"
            ));
        }
        _ => {}
    }

    if let Some(len) = outline_length(rest) {
        s.outline_width = Some(Value::Val(len));
        return Ok(());
    }
    if let Some(color) = parse_color(rest) {
        s.outline_color = Some(Value::Color(color));
        return Ok(());
    }
    Err(invalid_value(class, rest))
}

/// An outline width or offset: a literal pixel count or an arbitrary length.
fn outline_length(value: &str) -> Option<Length> {
    if let Some(pixels) = parse_number(value) {
        return Some(Length::Px(pixels));
    }
    arbitrary(value).and_then(parse_css_length)
}

fn z_value(s: &mut Styles, class: &str, value: &str, negative: bool) -> Result<(), String> {
    if value == "auto" {
        s.z_index = Some(Value::I32(0));
        return Ok(());
    }
    let digits = arbitrary(value).unwrap_or(value);
    match digits.parse::<i32>() {
        Ok(z) => {
            s.z_index = Some(Value::I32(if negative { -z } else { z }));
            Ok(())
        }
        Err(_) => Err(invalid_value(class, value)),
    }
}

fn aspect_value(s: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    // `--aspect-*` theme tokens shadow the built-in names and add new ones
    // (`--aspect-cinema: 21 / 9` enables `aspect-cinema`).
    if let Some(resolved) = crate::theme::token(&format!("aspect-{value}")) {
        let token = resolved?;
        return match ratio(&token) {
            Some(ratio) => {
                s.set(AspectRatio, aspect_ratio(ratio));
                Ok(())
            }
            None => Err(format!(
                "theme token `--aspect-{value}` has unsupported value `{token}`; \
                 expected a ratio like `21 / 9`"
            )),
        };
    }
    match value {
        "square" => {
            s.set(AspectRatio, aspect_ratio(1.0));
            return Ok(());
        }
        "video" => {
            s.set(AspectRatio, aspect_ratio(16.0 / 9.0));
            return Ok(());
        }
        "auto" => {
            s.set(AspectRatio, Value::AspectRatio(None));
            return Ok(());
        }
        _ => {}
    }
    match ratio(arbitrary(value).unwrap_or(value)) {
        Some(ratio) => {
            s.set(AspectRatio, aspect_ratio(ratio));
            Ok(())
        }
        None => Err(invalid_value(class, value)),
    }
}

/// `21/9` (spaces allowed, as theme tokens write them) or a plain number.
fn ratio(inner: &str) -> Option<f32> {
    match inner.split_once('/') {
        Some((w, h)) => {
            let w = parse_number(w.trim())?;
            let h = parse_number(h.trim()).filter(|&h| h != 0.0)?;
            Some(w / h)
        }
        None => parse_number(inner.trim()),
    }
}

fn font_value(s: &mut Styles, class: &str, value: &str) -> Result<(), String> {
    // `--font-weight-*` theme tokens shadow the named weights and add new
    // ones (`--font-weight-thick: 550` enables `font-thick`).
    if let Some(resolved) = crate::theme::token(&format!("font-weight-{value}")) {
        let token = resolved?;
        let weight = token
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|weight| (1..=1000).contains(weight));
        return match weight {
            Some(weight) => {
                s.font_weight = Some(FontWeight::Value(weight));
                Ok(())
            }
            None => Err(format!(
                "theme token `--font-weight-{value}` has unsupported value `{token}`; \
                 expected a whole number in 1..=1000"
            )),
        };
    }
    let named = match value {
        "thin" => "THIN",
        "extralight" => "EXTRA_LIGHT",
        "light" => "LIGHT",
        "normal" => "NORMAL",
        "medium" => "MEDIUM",
        "semibold" => "SEMIBOLD",
        "bold" => "BOLD",
        "extrabold" => "EXTRA_BOLD",
        "black" => "BLACK",
        _ => {
            return Err(format!(
                "unsupported class `{class}`: only font weights (`font-thin` through \
                 `font-black`, or a `--font-weight-*` theme token) are supported; font \
                 families require font assets"
            ));
        }
    };
    s.font_weight = Some(FontWeight::Named(named));
    Ok(())
}

fn grid_template(value: &str) -> Option<Value> {
    if value == "none" {
        return Some(Value::GridTracks(None));
    }
    let count: u16 = value.parse().ok()?;
    if count == 0 {
        return None;
    }
    Some(Value::GridTracks(Some(count)))
}

fn grid_placement_value(
    place: &mut crate::style::GridPlace,
    class: &str,
    value: &str,
) -> Result<(), String> {
    if let Some(v) = value.strip_prefix("span-") {
        if v == "full" {
            place.start = Some(1);
            place.end = Some(-1);
            place.span = None;
            return Ok(());
        }
        return match v.parse::<u16>() {
            Ok(n) if n > 0 => {
                place.span = Some(n);
                Ok(())
            }
            _ => Err(invalid_value(class, v)),
        };
    }
    if let Some(v) = value.strip_prefix("start-") {
        return match parse_grid_line(v) {
            Some(line) => {
                place.start = line;
                Ok(())
            }
            None => Err(invalid_value(class, v)),
        };
    }
    if let Some(v) = value.strip_prefix("end-") {
        return match parse_grid_line(v) {
            Some(line) => {
                place.end = line;
                Ok(())
            }
            None => Err(invalid_value(class, v)),
        };
    }
    Err(unknown_class(class))
}

/// Parses a 1-indexed grid line: a number, or `auto` for no placement.
#[allow(clippy::option_option)] // outer None = parse error, inner None = auto
fn parse_grid_line(value: &str) -> Option<Option<i16>> {
    if value == "auto" {
        return Some(None);
    }
    match value.parse::<i16>() {
        Ok(line) if line != 0 => Some(Some(line)),
        _ => None,
    }
}

fn apply_negative(s: &mut Styles, rest: &str, class: &str) -> Result<(), String> {
    const NEGATABLE: &[(&str, &[NodeProp])] = &[
        ("mx-", &[MarginLeft, MarginRight]),
        ("my-", &[MarginTop, MarginBottom]),
        ("mt-", &[MarginTop]),
        ("mr-", &[MarginRight]),
        ("mb-", &[MarginBottom]),
        ("ml-", &[MarginLeft]),
        ("m-", &[MarginLeft, MarginRight, MarginTop, MarginBottom]),
        ("inset-x-", &[Left, Right]),
        ("inset-y-", &[Top, Bottom]),
        ("inset-", &[Left, Right, Top, Bottom]),
        ("top-", &[Top]),
        ("right-", &[Right]),
        ("bottom-", &[Bottom]),
        ("left-", &[Left]),
    ];
    const NEGATIVE_OPTS: LengthOpts = LengthOpts {
        allow_auto: false,
        allow_full: true,
        allow_fraction: true,
        screen: None,
    };

    for (prefix, props) in NEGATABLE {
        if let Some(value) = rest.strip_prefix(prefix) {
            return match parse_length(value, NEGATIVE_OPTS) {
                Some(len) => {
                    s.set_all(props, Value::Val(len.negate()));
                    Ok(())
                }
                None => Err(invalid_value(class, value)),
            };
        }
    }
    if let Some(value) = rest.strip_prefix("z-") {
        return z_value(s, class, value, true);
    }
    // A negative offset tucks the outline inside the node's edge, which is
    // the usual way to draw an inset focus ring. Bevy clamps it at half the
    // node's shorter side.
    if let Some(value) = rest.strip_prefix("outline-offset-") {
        return match outline_length(value) {
            Some(len) => {
                s.outline_offset = Some(Value::Val(len.negate()));
                Ok(())
            }
            None => Err(invalid_value(class, value)),
        };
    }
    Err(unknown_class(class))
}

fn invalid_value(class: &str, value: &str) -> String {
    let mut message = format!("invalid value `{value}` in class `{class}`");
    // A calc() that failed to fold explains itself -- a bare "invalid value"
    // reads as "calc is unsupported", which is the opposite of the truth.
    if let Some(start) = value.find("calc(") {
        let end = value.rfind(')').map_or(value.len(), |i| i + 1);
        if let Err(why) = parse_calc(&value[start..end]) {
            message.push_str(&format!(": {why}"));
        }
    }
    // Same for a theme token whose declaration could not be resolved: the
    // class is spelled right, the CSS file is what needs the attention.
    let base = value.rsplit_once('/').map_or(value, |(base, _)| base);
    if let Some(why) = crate::theme::error_for(base) {
        message.push_str(&format!(": {why}"));
    }
    // A scale-shaped value that failed while `--spacing` is broken: the
    // token is the real culprit, not the class.
    if parse_number(value).is_some()
        && let Some(Err(why)) = crate::theme::spacing()
    {
        message.push_str(&format!(": {why}"));
    }
    // Likewise a named spacing step whose declaration is broken or not a
    // length.
    match crate::theme::token(&format!("spacing-{value}")) {
        Some(Err(why)) => message.push_str(&format!(": {why}")),
        Some(Ok(token)) if parse_css_length(&token).is_none() => message.push_str(&format!(
            ": theme token `--spacing-{value}` has unsupported value `{token}`"
        )),
        _ => {}
    }
    message
}

fn unknown_class(class: &str) -> String {
    let mut message = format!("unknown Tailwind class `{class}`");
    if let Some(suggestion) = suggest(class) {
        message.push_str(&format!("; did you mean `{suggestion}`?"));
    }
    message
}

fn suggest(class: &str) -> Option<&'static str> {
    KNOWN_EXACT
        .iter()
        .map(|candidate| (edit_distance(class, candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| *candidate)
}

/// Levenshtein distance, for "did you mean" suggestions. Shared with
/// [`crate::variant`], which suggests misspelled variant prefixes the same
/// way.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut previous_diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let value = (previous_diagonal + cost)
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            previous_diagonal = row[j + 1];
            row[j + 1] = value;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(classes: &str) -> String {
        let mut styles = Styles::default();
        for class in classes.split_whitespace() {
            apply_class(&mut styles, class).expect(classes);
        }
        crate::style::bundle_tokens(styles.into_components()).to_string()
    }

    fn error(class: &str) -> String {
        let mut styles = Styles::default();
        apply_class(&mut styles, class).unwrap_err()
    }

    #[test]
    fn every_known_exact_class_applies() {
        for class in KNOWN_EXACT {
            let mut styles = Styles::default();
            assert!(
                apply_class(&mut styles, class).is_ok(),
                "exact class `{class}` failed to apply"
            );
        }
    }

    #[test]
    fn unknown_class_suggests_a_fix() {
        let mut styles = Styles::default();
        let error = apply_class(&mut styles, "flex-box").unwrap_err();
        assert!(error.contains("did you mean"), "no suggestion in: {error}");
    }

    #[test]
    fn family_with_bad_value_reports_the_value() {
        let mut styles = Styles::default();
        let error = apply_class(&mut styles, "p-oops").unwrap_err();
        assert!(error.contains("`oops`"), "unexpected message: {error}");
    }

    /// Width, offset and color are three slots, so the classes that set them
    /// commute and any one of them alone still emits the component.
    #[test]
    fn outline_fields_are_independent_slots() {
        assert_eq!(
            expand("outline-2 outline-sky-500"),
            expand("outline-sky-500 outline-2")
        );
        assert_eq!(
            expand("outline-offset-2 outline-2"),
            expand("outline-2 outline-offset-2")
        );
        // A width alone, an offset alone and a color alone are all enough.
        for class in ["outline-2", "outline-offset-2", "outline-sky-500"] {
            assert!(
                expand(class).contains("Outline"),
                "`{class}` emitted nothing"
            );
        }
        // Bare `outline` is Tailwind's 1px width, which is also the width the
        // other two pad with -- so it is the same expansion as a lone offset
        // of zero.
        assert_eq!(expand("outline"), expand("outline-offset-0"));
    }

    /// `outline-2` is two pixels, not two spacing units: outline widths are
    /// literal pixel counts, exactly like `border-2`.
    #[test]
    fn outline_widths_are_literal_pixels() {
        assert!(expand("outline-2").contains("Px (2f32)"));
        assert_eq!(expand("outline-4"), expand("outline-[4px]"));
        assert_ne!(expand("outline-2"), expand("outline-offset-2"));
    }

    /// Both hiding utilities keep the component: Bevy's own `Outline` docs
    /// ask callers to hide an outline by color rather than by removing it,
    /// since that would move the entity between archetype tables.
    #[test]
    fn outline_none_and_hidden_stay_components() {
        let none = expand("outline-none");
        assert!(none.contains("Outline"), "outline-none emitted nothing");
        assert!(none.contains("Srgba :: NONE"), "not transparent: {none}");
        assert!(none.contains("Px (0f32)"), "not zero-width: {none}");

        let hidden = expand("outline-hidden");
        assert!(
            hidden.contains("Srgba :: NONE"),
            "not transparent: {hidden}"
        );
        assert!(hidden.contains("Px (2f32)"), "not 2px/2px: {hidden}");
    }

    #[test]
    fn outline_rejections_name_the_bevy_limitation() {
        for (class, needle) in [
            ("outline-solid", "no style field"),
            ("outline-dashed", "no style field"),
            ("outline-dotted", "no style field"),
            ("outline-double", "no style field"),
            ("outline-current", "currentColor"),
            ("outline-inherit", "currentColor"),
        ] {
            let message = error(class);
            assert!(
                message.contains(needle),
                "`{class}` should mention `{needle}`: {message}"
            );
            assert!(
                !message.contains("invalid value"),
                "`{class}` fell through to a generic error: {message}"
            );
        }
        // `ring-*` now has somewhere to point.
        assert!(error("ring-2").contains("use `outline-*`"));
    }

    #[test]
    fn a_bad_outline_value_reports_it() {
        assert!(error("outline-nope").contains("`nope`"));
        assert!(error("outline-offset-nope").contains("`nope`"));
        assert!(error("-outline-offset-nope").contains("`nope`"));
    }
}
