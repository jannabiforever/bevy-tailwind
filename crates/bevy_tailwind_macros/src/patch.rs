//! Baking state variants into the one runtime component the macro emits.
//!
//! Two invariants make the runtime's apply-and-revert cascade correct, and
//! both are owed by this module — nothing checks them at runtime:
//!
//! 1. **`base` is total** over the union of every slot *any* variant on this
//!    entity names. A slot a variant writes but the base does not mention is
//!    padded with the runtime's own `Slot::default_value()`. That padding is
//!    the entire revert mechanism: leaving a variant is a plain write of the
//!    base value, not a snapshot restore.
//! 2. **variant tables are sparse** — exactly the slots that variant declares.
//!    A variant padded out to the union would clobber slots it has no opinion
//!    about whenever it became active alongside another variant.
//!
//! Slots the base sets but no variant names stay out of the table entirely:
//! they are already in the ordinary components the macro emits, and nothing
//! will ever overwrite them.

use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use crate::krate;
use crate::slot::{self, Slot, SlotExpr};
use crate::style::Styles;
use crate::variant::{VARIANT_COUNT, Variant};

/// What one variant sets, keyed by slot so that later classes win per slot,
/// exactly as they do in the base accumulator.
pub type VariantSets = BTreeMap<Slot, SlotExpr>;

/// Emits `TwStyle`, or `None` when the class string used no variant.
///
/// A class string with no variants must expand byte-identically to what it
/// expanded to before variants existed, which is what the `None` here buys.
pub fn tw_style_tokens(
    base: &Styles,
    variants: &[VariantSets; VARIANT_COUNT],
) -> Option<TokenStream> {
    if variants.iter().all(BTreeMap::is_empty) {
        return None;
    }
    let krate = krate::bevy_tailwind();

    // Invariant 1: the base covers every slot any variant can touch.
    let union: BTreeSet<Slot> = variants
        .iter()
        .flat_map(|sets| sets.keys().copied())
        .collect();
    let declared: BTreeMap<Slot, SlotExpr> = slot::sets(base).into_iter().collect();
    let base_entries = union
        .into_iter()
        .map(|slot| {
            let value = match declared.get(&slot) {
                Some(value) => value.to_tokens(&krate),
                // Padding calls the runtime's own table rather than copying
                // it, so the two cannot drift apart.
                None => {
                    let name = slot.ident();
                    quote!(#krate::Slot::#name.default_value())
                }
            };
            (slot, value)
        })
        .collect();

    // The tables are `const` items rather than inline `&[..]` literals
    // because their values are not const-*promotable*: `Color::srgba(..)` and
    // `Slot::default_value()` are `const fn` calls, and promotion refuses
    // those (E0716). Inside a `const` item they are ordinary constant
    // evaluation, and the reference to one is `'static` by construction.
    let base_name = format_ident!("BASE");
    let mut tables = vec![const_table(&krate, &base_name, base_entries)];
    let mut slots = Vec::with_capacity(VARIANT_COUNT);
    for variant in Variant::ALL {
        let sets = &variants[variant.index()];
        if sets.is_empty() {
            slots.push(quote!(::core::option::Option::None));
            continue;
        }
        // Invariant 2: exactly what this variant declared, nothing padded.
        let entries = sets
            .iter()
            .map(|(slot, value)| (*slot, value.to_tokens(&krate)))
            .collect();
        let name = format_ident!("{}", variant.const_name());
        tables.push(const_table(&krate, &name, entries));
        slots.push(quote!(::core::option::Option::Some(#name)));
    }

    Some(quote!({
        #(#tables)*
        #krate::TwStyle {
            base: #base_name,
            variants: [#(#slots),*],
        }
    }))
}

/// One `const NAME: &[Set] = &[(Slot::X, SlotValue::Y(..)), ..];` item.
fn const_table(
    krate: &TokenStream,
    name: &Ident,
    entries: Vec<(Slot, TokenStream)>,
) -> TokenStream {
    let entries = entries.into_iter().map(|(slot, value)| {
        let slot = slot.ident();
        quote!((#krate::Slot::#slot, #value))
    });
    quote!(const #name: &[#krate::Set] = &[#(#entries,)*];)
}
