//! Accumulation of parsed utility classes and code generation of the final
//! bundle expression.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::animate::Animation;
use crate::color::{ColorKind, ColorValue};
use crate::shadow::{BoxShadowScale, TextShadowScale, box_shadow_tokens, text_shadow_tokens};
use crate::transition::{Easing, TransitionProps};
use crate::value::Value;
use crate::values::Length;

/// One independently overridable slot of [`bevy::ui::Node`].
///
/// `UiRect`-valued fields (margin/padding/border), `BorderRadius`, and
/// `Overflow` are split into per-side slots so that e.g. `p-4 pl-2` merges
/// per side with a last-one-wins rule, like Tailwind.
///
/// Variants are ordered to match `Node`'s field order, which keeps the
/// generated struct literal readable under `cargo expand`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NodeProp {
    Display,
    BoxSizing,
    PositionType,
    OverflowX,
    OverflowY,
    Left,
    Right,
    Top,
    Bottom,
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    AspectRatio,
    AlignItems,
    JustifyItems,
    AlignSelf,
    JustifySelf,
    AlignContent,
    JustifyContent,
    MarginLeft,
    MarginRight,
    MarginTop,
    MarginBottom,
    PaddingLeft,
    PaddingRight,
    PaddingTop,
    PaddingBottom,
    BorderLeft,
    BorderRight,
    BorderTop,
    BorderBottom,
    RadiusTopLeft,
    RadiusTopRight,
    RadiusBottomRight,
    RadiusBottomLeft,
    FlexDirection,
    FlexWrap,
    FlexGrow,
    FlexShrink,
    FlexBasis,
    RowGap,
    ColumnGap,
    GridAutoFlow,
    GridTemplateRows,
    GridTemplateColumns,
}

/// Accumulated `grid-row` / `grid-column` placement.
#[derive(Default)]
pub struct GridPlace {
    pub start: Option<i16>,
    pub span: Option<u16>,
    pub end: Option<i16>,
}

impl GridPlace {
    pub fn is_set(&self) -> bool {
        self.start.is_some() || self.span.is_some() || self.end.is_some()
    }

