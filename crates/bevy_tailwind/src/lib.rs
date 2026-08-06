//! Write Bevy UI the way you write Tailwind.
//!
//! The [`tailwind!`] macro turns a Tailwind utility class string into a Bevy
//! component bundle at compile time -- no runtime parsing, no stylesheet
//! assets, and unknown classes are compile errors.
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use bevy_tailwind::tailwind;
//!
//! fn setup(mut commands: Commands) {
//!     // A vertically centered column, filling the screen.
//!     commands
//!         .spawn(tailwind!("flex flex-col items-center justify-center w-full h-full gap-4"))
//!         .with_children(|parent| {
//!             // A card with a caption.
//!             parent
//!                 .spawn(tailwind!("p-6 rounded-xl bg-slate-800 border border-slate-600"))
//!                 .with_child((
//!                     Text::new("Hello, Tailwind!"),
//!                     tailwind!("text-2xl font-bold text-center text-white"),
//!                 ));
//!         });
//! }
//! ```
//!
//! The macro expands to a tuple of the components the classes imply, in a
//! fixed order:
//!
//! 1. [`Node`](https://docs.rs/bevy/latest/bevy/ui/struct.Node.html) -- layout
//!    (display, flex, grid, sizing, spacing, position, overflow, radius)
//! 2. `BackgroundColor` -- from `bg-*`
//! 3. `BorderColor` -- from `border-{color}`
//! 4. `ZIndex` -- from `z-*`
//! 5. `TextFont` -- from `text-{size}`, `font-{weight}`, `italic`
//! 6. `TextLayout` -- from `text-left`/`text-center`/...
//! 7. `TextColor` -- from `text-{color}`
//! 8. `Visibility` -- from `visible`/`invisible`
//! 9. `BoxShadow` -- from `shadow-*`
//! 10. `TextShadow` -- from `text-shadow-*`
//! 11. `Outline` -- from `outline-*`
//! 12. [`TwStyle`] -- from `hover:*`, `active:*`, `focus*:*`, `transition-*`,
//!     `animate-*`
//!
//! Only what you name is emitted: `tailwind!("bg-red-500")` is just a
//! `BackgroundColor`, and `tailwind!("flex")` is just a `Node`.
//!
//! That order is a stable part of the API, so destructuring the tuple by
//! position keeps working: any component added later is appended to the end,
//! never inserted between the ones above.
//!
//! # Compile-time checking
//!
//! Classes are resolved while your crate compiles, so the expansion is a
//! plain expression with no lookups left in it:
//!
//! ```rust
//! use bevy::ui::{Display, FlexDirection, Node, Val};
//! use bevy_tailwind::tailwind;
//!
//! let node: Node = tailwind!("flex flex-col gap-x-3");
//! assert_eq!(node.display, Display::Flex);
//! assert_eq!(node.flex_direction, FlexDirection::Column);
//! assert_eq!(node.column_gap, Val::Px(12.0));
//! ```
//!
//! Misspelled classes fail at compile time, with a suggestion when one is
//! close enough:
//!
//! ```rust,compile_fail
//! # use bevy_tailwind::tailwind;
//! let node = tailwind!("flex flex-box"); // error: did you mean `flex-col`?
//! ```
//!
//! # Values
//!
//! - The spacing scale is Tailwind's: one unit is 4px (`p-4` = 16px),
//!   `p-px` = 1px -- unless a `--spacing` theme token rescales it (see
//!   [Theme tokens](#theme-tokens)).
//! - Fractions become percentages (`w-1/2` = 50%), `w-full` = 100%,
//!   `w-screen`/`h-screen` = 100vw/100vh.
//! - Arbitrary values work where you'd expect: `w-[32px]`, `h-[50%]`,
//!   `text-[18px]`, `bg-[#22ccff]`, `aspect-[21/9]`, `rounded-[3px]`.
//!   `rem` values are converted at 16px/rem for layout and kept as
//!   `FontSize::Rem` for text.
//! - `calc()` folds at compile time inside arbitrary values:
//!   `w-[calc(100%/3)]`, `h-[calc(1rem+4px)]`, `top-[calc(100%_-_25%)]`
//!   (underscores read as spaces, Tailwind's convention). Only expressions
//!   that reduce to a single unit fold -- `calc(100% - 2rem)` needs a unit
//!   mix [`Val`](https://docs.rs/bevy/latest/bevy/ui/enum.Val.html) cannot
//!   hold, and the compile error says exactly that.
//! - Colors come from Bevy's built-in Tailwind palette
//!   (`bevy::color::palettes::tailwind`): `bg-slate-900`, `text-amber-300`,
//!   plus `white`, `black`, and `transparent`. Opacity modifiers are
//!   supported: `bg-black/50`. Every color expands to a `Color::Srgba`
//!   value -- including `white`/`black`/`transparent`, which are *not*
//!   `Color::WHITE`/`BLACK`/`NONE` (those are `LinearRgba` constants, and a
//!   `Color` in one color space is never `==` to the same color in another).
//!
//! # Theme tokens
//!
//! Put a `tailwind.theme.css` next to your `Cargo.toml` and its custom
//! properties become part of the class language, resolved to constants at
//! compile time:
//!
//! ```css
//! @theme {
//!   --color-primary: #38bdf8;
//!   --color-accent: var(--color-primary);
//!   --color-link: var(--color-sky-500); /* the built-in palette, by reference */
//!   --spacing: 0.25rem;                 /* the numeric scale's base unit */
//!   --text-huge: 2.5rem;                /* enables text-huge */
//!   --radius-card: 0.75rem;             /* enables rounded-card */
//! }
//! ```
//!
//! ```rust
//! # use bevy_tailwind::tailwind;
//! # use bevy::ui::BackgroundColor;
//! // This crate's own tailwind.theme.css defines `--color-primary`,
//! // `--text-huge`, and `--radius-card`.
//! let card = tailwind!("bg-primary text-huge rounded-card p-4");
//! # let _: (bevy::ui::Node, BackgroundColor, bevy::text::TextFont) = card;
//! ```
//!
//! The file is ordinary CSS -- only `--name: value;` declarations are read
//! and everything around them is ignored, so a preset (a Tailwind v4
//! `@theme` block, a shadcn/tweakcn theme) drops in nearly unchanged.
//! `--color-*` tokens become utility colors (hex, `rgb()`, `hsl()`,
//! `oklch()`, or `var()` chains); `--text-*`, `--radius-*`, `--aspect-*`,
//! `--font-weight-*` and `--ease-*` shadow and extend their preset families
//! (bare `rounded` reads `--radius`); `--spacing` rescales the numeric
//! scale, and `--spacing-gutter: 1.5rem` adds `p-gutter`-style named steps;
//! `--default-transition-duration` / `--default-transition-timing-function`
//! replace the transition defaults. Length tokens take `calc()` and `var()`
//! too, so a preset's `--radius-card: calc(var(--radius) + 2px)` folds down
//! to one `Val`.
//! Tokens shadow the built-ins, and a token the file does not define stays
//! a compile error. Editing the file rebuilds exactly the call sites that
//! used its tokens.
//!
//! # Merging
//!
//! Classes merge last-one-wins per property, per side -- `p-4 pl-2` pads
//! left by 8px and everything else by 16px, and `border-2 border-t-4`
//! thickens only the top edge, exactly like Tailwind.
//!
//! # Shadows
//!
//! `shadow-2xs` ... `shadow-2xl` (and bare `shadow`, the v4 alias for
//! `shadow-sm`) expand to `BoxShadow`; `text-shadow-2xs` ... `text-shadow-lg`
//! expand to `TextShadow`. Size and color are independent, like Tailwind's
//! own `--tw-shadow` / `--tw-shadow-color`, so `shadow-lg shadow-red-500/40`
//! and `shadow-red-500/40 shadow-lg` agree -- and a color with no size emits
//! nothing at all, matching upstream. `shadow-none` is an empty (inert)
//! `BoxShadow`; `text-shadow-none` emits nothing.
//!
//! Bevy only *draws* these with the `bevy_ui_render` feature, which is on by
//! default. Two fidelity caveats are inherent to Bevy 0.19: shadow spread
//! scales a node's height proportionally rather than adding to it, so it is
//! exact only on square nodes, and `TextShadow` is a single unblurred layer,
//! so `text-shadow-sm`/`-md`/`-lg` collapse three blurred layers into one.
//!
//! # Outlines
//!
//! `outline`, `outline-{n}`, `outline-[{len}]`, `outline-{color}`,
//! `outline-offset-{n}` and `-outline-offset-{n}` expand to `Outline`, whose
//! three fields are three independent slots. Naming any one of them emits
//! the component with the other two filled in from `Outline`'s own defaults
//! (1px wide, no offset, white).
//!
//! `outline-none` and `outline-hidden` keep the component and make it
//! invisible rather than dropping it, as Bevy's own documentation asks --
//! repeatedly inserting and removing an `Outline` moves the entity between
//! archetype tables.
//!
//! # State variants
//!
//! `hover:`, `active:`, `focus:`, `focus-visible:` and `focus-within:` prefix
//! any utility from the paint-and-edge subset -- background, border colors and
//! widths, corner radii, text color, z-index and outline:
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use bevy_tailwind::{TailwindPlugin, tailwind};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, TailwindPlugin))
//!         .add_systems(Startup, setup)
//!         .run();
//! }
//!
//! fn setup(mut commands: Commands) {
//!     commands.spawn(tailwind!(
//!         "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 active:bg-slate-900"
//!     ));
//! }
//! ```
//!
//! Such a class string emits one extra component, [`TwStyle`], holding the
//! `&'static` tables the macro baked. [`TwState`] holds which variants are live
//! on the entity, and [`TailwindPlugin`] cascades one into the other in
//! `PostUpdate`. Both driver components arrive through `#[require]`, so the
//! emitted tuple grows by exactly one; nothing is parsed or allocated per
//! frame. Without the plugin the base style still spawns and the variants
//! simply never fire.
//!
//! The cascade *writes* components; it never inserts them. That is invisible
//! for almost everything -- `Node` requires `BackgroundColor`, `BorderColor` and
//! `ZIndex`, the border widths and corner radii are `Node`'s own fields, and
//! `Text` requires `TextColor` -- but nothing in Bevy requires `Outline`. So a
//! class string whose variants name an outline and whose base does not gets an
//! invisible `Outline` (zero width, transparent) added to the emitted tuple,
//! which is what makes `focus-visible:outline-2` paint a ring rather than
//! nothing at all.
//!
//! Utilities outside that subset are compile errors that name the reason --
//! `hover:text-center` (`TextLayout` is not `PartialEq`), `hover:text-xl`
//! (a changed `TextFont` re-shapes the text), `hover:grid-cols-3` (`Vec` track
//! lists are not `const`), `hover:shadow-lg` (writing a `BoxShadow` allocates),
//! `hover:w-64` (v1 variants are paint-only). So are stacked variants,
//! `group-*:` / `peer-*:`, arbitrary `[&:hover]:` selectors and breakpoints.
//!
//! ## Making focus work
//!
//! **Nothing in Bevy 0.19 focuses a UI node on its own.** `hover:` and
//! `active:` work the moment you add [`TailwindPlugin`]; `focus:` needs one of
//! three tiers of wiring, and without any of them a `focus:` class compiles,
//! spawns and then never fires:
//!
//! 1. [`AutoFocus`](bevy::input_focus::AutoFocus) -- a component hook, so it
//!    works with `DefaultPlugins` and nothing else. Spawn it beside your style
//!    and the entity is focused at spawn.
//! 2. `TabNavigationPlugin` + `TabGroup` on an ancestor + `TabIndex` on the
//!    node. `TabIndex` is the *sole* gate on becoming focused, nothing in Bevy
//!    inserts it for you, and `TabNavigationPlugin` is **not** part of
//!    `DefaultPlugins`. Click-to-focus additionally needs Bevy's `bevy_picking`
//!    feature.
//! 3. Drive it yourself: `input_focus.set(entity, FocusCause::Navigated)`.
//!
//! `focus-visible:` is narrower still. It is `focus:` **and**
//! `InputFocusVisible`, which only `TabNavigationPlugin`'s keyboard handler
//! ever sets to `true` -- so mouse clicks give you `focus:` without the ring, as
//! CSS intends, and gamepad/directional navigation gives you neither unless
//! your app sets the flag itself.
//!
//! The mirror that feeds all three bits lives behind the `focus` Cargo feature,
//! which is on by default and pulls in `bevy/bevy_input_focus`. Turning it off
//! removes the mirror and nothing else: the bits, the slots and the macro's
//! output are all feature-independent, so a class string written against one
//! build keeps compiling against the other. The README's "Making focus work"
//! section has the whole thing, with the caveats.
//!
//! ## Variants own the slots they name
//!
//! While [`TwStyle`] is present, the slots your classes name belong to this
//! crate. A write of your own into one of them lasts until the next state
//! change and is then overwritten by the cascade -- reverting *is* writing the
//! base value back. Slots no class names are never touched.
//!
//! ## Divergences from CSS
//!
//! Touch counts as hover: Tailwind gates `hover:` behind
//! `@media (hover: hover)`, and Bevy has no capability query. Overlapping
//! siblings both hover, because `Node` requires `FocusPolicy::Pass` -- and
//! conversely `bevy_ui::widget::Button` requires `FocusPolicy::Block`, so
//! `hover:` on a `Button`'s ancestor stops working. Dragging off a pressed node
//! keeps it pressed, and a press always implies a hover. `hover:text-*` does
//! not cascade to child text entities; put it on the `Text` entity itself.
//!
//! On the focus side: at most one entity is ever focused, focus starts parked
//! on the primary window rather than on nothing, and because the mirror is
//! driven by focus *changes*, an entity spawned into an already-focused subtree
//! does not pick up `focus-within:` until focus next moves.
//!
//! The README lists these in full, along with the pattern for testing variants
//! headlessly by writing `Interaction` yourself.
//!
//! # Transitions
//!
//! `transition-colors` makes a variant's colors travel instead of jump, over
//! `duration-*` at `ease-*`, after `delay-*`:
//!
//! ```rust,no_run
//! # use bevy_tailwind::tailwind;
//! let _ = tailwind!(
//!     "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-600 \
//!      transition-colors duration-200 ease-out"
//! );
//! ```
//!
//! Durations and delays are plain milliseconds -- Tailwind v4 has no fixed
//! scale -- and arbitrary values take a CSS time: `duration-[0.25s]`,
//! `delay-[80ms]`. The curves are `ease-linear`, `ease-in`, `ease-out`,
//! `ease-in-out` (the default) and `ease-initial`, plus
//! `ease-[cubic-bezier(a,b,c,d)]` and, as an extension, `ease-[bevy:BackOut]`
//! for any of Bevy's own [`EaseFunction`](bevy::math::curve::EaseFunction)
//! curves. Every CSS curve is exact rather than approximated: their
//! coefficients are baked by the macro, because no built-in curve comes within
//! 0.28 of Tailwind's default `ease-in-out`.
//!
//! The whole thing is one [`Transition`] inside the [`TwStyle`] that variants
//! already emit, so the component tuple does not grow. In-flight state lives in
//! [`Tweens`], which arrives through `#[require]`.
//!
//! What travels is what the property list covers **and** what can be
//! interpolated: `transition-colors` moves every color slot;
//! `transition` also names opacity, shadows and transforms, none of which this
//! crate has slots for yet; `transition-all` adds border widths, corner radii
//! and outline metrics, which move the layout and so re-run Bevy's layout pass
//! on every frame of the tween. `transition-none` emits nothing.
//! `transition-transform` is a compile error until there are transform
//! utilities to transition.
//!
//! Four behaviours worth knowing before you meet them:
//!
//! - **Lengths in different units snap.** `Val` interpolates within one unit
//!   only, so `hover:rounded-[50%]` over `rounded-lg` jumps on the first frame
//!   rather than travelling. Bevy's own `TryStableInterpolate` documentation
//!   names snapping as the intended response.
//! - **Nothing travels on the frame an entity spawns**, matching CSS: a
//!   transition describes a change, and a first style is not one.
//! - **Reversing restarts the clock.** Leaving a hover 10% into a 200ms
//!   transition takes another 200ms to travel that 10% back. CSS shortens the
//!   reverse; this does not, yet.
//! - **A transition extends the ownership contract in time.** While a slot is
//!   travelling it is written every frame, so a write of your own into it is
//!   overwritten for the length of the transition rather than for one frame.
//!
//! # Animations
//!
//! `animate-spin`, `animate-ping`, `animate-pulse` and `animate-bounce` run
//! Tailwind's four built-in keyframe loops, at their own periods and curves:
//!
//! ```rust,no_run
//! # use bevy_tailwind::tailwind;
//! let _ = tailwind!("size-8 rounded-full border-2 border-sky-500 animate-spin");
//! let _ = tailwind!("size-3 rounded-full bg-sky-400 animate-ping");
//! ```
//!
//! They need no variant and nothing to react to -- a loop runs on its own clock
//! from the moment the entity appears -- but they ride in the same [`TwStyle`],
//! so the component tuple does not grow. `animate-none` emits nothing at all.
//! Per-entity state ([`AnimatePhase`], [`AnimateBase`]) arrives through
//! `#[require]`; `UiTransform`, which the spin, ping and bounce keyframes
//! write, comes from `Node`, which already requires it.
//!
//! Each animation starts when its entity does rather than at a shared epoch, so
//! spinners spawned a frame apart are a frame out of step, as in CSS.
//!
//! Three things to know:
//!
//! - **There is no opacity in Bevy 0.19.** No `Opacity` component, nothing on
//!   `Node`. So `animate-pulse` and `animate-ping` fade the *alpha of each
//!   paint component on the entity* -- background, border sides, text color,
//!   outline color. Unlike CSS `opacity`, that does not composite the subtree:
//!   a faded parent leaves its children at full strength. Fade the leaves.
//! - **`animate-*` beats `transition-*` on the same slot**, matching CSS, so an
//!   animation overwrites whatever a transition wrote that frame. What the
//!   animation does *not* touch still transitions normally: `animate-pulse`
//!   owns the alpha while `transition-colors` moves the hue underneath it.
//! - **An animation is a property of the entity, not of one of its states**, so
//!   `hover:animate-spin` is a compile error -- `animate-*` goes in the base
//!   classes. There is no way to spell a custom `@keyframes` either; a class
//!   string has nowhere to put one.
//!
//! # Scenes (`bsn!`)
//!
//! A `bsn!` block composes `Scene`s, and no Bevy component is one, so a bundle
//! cannot be dropped into a scene as it stands. The `bsn` Cargo feature -- off
//! by default, because it pulls in `bevy_scene` -- adds [`tw`], the adapter:
//!
//! ```rust,ignore
//! use bevy::prelude::*;
//! use bevy_tailwind::{tailwind, tw};
//!
//! let scene = bsn! {
//!     {tw(tailwind!("flex flex-col gap-4 p-6 bg-slate-800 hover:bg-slate-700"))}
//!     Children [
//!         (Text::new("Hello, Tailwind!") {tw(tailwind!("text-2xl font-bold text-white"))})
//!     ]
//! };
//! ```
//!
//! `tw` inserts its bundle whole, while the rest of `bsn!` patches components
//! field by field starting from their [`Default`] -- and the patches are applied
//! last. So a component named on both sides of one entity keeps only the `bsn!`
//! side, whatever the order in the block; give each component one owner.
//! Everything `tailwind!` does not emit -- `Name`, markers, `Button`, `on(..)`,
//! `Children` -- composes as usual. [`tw`]'s own documentation has the details.

// So that this crate's own tests and examples can compile macro output that
// names `::bevy_tailwind::*` -- inside `src/`, the crate is otherwise only
// reachable as `crate`. Doctests link by name and do not need it.
extern crate self as bevy_tailwind;

mod animate;
mod plugin;
#[cfg(feature = "bsn")]
mod scene;
mod slot;
mod state;
mod style;
mod tween;
mod write;

pub use animate::{Animate, AnimateBase, AnimatePhase, drive_animations, on_add_animate};
pub use bevy_tailwind_macros::tailwind;
pub use plugin::{TailwindPlugin, TailwindSystems, apply_tw_style, drive_transitions};
#[cfg(feature = "bsn")]
pub use scene::tw;
pub use slot::{PropMask, SLOT_COUNT, Set, Slot, SlotValue};
#[cfg(feature = "focus")]
pub use state::sync_focus;
pub use state::{TwState, VARIANT_COUNT, VariantIdx, sync_interaction};
pub use style::TwStyle;
pub use tween::{Easing, Transition, Tween, Tweens};
