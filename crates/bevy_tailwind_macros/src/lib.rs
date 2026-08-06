//! The proc-macro half of [`bevy_tailwind`], and an implementation detail of
//! it: this crate emits Bevy component expressions, but cannot depend on Bevy
//! (or on `bevy_tailwind`) to test them.
//!
//! Depend on `bevy_tailwind` instead -- it re-exports [`tailwind!`] and carries
//! all of the user-facing documentation, the integration tests, and the
//! doctests, so that what is tested is the path users actually write.
//!
//! [`bevy_tailwind`]: https://docs.rs/bevy_tailwind

mod animate;
mod class;
mod color;
mod krate;
mod patch;
mod shadow;
mod slot;
mod style;
mod theme;
mod transition;
mod value;
mod values;
mod variant;

use proc_macro::TokenStream;
use syn::{LitStr, parse_macro_input};

use variant::VARIANT_COUNT;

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
/// State variants (`hover:`, `active:`, `focus:`, `focus-visible:`,
/// `focus-within:`) add one more component, `bevy_tailwind::TwStyle`, holding
/// the baked style tables that crate's plugin cascades at runtime.
/// `transition-*` and `animate-*` ride in the same component, so they cost
/// nothing further.
///
/// See the [`bevy_tailwind`](https://docs.rs/bevy_tailwind) crate
/// documentation for the supported classes, the emitted order, and the value
/// syntax. The example above is not run here because this crate cannot depend
/// on Bevy; the runnable versions live there.
#[proc_macro]
pub fn tailwind(input: TokenStream) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);

    match expand(&literal.value()) {
        Ok(tokens) => tokens.into(),
        Err(message) => syn::Error::new(literal.span(), message)
            .to_compile_error()
            .into(),
    }
}

