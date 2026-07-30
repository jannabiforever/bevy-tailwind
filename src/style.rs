//! Accumulation of parsed utility classes and code generation of the final
//! bundle expression.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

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
    fn is_set(&self) -> bool {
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
#[derive(Default)]
pub struct Styles {
    node: BTreeMap<NodeProp, TokenStream>,
    pub grid_row: GridPlace,
    pub grid_column: GridPlace,
    pub background: Option<TokenStream>,
    /// Border side colors in `top, right, bottom, left` order.
    pub border_color: [Option<TokenStream>; 4],
    pub z_index: Option<TokenStream>,
    pub font_size: Option<TokenStream>,
    /// A `FontWeight` associated-constant name, e.g. `BOLD`.
    pub font_weight: Option<&'static str>,
    /// A `FontStyle` variant name: `Italic` or `Normal`.
    pub font_style: Option<&'static str>,
    pub text_color: Option<TokenStream>,
    /// A `Justify` variant name, e.g. `Center`.
    pub text_justify: Option<&'static str>,
    /// A `Visibility` variant name: `Visible`, `Hidden`, or `Inherited`.
    pub visibility: Option<&'static str>,
}

impl Styles {
    pub fn set(&mut self, prop: NodeProp, value: TokenStream) {
        self.node.insert(prop, value);
    }

    pub fn set_all(&mut self, props: &[NodeProp], value: TokenStream) {
        for &prop in props {
            self.node.insert(prop, value.clone());
        }
    }

    /// Emits the final bundle: `()`, a single component, or a tuple.
    pub fn into_token_stream(self) -> TokenStream {
        let mut components = Vec::new();

        if let Some(node) = self.node_tokens() {
            components.push(node);
        }
        if let Some(color) = &self.background {
            components.push(quote!(::bevy::ui::BackgroundColor(#color)));
        }
        if let Some(border_color) = self.border_color_tokens() {
            components.push(border_color);
        }
        if let Some(z) = &self.z_index {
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
        if let Some(color) = &self.text_color {
            components.push(quote!(::bevy::text::TextColor(#color)));
        }
        if let Some(visibility) = self.visibility {
            let visibility = format_ident!("{visibility}");
            components.push(quote!(::bevy::camera::visibility::Visibility::#visibility));
        }

        match components.len() {
            0 => quote!(()),
            1 => components.pop().unwrap(),
            _ => quote!((#(#components),*)),
        }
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
        if let Some(value) = self.node.get(&prop) {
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
            .cloned()
            .unwrap_or_else(|| quote!(::bevy::ui::OverflowAxis::DEFAULT));
        let y = y
            .cloned()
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
                value.map(|value| {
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
            self.node.get(prop).map(|value| {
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
        if let [Some(top), Some(right), Some(bottom), Some(left)] = &self.border_color
            && [right, bottom, left]
                .iter()
                .all(|side| side.to_string() == top.to_string())
        {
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
            value.as_ref().map(|value| {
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
        if let Some(size) = &self.font_size {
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