    fn to_tokens(&self) -> TokenStream {
        match (self.start, self.span, self.end) {
            // `start`/`end` pin both lines, making an explicit span redundant.
            (Some(s), _, Some(e)) => quote!(::bevy::ui::GridPlacement::start_end(#s, #e)),
            (Some(s), Some(n), None) => quote!(::bevy::ui::GridPlacement::start_span(#s, #n)),
            (None, Some(n), Some(e)) => quote!(::bevy::ui::GridPlacement::end_span(#e, #n)),
            (Some(s), None, None) => quote!(::bevy::ui::GridPlacement::start(#s)),
            (None, None, Some(e)) => quote!(::bevy::ui::GridPlacement::end(#e)),
            (None, Some(n), None) => quote!(::bevy::ui::GridPlacement::span(#n)),
            (None, None, None) => quote!(::bevy::ui::GridPlacement::auto()),
        }
    }
}

/// Everything a class list can set, in resolved (last-one-wins) form.
///
/// Slots hold typed [`Value`]s rather than tokens, so merging and comparison
/// are structural; see [`crate::value`].
#[derive(Default)]
pub struct Styles {
    node: BTreeMap<NodeProp, Value>,
    pub grid_row: GridPlace,
    pub grid_column: GridPlace,
    pub background: Option<Value>,
    /// Border side colors in `top, right, bottom, left` order.
    pub border_color: [Option<Value>; 4],
    pub z_index: Option<Value>,
    pub font_size: Option<Value>,
    /// A `FontWeight` associated-constant name, e.g. `BOLD`.
    pub font_weight: Option<&'static str>,
    /// A `FontStyle` variant name: `Italic` or `Normal`.
    pub font_style: Option<&'static str>,
    pub text_color: Option<Value>,
    /// A `Justify` variant name, e.g. `Center`.
    pub text_justify: Option<&'static str>,
    /// A `Visibility` variant name: `Visible`, `Hidden`, or `Inherited`.
    pub visibility: Option<&'static str>,
    /// The `shadow-{size}` geometry. Size, color and the size's own alpha
    /// modifier are three independent slots, which is what makes
    /// `shadow-lg shadow-red-500` and `shadow-red-500 shadow-lg` agree —
    /// upstream Tailwind splits them the same way, into `--tw-shadow` and
    /// `--tw-shadow-color`.
    pub box_shadow: Option<&'static BoxShadowScale>,
    pub box_shadow_color: Option<ColorValue>,
    /// The alpha modifier on the size class: the `25` of `shadow-lg/25`.
    pub box_shadow_alpha: Option<f32>,
    pub text_shadow: Option<&'static TextShadowScale>,
    pub text_shadow_color: Option<ColorValue>,
    pub text_shadow_alpha: Option<f32>,
    /// `bevy::ui::Outline`'s three fields, one slot each — Tailwind sets them
    /// with three separate declarations too, so `outline-2 outline-red-500`
    /// names two of them and leaves the third alone.
    pub outline_width: Option<Value>,
    pub outline_offset: Option<Value>,
    pub outline_color: Option<Value>,
    /// Which property groups `transition-*` puts in motion. `None` means no
    /// `transition-*` class was named at all, which is not the same as
    /// [`TransitionProps::None`] — see [`crate::transition::check`].
    pub transition: Option<TransitionProps>,
    /// `duration-*`, in seconds.
    pub duration: Option<f32>,
    /// `delay-*`, in seconds.
    pub delay: Option<f32>,
    /// `ease-*`.
    pub easing: Option<Easing>,
    /// Which keyframe loop `animate-*` runs. `None` means no `animate-*` class
    /// was named at all, which is not the same as [`Animation::None`] — the
    /// latter overrides an earlier `animate-spin`.
    pub animate: Option<Animation>,
}

impl Styles {
    pub fn set(&mut self, prop: NodeProp, value: Value) {
        self.node.insert(prop, value);
    }

    pub fn set_all(&mut self, props: &[NodeProp], value: Value) {
        for &prop in props {
            self.node.insert(prop, value.clone());
        }
    }

    /// The value a `Node` property accumulated, if any class set it.
    pub fn node_value(&self, prop: NodeProp) -> Option<&Value> {
        self.node.get(&prop)
    }

    /// Every `Node` property some class set, in [`NodeProp`] order.
    pub fn node_entries(&self) -> impl Iterator<Item = (NodeProp, &Value)> {
        self.node.iter().map(|(prop, value)| (*prop, value))
    }

    /// The components this style implies, in emission order.
    ///
    /// # Component order is a public contract
    ///
    /// Callers destructure the result by position and type
    /// (`let (node, background): (Node, BackgroundColor) = tailwind!(..)`),
    /// so the order below is frozen and pinned by
    /// `components_come_out_in_a_fixed_order` in the `bevy_tailwind` crate's
    /// `tests/tailwind.rs`. New components may only ever be **appended** —
    /// never inserted, never reordered, never removed. `TwStyle`, which is
    /// appended by [`crate::patch`] after this returns, is position 12.
    pub fn into_components(self) -> Vec<TokenStream> {
        let mut components = Vec::new();

        if let Some(node) = self.node_tokens() {
            components.push(node);
        }
        if let Some(color) = self.background.as_ref().map(Value::to_tokens) {
            components.push(quote!(::bevy::ui::BackgroundColor(#color)));
        }
        if let Some(border_color) = self.border_color_tokens() {
            components.push(border_color);
        }
        if let Some(z) = self.z_index.as_ref().map(Value::to_tokens) {
            components.push(quote!(::bevy::ui::ZIndex(#z)));
        }
        if let Some(font) = self.text_font_tokens() {
            components.push(font);
        }
        if let Some(justify) = self.text_justify {
            let justify = format_ident!("{justify}");
            components.push(quote!(::bevy::text::TextLayout {
                justify: ::bevy::text::Justify::#justify,
                ..::core::default::Default::default()
            }));
        }
        if let Some(color) = self.text_color.as_ref().map(Value::to_tokens) {
            components.push(quote!(::bevy::text::TextColor(#color)));
        }
        if let Some(visibility) = self.visibility {
            let visibility = format_ident!("{visibility}");
            components.push(quote!(::bevy::camera::visibility::Visibility::#visibility));
        }
        // Positions 9 through 11. Appended after `Visibility`, never grouped
        // with their kin further up — see the contract above.
        if let Some(box_shadow) = box_shadow_tokens(&self) {
            components.push(box_shadow);
        }
        if let Some(text_shadow) = text_shadow_tokens(&self) {
            components.push(text_shadow);
        }
        if let Some(outline) = self.outline_tokens() {
            components.push(outline);
        }

        components
    }

    fn node_tokens(&self) -> Option<TokenStream> {
        use NodeProp::*;

        if self.node.is_empty() && !self.grid_row.is_set() && !self.grid_column.is_set() {
            return None;
        }

        let mut fields = Vec::new();

        self.push_scalar(&mut fields, Display, "display");
        self.push_scalar(&mut fields, BoxSizing, "box_sizing");
        self.push_scalar(&mut fields, PositionType, "position_type");

        if let Some(overflow) = self.overflow_tokens() {
            fields.push(overflow);
        }

        self.push_scalar(&mut fields, Left, "left");
        self.push_scalar(&mut fields, Right, "right");
        self.push_scalar(&mut fields, Top, "top");
        self.push_scalar(&mut fields, Bottom, "bottom");
        self.push_scalar(&mut fields, Width, "width");
        self.push_scalar(&mut fields, Height, "height");
        self.push_scalar(&mut fields, MinWidth, "min_width");
        self.push_scalar(&mut fields, MinHeight, "min_height");
        self.push_scalar(&mut fields, MaxWidth, "max_width");
        self.push_scalar(&mut fields, MaxHeight, "max_height");
        self.push_scalar(&mut fields, AspectRatio, "aspect_ratio");
        self.push_scalar(&mut fields, AlignItems, "align_items");
        self.push_scalar(&mut fields, JustifyItems, "justify_items");
        self.push_scalar(&mut fields, AlignSelf, "align_self");
        self.push_scalar(&mut fields, JustifySelf, "justify_self");
        self.push_scalar(&mut fields, AlignContent, "align_content");
        self.push_scalar(&mut fields, JustifyContent, "justify_content");

        self.push_rect(
            &mut fields,
            "margin",
            [MarginLeft, MarginRight, MarginTop, MarginBottom],
        );
        self.push_rect(
            &mut fields,
            "padding",
            [PaddingLeft, PaddingRight, PaddingTop, PaddingBottom],
        );
        self.push_rect(
            &mut fields,
            "border",
            [BorderLeft, BorderRight, BorderTop, BorderBottom],
        );

        if let Some(radius) = self.radius_tokens() {
            fields.push(radius);
        }

        self.push_scalar(&mut fields, FlexDirection, "flex_direction");
        self.push_scalar(&mut fields, FlexWrap, "flex_wrap");
        self.push_scalar(&mut fields, FlexGrow, "flex_grow");
        self.push_scalar(&mut fields, FlexShrink, "flex_shrink");
        self.push_scalar(&mut fields, FlexBasis, "flex_basis");
        self.push_scalar(&mut fields, RowGap, "row_gap");
        self.push_scalar(&mut fields, ColumnGap, "column_gap");
        self.push_scalar(&mut fields, GridAutoFlow, "grid_auto_flow");
        self.push_scalar(&mut fields, GridTemplateRows, "grid_template_rows");
        self.push_scalar(&mut fields, GridTemplateColumns, "grid_template_columns");

        if self.grid_row.is_set() {
            let placement = self.grid_row.to_tokens();
            fields.push(quote!(grid_row: #placement));
        }
        if self.grid_column.is_set() {
            let placement = self.grid_column.to_tokens();
            fields.push(quote!(grid_column: #placement));
        }

        Some(quote!(::bevy::ui::Node {
            #(#fields,)*
            ..::bevy::ui::Node::DEFAULT
        }))
    }

    fn push_scalar(&self, fields: &mut Vec<TokenStream>, prop: NodeProp, name: &str) {
        if let Some(value) = self.node.get(&prop).map(Value::to_tokens) {
            let name = format_ident!("{name}");
            fields.push(quote!(#name: #value));
        }
    }

    fn push_rect(&self, fields: &mut Vec<TokenStream>, name: &str, sides: [NodeProp; 4]) {
        if let Some(rect) = self.rect_tokens(name, sides) {
            fields.push(rect);
        }
    }

    fn overflow_tokens(&self) -> Option<TokenStream> {
        let x = self.node.get(&NodeProp::OverflowX);
        let y = self.node.get(&NodeProp::OverflowY);
        if x.is_none() && y.is_none() {
            return None;
        }
        let x = x
            .map(Value::to_tokens)
            .unwrap_or_else(|| quote!(::bevy::ui::OverflowAxis::DEFAULT));
        let y = y
            .map(Value::to_tokens)
            .unwrap_or_else(|| quote!(::bevy::ui::OverflowAxis::DEFAULT));
        Some(quote!(overflow: ::bevy::ui::Overflow { x: #x, y: #y }))
    }

    fn rect_tokens(&self, name: &str, sides: [NodeProp; 4]) -> Option<TokenStream> {
        let values: Vec<_> = sides.iter().map(|side| self.node.get(side)).collect();
        if values.iter().all(|v| v.is_none()) {
            return None;
        }
        let name = format_ident!("{name}");
        let spread = spread_unless_complete(
            values.iter().all(|v| v.is_some()),
            quote!(::bevy::ui::UiRect::DEFAULT),
        );
        let side_fields = ["left", "right", "top", "bottom"]
            .iter()
            .zip(&values)
            .filter_map(|(side, value)| {
                value.map(Value::to_tokens).map(|value| {
                    let side = format_ident!("{side}");
                    quote!(#side: #value)
                })
            });
        Some(quote!(#name: ::bevy::ui::UiRect {
            #(#side_fields,)*
            #spread
        }))
    }

    fn radius_tokens(&self) -> Option<TokenStream> {
        use NodeProp::*;
        let corners = [
            ("top_left", RadiusTopLeft),
            ("top_right", RadiusTopRight),
            ("bottom_right", RadiusBottomRight),
            ("bottom_left", RadiusBottomLeft),
        ];
        if corners
            .iter()
            .all(|(_, prop)| !self.node.contains_key(prop))
        {
            return None;
        }
        let spread = spread_unless_complete(
            corners.iter().all(|(_, prop)| self.node.contains_key(prop)),
            quote!(::bevy::ui::BorderRadius::DEFAULT),
        );
        let corner_fields = corners.iter().filter_map(|(corner, prop)| {
            self.node.get(prop).map(Value::to_tokens).map(|value| {
                let corner = format_ident!("{corner}");
                quote!(#corner: #value)
            })
        });
        Some(quote!(border_radius: ::bevy::ui::BorderRadius {
            #(#corner_fields,)*
            #spread
        }))
    }

    fn border_color_tokens(&self) -> Option<TokenStream> {
        if self.border_color.iter().all(|side| side.is_none()) {
            return None;
        }
        let [top, right, bottom, left] = &self.border_color;
        // All four sides agreeing collapses to the `all` constructor. The
        // comparison is on parsed values, so it does not care how each side
        // was spelled.
        if let [Some(top), Some(right), Some(bottom), Some(left)] = &self.border_color
            && [right, bottom, left].iter().all(|&side| side == top)
        {
            let top = top.to_tokens();
            return Some(quote!(::bevy::ui::BorderColor::all(#top)));
        }
        let spread = spread_unless_complete(
            self.border_color.iter().all(|side| side.is_some()),
            quote!(::bevy::ui::BorderColor::DEFAULT),
        );
        let side_fields = [
            ("top", top),
            ("right", right),
            ("bottom", bottom),
            ("left", left),
        ]
        .into_iter()
        .filter_map(|(side, value)| {
            value.as_ref().map(Value::to_tokens).map(|value| {
                let side = format_ident!("{side}");
                quote!(#side: #value)
            })
        });
        Some(quote!(::bevy::ui::BorderColor {
            #(#side_fields,)*
            #spread
        }))
    }

    fn text_font_tokens(&self) -> Option<TokenStream> {
        if self.font_size.is_none() && self.font_weight.is_none() && self.font_style.is_none() {
            return None;
        }
        let mut fields = Vec::new();
        if let Some(size) = self.font_size.as_ref().map(Value::to_tokens) {
            fields.push(quote!(font_size: #size));
        }
        if let Some(weight) = self.font_weight {
            let weight = format_ident!("{weight}");
            fields.push(quote!(weight: ::bevy::text::FontWeight::#weight));
        }
        if let Some(style) = self.font_style {
            let style = format_ident!("{style}");
            fields.push(quote!(style: ::bevy::text::FontStyle::#style));
        }
        Some(quote!(::bevy::text::TextFont {
            #(#fields,)*
            ..::core::default::Default::default()
        }))
    }

    /// Emits `bevy::ui::Outline`, or `None` when no `outline-*` class named
    /// any of its three fields.
    ///
    /// Fields nobody named are written out rather than spread over, for two
    /// reasons. `Outline` has no `DEFAULT` associated constant and its
    /// `Default` impl is not `const`, so `..Default::default()` would make
    /// the whole expression non-const — and its default color is
    /// `Color::WHITE`, a `LinearRgba` constant, where this crate emits sRGB
    /// everywhere. The values below are `Outline::default()`'s, respelled:
    /// one pixel wide, flush against the node, white.
    fn outline_tokens(&self) -> Option<TokenStream> {
        if self.outline_width.is_none()
            && self.outline_offset.is_none()
            && self.outline_color.is_none()
        {
            return None;
        }
        let field =
            |slot: &Option<Value>, default: Value| slot.as_ref().unwrap_or(&default).to_tokens();
        let width = field(&self.outline_width, Value::Val(Length::Px(1.0)));
        let offset = field(&self.outline_offset, Value::Val(Length::Px(0.0)));
        let color = field(
            &self.outline_color,
            Value::Color(ColorValue {
                kind: ColorKind::White,
                alpha: None,
            }),
        );
        Some(quote!(::bevy::ui::Outline {
            width: #width,
            offset: #offset,
            color: #color,
        }))
    }
}

/// Wraps the emitted components into one expression.
///
/// A lone component is emitted bare rather than as a one-tuple, which is what
/// makes `let node: Node = tailwind!("flex")` compile.
pub fn bundle_tokens(mut components: Vec<TokenStream>) -> TokenStream {
    match components.len() {
        0 => quote!(()),
        1 => components.pop().unwrap(),
        _ => quote!((#(#components),*)),
    }
}

/// A `..DEFAULT` struct-update spread, or nothing when every field is
/// already listed (a spread would be dead code and trip lints).
fn spread_unless_complete(complete: bool, default: TokenStream) -> TokenStream {
    if complete {
        TokenStream::new()
    } else {
        quote!(..#default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::apply_class;

    fn expand(classes: &str) -> String {
        let mut styles = Styles::default();
        for class in classes.split_whitespace() {
            apply_class(&mut styles, class).expect(classes);
        }
        bundle_tokens(styles.into_components()).to_string()
    }

    /// The exact expansion of a representative class per
    /// [`Value`](crate::value::Value) variant and per emission path.
    ///
    /// This is a behavioral pin, not a style guide: the generated code is
    /// what users compile, so a change here is a change to every downstream
    /// build. Update an entry only when the new expansion is a deliberate,
    /// documented decision.
    const GOLDEN: &[(&str, &str)] = &[
        ("", "()"),
        (
            "flex",
            ":: bevy :: ui :: Node { display : :: bevy :: ui :: Display :: Flex , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "flex flex-col justify-center items-center gap-x-3",
            ":: bevy :: ui :: Node { display : :: bevy :: ui :: Display :: Flex , align_items : :: bevy :: ui :: AlignItems :: Center , justify_content : :: bevy :: ui :: JustifyContent :: Center , flex_direction : :: bevy :: ui :: FlexDirection :: Column , column_gap : :: bevy :: ui :: Val :: Px (12f32) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "p-4 px-2 pt-1",
            ":: bevy :: ui :: Node { padding : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Px (8f32) , right : :: bevy :: ui :: Val :: Px (8f32) , top : :: bevy :: ui :: Val :: Px (4f32) , bottom : :: bevy :: ui :: Val :: Px (16f32) , } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "mx-auto -mt-2",
            ":: bevy :: ui :: Node { margin : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Auto , right : :: bevy :: ui :: Val :: Auto , top : :: bevy :: ui :: Val :: Px (- 8f32) , .. :: bevy :: ui :: UiRect :: DEFAULT } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "w-1/2 h-screen min-h-4 max-w-[200px] basis-full",
            ":: bevy :: ui :: Node { width : :: bevy :: ui :: Val :: Percent (50f32) , height : :: bevy :: ui :: Val :: Vh (100f32) , min_height : :: bevy :: ui :: Val :: Px (16f32) , max_width : :: bevy :: ui :: Val :: Px (200f32) , flex_basis : :: bevy :: ui :: Val :: Percent (100f32) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "flex-1",
            ":: bevy :: ui :: Node { flex_grow : 1f32 , flex_shrink : 1f32 , flex_basis : :: bevy :: ui :: Val :: Percent (0f32) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "flex-none grow-[2.5]",
            ":: bevy :: ui :: Node { flex_grow : 2.5f32 , flex_shrink : 0f32 , flex_basis : :: bevy :: ui :: Val :: Auto , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        ("z-10", ":: bevy :: ui :: ZIndex (10i32)"),
        ("-z-[5]", ":: bevy :: ui :: ZIndex (- 5i32)"),
        ("z-auto", ":: bevy :: ui :: ZIndex (0i32)"),
        (
            "aspect-video",
            ":: bevy :: ui :: Node { aspect_ratio : :: core :: option :: Option :: Some (1.7777778f32) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "aspect-square aspect-auto",
            ":: bevy :: ui :: Node { aspect_ratio : :: core :: option :: Option :: None , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "grid grid-cols-3 grid-rows-2 grid-flow-col",
            ":: bevy :: ui :: Node { display : :: bevy :: ui :: Display :: Grid , grid_auto_flow : :: bevy :: ui :: GridAutoFlow :: Column , grid_template_rows : :: bevy :: ui :: RepeatedGridTrack :: flex (2u16 , 1.0) , grid_template_columns : :: bevy :: ui :: RepeatedGridTrack :: flex (3u16 , 1.0) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "grid-cols-none",
            ":: bevy :: ui :: Node { grid_template_columns : :: std :: vec :: Vec :: new () , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "col-span-2 row-start-1 row-end-3",
            ":: bevy :: ui :: Node { grid_row : :: bevy :: ui :: GridPlacement :: start_end (1i16 , 3i16) , grid_column : :: bevy :: ui :: GridPlacement :: span (2u16) , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "overflow-hidden overflow-x-scroll",
            ":: bevy :: ui :: Node { overflow : :: bevy :: ui :: Overflow { x : :: bevy :: ui :: OverflowAxis :: Scroll , y : :: bevy :: ui :: OverflowAxis :: Hidden } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "overflow-y-clip",
            ":: bevy :: ui :: Node { overflow : :: bevy :: ui :: Overflow { x : :: bevy :: ui :: OverflowAxis :: DEFAULT , y : :: bevy :: ui :: OverflowAxis :: Clip } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "rounded-lg rounded-tl-none",
            ":: bevy :: ui :: Node { border_radius : :: bevy :: ui :: BorderRadius { top_left : :: bevy :: ui :: Val :: Px (0f32) , top_right : :: bevy :: ui :: Val :: Px (8f32) , bottom_right : :: bevy :: ui :: Val :: Px (8f32) , bottom_left : :: bevy :: ui :: Val :: Px (8f32) , } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "rounded-full",
            ":: bevy :: ui :: Node { border_radius : :: bevy :: ui :: BorderRadius { top_left : :: bevy :: ui :: Val :: Px (9999f32) , top_right : :: bevy :: ui :: Val :: Px (9999f32) , bottom_right : :: bevy :: ui :: Val :: Px (9999f32) , bottom_left : :: bevy :: ui :: Val :: Px (9999f32) , } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "border-2 border-t-4 border-red-500",
            "(:: bevy :: ui :: Node { border : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Px (2f32) , right : :: bevy :: ui :: Val :: Px (2f32) , top : :: bevy :: ui :: Val :: Px (4f32) , bottom : :: bevy :: ui :: Val :: Px (2f32) , } , .. :: bevy :: ui :: Node :: DEFAULT } , :: bevy :: ui :: BorderColor :: all (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: RED_500)))",
        ),
        (
            "border-t-red-500 border-b-blue-500",
            ":: bevy :: ui :: BorderColor { top : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: RED_500) , bottom : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: BLUE_500) , .. :: bevy :: ui :: BorderColor :: DEFAULT }",
        ),
        (
            "border border-[3px]",
            ":: bevy :: ui :: Node { border : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Px (3f32) , right : :: bevy :: ui :: Val :: Px (3f32) , top : :: bevy :: ui :: Val :: Px (3f32) , bottom : :: bevy :: ui :: Val :: Px (3f32) , } , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "bg-red-500",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: RED_500))",
        ),
        (
            "bg-sky-300/25",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba { alpha : 0.25f32 , .. :: bevy :: color :: palettes :: tailwind :: SKY_300 }))",
        ),
        (
            "bg-white",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE))",
        ),
        (
            "bg-white/50",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba (1.0 , 1.0 , 1.0 , 0.5f32))",
        ),
        (
            "bg-black",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: BLACK))",
        ),
        (
            "bg-black/50",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.5f32))",
        ),
        (
            "bg-transparent",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE))",
        ),
        (
            "bg-transparent/50",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE))",
        ),
        (
            "bg-[#22ccff]",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba_u8 (34u8 , 204u8 , 255u8 , 255u8))",
        ),
        (
            "bg-[#22ccff]/50",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba (0.13333334f32 , 0.8f32 , 1f32 , 0.5f32))",
        ),
        (
            "bg-[#22ccff80]",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba_u8 (34u8 , 204u8 , 255u8 , 128u8))",
        ),
        (
            "bg-[#2cf]",
            ":: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: srgba_u8 (34u8 , 204u8 , 255u8 , 255u8))",
        ),
        (
            "text-2xl font-bold italic text-center text-white",
            "(:: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: Px (24f32) , weight : :: bevy :: text :: FontWeight :: BOLD , style : :: bevy :: text :: FontStyle :: Italic , .. :: core :: default :: Default :: default () } , :: bevy :: text :: TextLayout { justify : :: bevy :: text :: Justify :: Center , .. :: core :: default :: Default :: default () } , :: bevy :: text :: TextColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE)))",
        ),
        (
            "text-[1.5rem]",
            ":: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: Rem (1.5f32) , .. :: core :: default :: Default :: default () }",
        ),
        (
            "text-[4vw] text-[18px]",
            ":: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: Px (18f32) , .. :: core :: default :: Default :: default () }",
        ),
        (
            "text-[3vh]",
            ":: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: Vh (3f32) , .. :: core :: default :: Default :: default () }",
        ),
        (
            "text-[2vmin] text-[2vmax]",
            ":: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: VMax (2f32) , .. :: core :: default :: Default :: default () }",
        ),
        (
            "text-amber-300/80",
            ":: bevy :: text :: TextColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba { alpha : 0.8f32 , .. :: bevy :: color :: palettes :: tailwind :: AMBER_300 }))",
        ),
        (
            "visible",
            ":: bevy :: camera :: visibility :: Visibility :: Visible",
        ),
        (
            "invisible",
            ":: bevy :: camera :: visibility :: Visibility :: Hidden",
        ),
        (
            "box-border relative absolute block hidden",
            ":: bevy :: ui :: Node { display : :: bevy :: ui :: Display :: None , box_sizing : :: bevy :: ui :: BoxSizing :: BorderBox , position_type : :: bevy :: ui :: PositionType :: Absolute , .. :: bevy :: ui :: Node :: DEFAULT }",
        ),
        (
            "shadow-2xs",
            ":: bevy :: ui :: BoxShadow (:: std :: vec ! [:: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.05f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (1f32) , spread_radius : :: bevy :: ui :: Val :: Px (0f32) , blur_radius : :: bevy :: ui :: Val :: Px (0f32) , }])",
        ),
        (
            "shadow-sm",
            ":: bevy :: ui :: BoxShadow (:: std :: vec ! [:: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.1f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (1f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 2f32) , blur_radius : :: bevy :: ui :: Val :: Px (1f32) , } , :: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.1f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (1f32) , spread_radius : :: bevy :: ui :: Val :: Px (0f32) , blur_radius : :: bevy :: ui :: Val :: Px (1.5f32) , }])",
        ),
        (
            "shadow-2xl",
            ":: bevy :: ui :: BoxShadow (:: std :: vec ! [:: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.25f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (25f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 24f32) , blur_radius : :: bevy :: ui :: Val :: Px (25f32) , }])",
        ),
        (
            "shadow-none",
            ":: bevy :: ui :: BoxShadow (:: std :: vec :: Vec :: new ())",
        ),
        (
            "shadow-xl shadow-indigo-500/30",
            ":: bevy :: ui :: BoxShadow (:: std :: vec ! [:: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba { alpha : 0.3f32 , .. :: bevy :: color :: palettes :: tailwind :: INDIGO_500 }) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (8f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 12f32) , blur_radius : :: bevy :: ui :: Val :: Px (5f32) , } , :: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba { alpha : 0.3f32 , .. :: bevy :: color :: palettes :: tailwind :: INDIGO_500 }) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (20f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 10f32) , blur_radius : :: bevy :: ui :: Val :: Px (12.5f32) , }])",
        ),
        (
            "shadow-lg/25",
            ":: bevy :: ui :: BoxShadow (:: std :: vec ! [:: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.25f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (4f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 8f32) , blur_radius : :: bevy :: ui :: Val :: Px (3f32) , } , :: bevy :: ui :: ShadowStyle { color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.25f32) , x_offset : :: bevy :: ui :: Val :: Px (0f32) , y_offset : :: bevy :: ui :: Val :: Px (10f32) , spread_radius : :: bevy :: ui :: Val :: Px (- 6f32) , blur_radius : :: bevy :: ui :: Val :: Px (7.5f32) , }])",
        ),
        (
            "text-shadow-2xs",
            ":: bevy :: ui :: widget :: TextShadow { offset : :: bevy :: math :: Vec2 :: new (0f32 , 1f32) , color : :: bevy :: color :: Color :: srgba (0.0 , 0.0 , 0.0 , 0.15f32) , }",
        ),
        (
            "text-shadow-md text-shadow-white",
            ":: bevy :: ui :: widget :: TextShadow { offset : :: bevy :: math :: Vec2 :: new (0f32 , 2f32) , color : :: bevy :: color :: Color :: srgba (1.0 , 1.0 , 1.0 , 0.271f32) , }",
        ),
        (
            "outline",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (1f32) , offset : :: bevy :: ui :: Val :: Px (0f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE) , }",
        ),
        (
            "outline-[3px]",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (3f32) , offset : :: bevy :: ui :: Val :: Px (0f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE) , }",
        ),
        (
            "outline-sky-500",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (1f32) , offset : :: bevy :: ui :: Val :: Px (0f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SKY_500) , }",
        ),
        (
            "outline-2 outline-offset-2 outline-sky-500/50",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (2f32) , offset : :: bevy :: ui :: Val :: Px (2f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba { alpha : 0.5f32 , .. :: bevy :: color :: palettes :: tailwind :: SKY_500 }) , }",
        ),
        (
            "-outline-offset-2",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (1f32) , offset : :: bevy :: ui :: Val :: Px (- 2f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE) , }",
        ),
        (
            "outline-none",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (0f32) , offset : :: bevy :: ui :: Val :: Px (0f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE) , }",
        ),
        (
            "outline-hidden",
            ":: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (2f32) , offset : :: bevy :: ui :: Val :: Px (2f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE) , }",
        ),
        (
            "flex p-2 bg-slate-900 border border-slate-600 z-50 text-xl text-center text-white visible",
            "(:: bevy :: ui :: Node { display : :: bevy :: ui :: Display :: Flex , padding : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Px (8f32) , right : :: bevy :: ui :: Val :: Px (8f32) , top : :: bevy :: ui :: Val :: Px (8f32) , bottom : :: bevy :: ui :: Val :: Px (8f32) , } , border : :: bevy :: ui :: UiRect { left : :: bevy :: ui :: Val :: Px (1f32) , right : :: bevy :: ui :: Val :: Px (1f32) , top : :: bevy :: ui :: Val :: Px (1f32) , bottom : :: bevy :: ui :: Val :: Px (1f32) , } , .. :: bevy :: ui :: Node :: DEFAULT } , :: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_900)) , :: bevy :: ui :: BorderColor :: all (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_600)) , :: bevy :: ui :: ZIndex (50i32) , :: bevy :: text :: TextFont { font_size : :: bevy :: text :: FontSize :: Px (20f32) , .. :: core :: default :: Default :: default () } , :: bevy :: text :: TextLayout { justify : :: bevy :: text :: Justify :: Center , .. :: core :: default :: Default :: default () } , :: bevy :: text :: TextColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: WHITE)) , :: bevy :: camera :: visibility :: Visibility :: Visible)",
        ),
    ];

    #[test]
    fn expansions_are_pinned() {
        for (classes, expected) in GOLDEN {
            assert_eq!(
                &expand(classes),
                expected,
                "expansion changed for `{classes}`"
            );
        }
    }

    #[test]
    fn a_single_component_is_emitted_bare_not_as_a_one_tuple() {
        assert!(!expand("flex").starts_with('('));
        assert!(expand("flex bg-red-500").starts_with('('));
    }

    #[test]
    fn identical_border_colors_collapse_however_they_are_spelled() {
        // The old accumulator compared rendered token strings to decide
        // this; the typed values make it structural.
        assert!(expand("border-x-red-500 border-y-red-500").contains("BorderColor :: all"));
        assert!(!expand("border-x-red-500 border-y-blue-500").contains("BorderColor :: all"));
    }

    #[test]
    fn later_classes_win_per_slot() {
        assert_eq!(expand("p-4 p-8"), expand("p-8"));
        assert_eq!(expand("bg-red-500 bg-blue-500"), expand("bg-blue-500"));
    }
}
