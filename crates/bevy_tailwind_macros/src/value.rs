//! The typed values that [`Styles`](crate::style::Styles) accumulates.
//!
//! Classes resolve to a [`Value`], not to tokens: token generation happens
//! once, at the very end, in [`Value::to_tokens`]. Keeping the accumulator
//! typed is what lets merging and de-duplication be *structural* -- the
//! `BorderColor::all(..)` collapse compares parsed colors rather than
//! rendered token strings -- and it is what later work needs in order to tell
//! a color slot from a length slot without re-parsing its own output.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::color::ColorValue;
use crate::values::Length;

/// A `bevy::text::FontSize`.
///
/// Its unit set is not [`Length`]'s: text keeps `rem` (which layout resolves
/// eagerly at 16px/rem) and has no `Percent` or `Auto`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FontSize {
    Px(f32),
    Rem(f32),
    Vw(f32),
    Vh(f32),
    VMin(f32),
    VMax(f32),
}

impl FontSize {
    fn to_tokens(self) -> TokenStream {
        match self {
            FontSize::Px(v) => quote!(::bevy::text::FontSize::Px(#v)),
            FontSize::Rem(v) => quote!(::bevy::text::FontSize::Rem(#v)),
            FontSize::Vw(v) => quote!(::bevy::text::FontSize::Vw(#v)),
            FontSize::Vh(v) => quote!(::bevy::text::FontSize::Vh(#v)),
            FontSize::VMin(v) => quote!(::bevy::text::FontSize::VMin(#v)),
            FontSize::VMax(v) => quote!(::bevy::text::FontSize::VMax(#v)),
        }
    }
}

/// A `bevy::text::FontWeight` -- one of its named constants, or a bare
/// number from a `--font-weight-*` theme token.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FontWeight {
    Named(&'static str),
    Value(u16),
}

impl FontWeight {
    pub fn to_tokens(self) -> TokenStream {
        match self {
            FontWeight::Named(name) => {
                let name = format_ident!("{name}");
                quote!(::bevy::text::FontWeight::#name)
            }
            FontWeight::Value(v) => quote!(::bevy::text::FontWeight(#v)),
        }
    }
}

/// One resolved value in [`Styles`](crate::style::Styles).
///
/// Two `Value`s are equal exactly when they mean the same thing, regardless
/// of the class that produced them (`border-red-500` and `border-x-red-500`
/// agree).
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// A `bevy::ui::Val` length.
    Val(Length),
    /// A `bevy::color::Color`.
    Color(ColorValue),
    /// A bare `f32`, for `Node`'s unitless fields (`flex_grow`).
    F32(f32),
    /// A bare `i32`, for `ZIndex`.
    I32(i32),
    /// A fieldless variant of a `bevy::ui` enum: `("Display", "Flex")`
    /// renders as `::bevy::ui::Display::Flex`.
    Variant(&'static str, &'static str),
    /// `Node::aspect_ratio`, which is an `Option<f32>`; `None` is
    /// `aspect-auto`.
    AspectRatio(Option<f32>),
    /// A grid track list: `Some(n)` repeats `n` equal tracks, `None` is the
    /// empty list of `grid-cols-none`.
    ///
    /// Alone among the variants this renders to a `Vec`, so it can never be
    /// promoted to a `const`.
    GridTracks(Option<u16>),
    /// A `bevy::text::FontSize`.
    FontSize(FontSize),
}

impl Value {
    /// Renders the value as the Bevy expression it stands for.
    pub fn to_tokens(&self) -> TokenStream {
        match self {
            Value::Val(len) => len.to_val_tokens(),
            Value::Color(color) => color.to_color_tokens(),
            Value::F32(v) => quote!(#v),
            Value::I32(v) => quote!(#v),
            Value::Variant(ty, variant) => {
                let ty = format_ident!("{ty}");
                let variant = format_ident!("{variant}");
                quote!(::bevy::ui::#ty::#variant)
            }
            Value::AspectRatio(Some(ratio)) => quote!(::core::option::Option::Some(#ratio)),
            Value::AspectRatio(None) => quote!(::core::option::Option::None),
            // Tailwind's `repeat(n, minmax(0, 1fr))` == Bevy's
            // `RepeatedGridTrack::flex`.
            Value::GridTracks(Some(count)) => {
                quote!(::bevy::ui::RepeatedGridTrack::flex(#count, 1.0))
            }
            Value::GridTracks(None) => quote!(::std::vec::Vec::new()),
            Value::FontSize(size) => size.to_tokens(),
        }
    }
}
