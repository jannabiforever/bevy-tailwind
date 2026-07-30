//! The proc-macro half of [`bevy_tailwind`], and an implementation detail of
//! it: this crate emits Bevy component expressions, but cannot depend on Bevy
//! (or on `bevy_tailwind`) to test them.
//!
//! Depend on `bevy_tailwind` instead — it re-exports [`tailwind!`] and carries
//! all of the user-facing documentation, the integration tests, and the
//! doctests, so that what is tested is the path users actually write.
//!
//! [`bevy_tailwind`]: https://docs.rs/bevy_tailwind

mod class;
mod color;
mod shadow;
mod style;
mod value;
mod values;

use proc_macro::TokenStream;
use syn::{LitStr, parse_macro_input};

/// Builds a Bevy UI component bundle from a Tailwind class string.
///
/// ```text
/// let node: Node = tailwind!("flex flex-col gap-x-3");
/// ```
///
/// The result is a tuple of exactly the components the classes imply, in a
/// fixed, append-only order; a class the crate does not know is a compile
/// error, with a suggestion when one is close enough.
///
/// See the [`bevy_tailwind`](https://docs.rs/bevy_tailwind) crate
/// documentation for the supported classes, the emitted order, and the value
/// syntax. The example above is not run here because this crate cannot depend
/// on Bevy; the runnable versions live there.
#[proc_macro]
pub fn tailwind(input: TokenStream) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);

    let mut styles = style::Styles::default();
    for class in literal.value().split_whitespace() {
        if let Err(message) = class::apply_class(&mut styles, class) {
            return syn::Error::new(literal.span(), message)
                .to_compile_error()
                .into();
        }
    }
    styles.into_token_stream().into()
}
