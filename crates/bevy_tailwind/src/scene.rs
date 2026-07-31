//! The bridge from a `tailwind!` bundle into a `bsn!` scene.
//!
//! `bsn!` composes [`Scene`]s, and `tailwind!` produces a bundle of plain
//! components — and no component in Bevy implements [`Scene`]. [`tw`] is the
//! one adapter between them; the whole of it is a
//! [`SceneFunction`] pushing the bundle as a bundle template.

use bevy::ecs::bundle::Bundle;
use bevy::ecs::template::template;
use bevy::scene::{ResolveContext, ResolvedScene, Scene, SceneFunction};

/// Lifts a `tailwind!` bundle into a [`Scene`], so that it can be written
/// inside a `bsn!` block.
///
/// ```rust
/// # use bevy::prelude::*;
/// # use bevy_tailwind::{tailwind, tw};
/// let scene = bsn! {
///     {tw(tailwind!("flex flex-col gap-4 p-6 bg-slate-800 hover:bg-slate-700"))}
///     Children [
///         (Text::new("Hello, Tailwind!") {tw(tailwind!("text-2xl font-bold text-white"))})
///     ]
/// };
/// ```
///
/// Without it, the same expression does not compile: the braces in `bsn!` take
/// an expression that implements [`Scene`], and `Node` does not.
///
/// # One entity, one owner per component
///
/// What `tw` adds is a *bundle template*, which Bevy inserts whole; what the
/// rest of `bsn!` adds are *patches*, which start from a component's
/// [`Default`] and are applied afterwards. So on one entity, a `bsn!` patch of
/// a component beats `tw`'s value of that same component **entirely** — not
/// field by field, and regardless of which came first in the block:
///
/// ```rust
/// # use bevy::prelude::*;
/// # use bevy_tailwind::{tailwind, tw};
/// // Don't: the patch wins, so the padding from `p-4` is lost.
/// let _ = bsn! {
///     {tw(tailwind!("flex p-4"))}
///     Node { width: percent(50.0) }
/// };
///
/// // Do: name the whole component on one side.
/// let _ = bsn! {
///     {tw(tailwind!("flex p-4 w-1/2"))}
/// };
/// ```
///
/// Components `tailwind!` never emits are unaffected — `Name`, your own
/// markers, `Button`, `on(..)` observers and `Children` all compose with `tw`
/// as usual. The list of the twelve it does emit is in the
/// [crate documentation](crate).
///
/// [`SceneFunction`]: bevy::scene::SceneFunction
pub fn tw<B: Bundle + Clone>(bundle: B) -> impl Scene {
    SceneFunction(move |_: &mut ResolveContext, scene: &mut ResolvedScene| {
        scene.push_bundle_template(template(move |_| Ok(bundle.clone())));
    })
}
