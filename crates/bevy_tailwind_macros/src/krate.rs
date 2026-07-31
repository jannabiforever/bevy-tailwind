//! How generated code spells the runtime crate.
//!
//! Everything this crate emits for state variants names types that live in
//! `bevy_tailwind`, so the path has to survive being renamed in the caller's
//! `Cargo.toml` (`bevy_tailwind = { package = "bevy_tailwind", ... }` under a
//! different key, a vendored fork, and so on). `proc-macro-crate` answers that
//! by reading the caller's manifest.
//!
//! The cost is one manifest read per expansion that actually emits a
//! `TwStyle`; class strings with neither a variant nor a transition never call
//! in here.

use proc_macro_crate::FoundCrate;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::Ident;

/// The path prefix for `bevy_tailwind`'s public items, as generated code
/// should write it.
pub fn bevy_tailwind() -> TokenStream {
    match proc_macro_crate::crate_name("bevy_tailwind") {
        // The macro is being used inside `bevy_tailwind` itself. Its
        // `extern crate self as bevy_tailwind;` makes the absolute path
        // resolve from `src/` as well as from its integration tests, which
        // link the crate by name like any other dependency.
        Ok(FoundCrate::Itself) => quote!(::bevy_tailwind),
        Ok(FoundCrate::Name(name)) => {
            let ident = Ident::new(&name, Span::call_site());
            quote!(::#ident)
        }
        // No manifest to read — rustdoc, a build driven by something other
        // than cargo, or a caller that simply does not depend on the runtime
        // crate. The published name is the best guess, and it is right for
        // everyone who did not rename the dependency; anyone who did gets an
        // ordinary "unresolved crate" error naming it.
        Err(_) => quote!(::bevy_tailwind),
    }
}
