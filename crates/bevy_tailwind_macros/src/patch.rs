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

use crate::animate;
use crate::color::{ColorKind, ColorValue};
use crate::krate;
use crate::slot::{self, Slot, SlotExpr};
use crate::style::Styles;
use crate::transition;
use crate::value::Value;
use crate::values::Length;
use crate::variant::{VARIANT_COUNT, Variant};

/// What one variant sets, keyed by slot so that later classes win per slot,
/// exactly as they do in the base accumulator.
pub type VariantSets = BTreeMap<Slot, SlotExpr>;

/// Emits `TwStyle`, or `None` when the class string used no variant, no
/// transition and no animation.
///
/// A class string with none of the three must expand byte-identically to what
/// it expanded to before any of them existed, which is what the `None` here
/// buys.
pub fn tw_style_tokens(
    base: &Styles,
    variants: &[VariantSets; VARIANT_COUNT],
) -> Option<TokenStream> {
    // A transition with no variants has nothing to travel *between* today, but
    // it is still emitted: it costs one `Option` in a component that is already
    // there, and dropping it would make adding a `hover:` later change more
    // than the hover. An animation needs no variants at all — `animate-spin`
    // on its own is the common case.
    //
    // Decided before the crate path is resolved, because resolving it reads the
    // caller's manifest — a cost no class string should pay for a component it
    // is not going to emit.
    if variants.iter().all(BTreeMap::is_empty) && !transition::emits(base) && !animate::emits(base)
    {
        return None;
    }
    let krate = krate::bevy_tailwind();
    let transition = transition::tokens(base, &krate);
    let animate = animate::tokens(base, &krate);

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

    let transition = optional(transition);
    let animate = optional(animate);
    Some(quote!({
        #(#tables)*
        #krate::TwStyle {
            base: #base_name,
            variants: [#(#slots),*],
            transition: #transition,
            animate: #animate,
        }
    }))
}

/// `Some(value)` or `None`, spelled so that the expansion compiles wherever the
/// caller has put it — including a module with its own `Option` in scope.
fn optional(value: Option<TokenStream>) -> TokenStream {
    match value {
        Some(value) => quote!(::core::option::Option::Some(#value)),
        None => quote!(::core::option::Option::None),
    }
}

/// Makes sure an entity whose variants write an outline actually has one.
///
/// A variant can only write a component the entity already carries — the
/// cascade never inserts. For almost every slot that is free: `Node` requires
/// `BackgroundColor`, `BorderColor` and `ZIndex`, the border widths and corner
/// radii *are* `Node` fields, and `Text` requires `TextColor`. `Outline` is the
/// one exception. Nothing in Bevy requires it, so
/// `focus-visible:outline-2 focus-visible:outline-sky-500` — the whole point of
/// `focus-visible:` — would silently paint nothing.
///
/// So when a variant names an outline slot and no base class did, the base gets
/// an invisible `Outline`: zero width, zero offset, transparent. Those are the
/// values `Slot::default_value()` pads the base *table* with, so the first
/// cascade would resolve them anyway; writing them here as well means the
/// component starts out invisible rather than flashing `Outline::default()`'s
/// one-pixel white for a frame, and it stays invisible in an app that never
/// adds [`TailwindPlugin`](crate::tailwind).
///
/// Call this **after** [`tw_style_tokens`], so the base table keeps padding
/// through `Slot::default_value()` rather than baking these literals.
pub fn pad_variant_targets(base: &mut Styles, variants: &[VariantSets; VARIANT_COUNT]) {
    const OUTLINE: [Slot; 3] = [Slot::OutlineWidth, Slot::OutlineOffset, Slot::OutlineColor];

    let names_outline = variants
        .iter()
        .any(|sets| OUTLINE.iter().any(|slot| sets.contains_key(slot)));
    let has_outline = base.outline_width.is_some()
        || base.outline_offset.is_some()
        || base.outline_color.is_some();
    if !names_outline || has_outline {
        return;
    }
    base.outline_width = Some(Value::Val(Length::Px(0.0)));
    base.outline_offset = Some(Value::Val(Length::Px(0.0)));
    base.outline_color = Some(Value::Color(ColorValue {
        kind: ColorKind::Transparent,
        alpha: None,
    }));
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