/// Turns a whole class string into the bundle expression it stands for.
///
/// Base classes accumulate into one [`style::Styles`]; each variant class is
/// applied to a *fresh* accumulator, so that what it sets can be read back as
/// a list of slots and checked for variant-ability on its own.
fn expand(classes: &str) -> Result<proc_macro2::TokenStream, String> {
    theme::reset_used();
    let mut base = style::Styles::default();
    let mut variants: [patch::VariantSets; VARIANT_COUNT] = Default::default();

    for class in classes.split_whitespace() {
        let (variant, utility) = variant::split(class)?;
        let Some(variant) = variant else {
            class::apply_class(&mut base, utility)?;
            continue;
        };
        let mut scratch = style::Styles::default();
        class::apply_class(&mut scratch, utility)?;
        variants[variant.index()].extend(slot::variant_sets(&scratch, class, utility)?);
    }

    // Whole-string rather than per-class, because `duration-200 transition-colors`
    // and `transition-colors duration-200` have to mean the same thing.
    transition::check(&base)?;

    // Computed before the base is consumed, and appended last: `TwStyle` is
    // position 12 of the emitted tuple.
    let tw_style = patch::tw_style_tokens(&base, &variants);
    // Strictly after the table above, so that padding there still goes through
    // the runtime's `Slot::default_value()` instead of these literals.
    patch::pad_variant_targets(&mut base, &variants);
    let mut components = base.into_components();
    components.extend(tw_style);
    let tokens = style::bundle_tokens(components);
    // A class that read the theme ties its call site to the file: the
    // `include_bytes!` makes cargo re-run this macro when the CSS changes,
    // and only for the call sites that actually depend on it.
    Ok(match theme::take_used() {
        Some(path) => quote::quote!({
            const _: &[u8] = ::core::include_bytes!(#path);
            #tokens
        }),
        None => tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expansion(classes: &str) -> String {
        expand(classes).expect(classes).to_string()
    }

    fn error(classes: &str) -> String {
        expand(classes).unwrap_err()
    }

    /// The exact expansion of the variant emission paths.
    ///
    /// Read these as the specification they are: the base table is padded to
    /// the union of the variants' slots and nothing else, each variant table
    /// lists only its own slots, and the whole thing is `const` items inside
    /// a block so that the `&[..]` references are `'static` without relying
    /// on const promotion.
    const GOLDEN: &[(&str, &str)] = &[
        // The canonical case. `rounded-lg` is absent from every table: no
        // variant names the radius, so it stays an ordinary `Node` field.
        (
            "bg-slate-800 rounded-lg hover:bg-slate-700 active:bg-slate-900",
            "(:: bevy :: ui :: Node { border_radius : :: bevy :: ui :: BorderRadius { top_left : :: bevy :: ui :: Val :: Px (8f32) , top_right : :: bevy :: ui :: Val :: Px (8f32) , bottom_right : :: bevy :: ui :: Val :: Px (8f32) , bottom_left : :: bevy :: ui :: Val :: Px (8f32) , } , .. :: bevy :: ui :: Node :: DEFAULT } , :: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800)) , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800))) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_700))) ,] ; const ACTIVE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_900))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: Some (ACTIVE)] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } })",
        ),
        // No base class for the slot the variant names: the base table is
        // padded from the runtime's own default, which is what reverting
        // writes back.
        (
            "hover:bg-red-500",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: Slot :: Background . default_value ()) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: RED_500))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } }",
        ),
        // A `Val` slot and a non-promotable color in one variant -- and the
        // invisible `Outline` the variant drags in, because nothing in Bevy
        // requires that component and the cascade only ever writes. Note the
        // base *table* still pads through `Slot::default_value()`: the
        // component pad is computed after the table, so the two never merge.
        (
            "focus-visible:outline-2 focus-visible:outline-[#22ccff]/50",
            "(:: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (0f32) , offset : :: bevy :: ui :: Val :: Px (0f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE) , } , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: OutlineWidth , :: bevy_tailwind :: Slot :: OutlineWidth . default_value ()) , (:: bevy_tailwind :: Slot :: OutlineColor , :: bevy_tailwind :: Slot :: OutlineColor . default_value ()) ,] ; const FOCUS_VISIBLE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: OutlineWidth , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (2f32))) , (:: bevy_tailwind :: Slot :: OutlineColor , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: srgba (0.13333334f32 , 0.8f32 , 1f32 , 0.5f32))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: Some (FOCUS_VISIBLE) , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } })",
        ),
        // The same variant over a base that already names an outline: the pad
        // stays out of the way and the base class's own values are emitted.
        (
            "outline-hidden focus-visible:outline-sky-500",
            "(:: bevy :: ui :: Outline { width : :: bevy :: ui :: Val :: Px (2f32) , offset : :: bevy :: ui :: Val :: Px (2f32) , color : :: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE) , } , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: OutlineColor , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: Srgba :: NONE))) ,] ; const FOCUS_VISIBLE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: OutlineColor , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SKY_500))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: Some (FOCUS_VISIBLE) , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } })",
        ),
        // Two variants over disjoint slots: the base is padded across
        // the union of both, while each variant table stays sparse. A
        // variant padded out to the union would clobber the other's
        // slots the moment they were live together.
        (
            "hover:bg-slate-700 active:rounded-2xl",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: Slot :: Background . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusTopLeft , :: bevy_tailwind :: Slot :: RadiusTopLeft . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusTopRight , :: bevy_tailwind :: Slot :: RadiusTopRight . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusBottomRight , :: bevy_tailwind :: Slot :: RadiusBottomRight . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusBottomLeft , :: bevy_tailwind :: Slot :: RadiusBottomLeft . default_value ()) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_700))) ,] ; const ACTIVE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: RadiusTopLeft , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusTopRight , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusBottomRight , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusBottomLeft , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: Some (ACTIVE)] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } }",
        ),
        // `ZIndex` is the one slot whose runtime arm is not the obvious one.
        (
            "hover:z-50",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: ZIndex , :: bevy_tailwind :: Slot :: ZIndex . default_value ()) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: ZIndex , :: bevy_tailwind :: SlotValue :: F32 (50f32)) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } }",
        ),
        // The canonical transition: one property list named, the duration and
        // the curve filled in from Tailwind's defaults so that the expansion
        // says what it does rather than deferring to the runtime.
        (
            "bg-slate-800 hover:bg-slate-700 transition-colors",
            "(:: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800)) , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800))) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_700))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: Some (:: bevy_tailwind :: Transition { properties : :: bevy_tailwind :: PropMask :: COLORS , duration : 0.15f32 , delay : 0f32 , easing : :: bevy_tailwind :: Easing :: EASE_IN_OUT , }) , animate : :: core :: option :: Option :: None , } })",
        ),
        // All four slots named, and bare `transition`'s property list -- which
        // covers everything paint-like and nothing that moves the layout.
        (
            "transition duration-200 delay-75 ease-out hover:bg-red-500",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: Slot :: Background . default_value ()) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: RED_500))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: Some (:: bevy_tailwind :: Transition { properties : :: bevy_tailwind :: PropMask :: DEFAULT , duration : 0.2f32 , delay : 0.075f32 , easing : :: bevy_tailwind :: Easing :: EASE_OUT , }) , animate : :: core :: option :: Option :: None , } }",
        ),
        // An arbitrary curve becomes a `const fn` call whose arguments are
        // literals -- the coefficients are computed inside it, at compile time,
        // because `CubicSegment::new_bezier_easing` is not `const`. Note also
        // that `transition-all` is the only property list that reaches a corner
        // radius: it is the only one covering the layout group.
        (
            "transition-all ease-[cubic-bezier(0.68,-0.55,0.27,1.55)] hover:rounded-2xl",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: RadiusTopLeft , :: bevy_tailwind :: Slot :: RadiusTopLeft . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusTopRight , :: bevy_tailwind :: Slot :: RadiusTopRight . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusBottomRight , :: bevy_tailwind :: Slot :: RadiusBottomRight . default_value ()) , (:: bevy_tailwind :: Slot :: RadiusBottomLeft , :: bevy_tailwind :: Slot :: RadiusBottomLeft . default_value ()) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: RadiusTopLeft , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusTopRight , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusBottomRight , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) , (:: bevy_tailwind :: Slot :: RadiusBottomLeft , :: bevy_tailwind :: SlotValue :: Val (:: bevy :: ui :: Val :: Px (16f32))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: Some (:: bevy_tailwind :: Transition { properties : :: bevy_tailwind :: PropMask :: ALL , duration : 0.15f32 , delay : 0f32 , easing : :: bevy_tailwind :: Easing :: cubic_bezier (0.68f32 , - 0.55f32 , 0.27f32 , 1.55f32) , }) , animate : :: core :: option :: Option :: None , } }",
        ),
        // A transition with no variants: the base table is empty, because it is
        // the union of the variants' slots and there are none. The component is
        // emitted anyway, so that adding a `hover:` later changes only the
        // hover. The escape hatch onto Bevy's own easing library rides along.
        (
            "transition-colors ease-[bevy:ElasticOut]",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: Some (:: bevy_tailwind :: Transition { properties : :: bevy_tailwind :: PropMask :: COLORS , duration : 0.15f32 , delay : 0f32 , easing : :: bevy_tailwind :: Easing :: Function (:: bevy :: math :: curve :: EaseFunction :: ElasticOut) , }) , animate : :: core :: option :: Option :: None , } }",
        ),
        // `transition-none` names an empty property list, so no `Transition` is
        // emitted at all and the timing class alongside it is inert rather than
        // an error -- the expansion is the plain hover one, byte for byte.
        (
            "bg-slate-800 hover:bg-slate-700 transition-none duration-200",
            "(:: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800)) , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800))) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_700))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: None , } })",
        ),
        // `animate-spin` on its own: no variants, no transition, and still a
        // `TwStyle` -- an animation is the one thing in it that needs neither a
        // state to react to nor a value to travel between.
        (
            "animate-spin",
            "{ const BASE : & [:: bevy_tailwind :: Set] = & [] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: Some (:: bevy_tailwind :: Animate :: Spin) , } }",
        ),
        // The whole of the ping example, with the animation riding in the same
        // component the variants would have used. `Node` requires `UiTransform`,
        // so the scale keyframes have somewhere to land without the tuple growing.
        (
            "size-3 rounded-full bg-sky-400 animate-ping",
            "(:: bevy :: ui :: Node { width : :: bevy :: ui :: Val :: Px (12f32) , height : :: bevy :: ui :: Val :: Px (12f32) , border_radius : :: bevy :: ui :: BorderRadius { top_left : :: bevy :: ui :: Val :: Px (9999f32) , top_right : :: bevy :: ui :: Val :: Px (9999f32) , bottom_right : :: bevy :: ui :: Val :: Px (9999f32) , bottom_left : :: bevy :: ui :: Val :: Px (9999f32) , } , .. :: bevy :: ui :: Node :: DEFAULT } , :: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SKY_400)) , { const BASE : & [:: bevy_tailwind :: Set] = & [] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: None , animate : :: core :: option :: Option :: Some (:: bevy_tailwind :: Animate :: Ping) , } })",
        ),
        // All three at once, and independent: the variant decides the color, the
        // transition decides how it travels there, and the animation fades
        // whatever it arrives at.
        (
            "bg-slate-800 hover:bg-slate-700 animate-pulse transition-colors",
            "(:: bevy :: ui :: BackgroundColor (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800)) , { const BASE : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_800))) ,] ; const HOVER : & [:: bevy_tailwind :: Set] = & [(:: bevy_tailwind :: Slot :: Background , :: bevy_tailwind :: SlotValue :: Color (:: bevy :: color :: Color :: Srgba (:: bevy :: color :: palettes :: tailwind :: SLATE_700))) ,] ; :: bevy_tailwind :: TwStyle { base : BASE , variants : [:: core :: option :: Option :: None , :: core :: option :: Option :: Some (HOVER) , :: core :: option :: Option :: None , :: core :: option :: Option :: None , :: core :: option :: Option :: None] , transition : :: core :: option :: Option :: Some (:: bevy_tailwind :: Transition { properties : :: bevy_tailwind :: PropMask :: COLORS , duration : 0.15f32 , delay : 0f32 , easing : :: bevy_tailwind :: Easing :: EASE_IN_OUT , }) , animate : :: core :: option :: Option :: Some (:: bevy_tailwind :: Animate :: Pulse) , } })",
        ),
    ];

    #[test]
    fn variant_expansions_are_pinned() {
        for (classes, expected) in GOLDEN {
            assert_eq!(
                &expansion(classes),
                expected,
                "expansion changed for `{classes}`"
            );
        }
    }

    /// Rule zero of this feature: adding variants to the language must not
    /// move a single byte of what a variant-free class string expands to.
    #[test]
    fn a_class_string_without_variants_emits_no_tw_style() {
        for classes in [
            "",
            "flex",
            "bg-red-500",
            "flex p-2 bg-slate-900 border border-slate-600 z-50 text-white shadow-md outline-2",
        ] {
            let expansion = expansion(classes);
            assert!(
                !expansion.contains("TwStyle"),
                "`{classes}` emitted a TwStyle: {expansion}"
            );
        }
        // And the whole-expansion pin lives in `style.rs`'s GOLDEN, which
        // goes through the same `Styles` path this one does.
        assert_eq!(expansion("flex"), {
            let mut styles = style::Styles::default();
            class::apply_class(&mut styles, "flex").unwrap();
            style::bundle_tokens(styles.into_components()).to_string()
        });
    }

    /// The base table is total over the *union* of the variants' slots, and
    /// no larger: a base class nobody varies stays an ordinary component.
    #[test]
    fn the_base_table_is_the_union_and_nothing_more() {
        let expansion = expansion("bg-slate-800 rounded-lg p-4 hover:bg-slate-700");
        let base = expansion
            .split("const BASE")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .expect("no base table");
        assert!(base.contains("Slot :: Background"), "{base}");
        assert!(!base.contains("Radius"), "radius is not varied: {base}");
        // ...but it is still emitted as a plain `Node` field.
        assert!(expansion.contains("border_radius"));
    }

    /// Every variant table lists only what that variant declared. Padding one
    /// out to the union would make it clobber slots it has no opinion about
    /// as soon as two variants were live at once.
    #[test]
    fn variant_tables_stay_sparse() {
        let expansion = expansion("hover:bg-slate-700 active:rounded-2xl");
        let hover = expansion
            .split("const HOVER")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .expect("no hover table");
        assert!(hover.contains("Background"), "{hover}");
        assert!(!hover.contains("Radius"), "hover names no radius: {hover}");
        // The base, by contrast, covers both.
        let base = expansion
            .split("const BASE")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .expect("no base table");
        assert!(base.contains("Background"), "{base}");
        assert!(base.contains("RadiusTopLeft"), "{base}");
    }

    /// Classes merge per slot within a variant exactly as they do in the
    /// base, and the two accumulators never leak into each other.
    #[test]
    fn variants_merge_per_slot_and_stay_separate() {
        assert_eq!(
            expansion("hover:bg-red-500 hover:bg-blue-500"),
            expansion("hover:bg-blue-500")
        );
        // A base class and a variant class for the same slot both survive.
        let both = expansion("bg-red-500 hover:bg-blue-500");
        assert!(both.contains("RED_500"));
        assert!(both.contains("BLUE_500"));
        // Order does not matter.
        assert_eq!(
            expansion("hover:bg-blue-500 bg-red-500"),
            expansion("bg-red-500 hover:bg-blue-500")
        );
    }

    #[test]
    fn all_five_variants_reach_their_own_table_slot() {
        for (classes, expected) in [
            ("focus-within:bg-red-500", 0),
            ("hover:bg-red-500", 1),
            ("focus:bg-red-500", 2),
            ("focus-visible:bg-red-500", 3),
            ("active:bg-red-500", 4),
        ] {
            let expansion = expansion(classes);
            let position = expansion
                .split("variants : [")
                .nth(1)
                .expect("no variants array")
                .split(',')
                .position(|entry| entry.contains("Some"))
                .expect("no Some entry");
            assert_eq!(position, expected, "`{classes}` landed in the wrong slot");
        }
    }

    /// Order does not matter, here as everywhere: the timing check runs over
    /// the finished accumulator rather than class by class.
    #[test]
    fn transition_classes_commute_with_everything_else() {
        assert_eq!(
            expansion("duration-200 transition-colors hover:bg-red-500"),
            expansion("hover:bg-red-500 transition-colors duration-200")
        );
        assert_eq!(
            expansion("transition-colors duration-100 duration-300 hover:bg-red-500"),
            expansion("transition-colors duration-300 hover:bg-red-500"),
            "last one wins per slot"
        );
    }

    /// `transition-none` is a named property list that happens to be empty, so
    /// it emits no transition at all -- down to the byte.
    #[test]
    fn transition_none_expands_to_no_transition() {
        assert_eq!(
            expansion("bg-slate-800 hover:bg-slate-700 transition-none"),
            expansion("bg-slate-800 hover:bg-slate-700")
        );
        // And it excuses the timing classes, which would otherwise be rejected
        // for describing a transition nobody turned on.
        assert!(expand("duration-200 hover:bg-red-500").is_err());
        assert!(expand("transition-none duration-200 hover:bg-red-500").is_ok());
    }

    /// A transition is a property of the entity, not of one of its states.
    #[test]
    fn a_variant_cannot_carry_a_transition() {
        for class in [
            "hover:transition-colors",
            "focus:duration-200",
            "active:ease-out",
            "hover:delay-75",
        ] {
            let message = error(&format!("bg-red-500 {class}"));
            assert!(
                message.contains("belongs to the entity"),
                "`{class}`: {message}"
            );
        }
    }

    /// Neither is an animation -- and for a stronger reason: it does not react
    /// to a state at all, it runs on its own clock.
    #[test]
    fn a_variant_cannot_carry_an_animation() {
        for class in ["hover:animate-spin", "focus-visible:animate-pulse"] {
            let message = error(&format!("bg-red-500 {class}"));
            assert!(
                message.contains("belongs to the entity"),
                "`{class}`: {message}"
            );
            assert!(message.contains("own clock"), "`{class}`: {message}");
        }
    }

    /// `animate-none` names an empty animation, so no `TwStyle` is emitted for
    /// it at all -- down to the byte.
    #[test]
    fn animate_none_expands_to_no_animation() {
        assert_eq!(
            expansion("bg-red-500 animate-none"),
            expansion("bg-red-500")
        );
        assert_eq!(expansion("animate-none"), expansion(""));
        // And it overrides an earlier animation rather than being ignored.
        assert_eq!(
            expansion("animate-spin animate-none"),
            expansion("animate-none")
        );
        assert_eq!(
            expansion("animate-none animate-spin"),
            expansion("animate-spin"),
            "last one wins in both directions"
        );
    }

    /// An animation needs no variant, no transition and no timing class -- it
    /// is the one thing in `TwStyle` that stands entirely on its own.
    #[test]
    fn an_animation_alone_emits_a_style() {
        let bounce = expansion("animate-bounce");
        assert!(bounce.contains("Animate :: Bounce"), "{bounce}");
        assert!(
            bounce.contains("const BASE : & [:: bevy_tailwind :: Set] = & [] ;"),
            "with an empty base table, because there are no variants: {bounce}"
        );
        // And it commutes with everything else, like every other class.
        assert_eq!(
            expansion("animate-spin bg-red-500 hover:bg-blue-500"),
            expansion("hover:bg-blue-500 bg-red-500 animate-spin")
        );
    }

    /// A misspelled utility behind a variant still gets the ordinary class
    /// suggestion -- the prefix is stripped before dispatch, not around it.
    #[test]
    fn errors_from_inside_a_variant_still_suggest() {
        assert!(error("hover:flex-box").contains("did you mean `flex-row`?"));
        assert!(error("hover:p-oops").contains("`oops`"));
    }
}
