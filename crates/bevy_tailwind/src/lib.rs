//! Write Bevy UI the way you write Tailwind.
//!
//! The [`tailwind!`] macro turns a Tailwind utility class string into a Bevy
//! component bundle at compile time — no runtime parsing, no stylesheet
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
//! 1. [`Node`](https://docs.rs/bevy/latest/bevy/ui/struct.Node.html) — layout
//!    (display, flex, grid, sizing, spacing, position, overflow, radius)
//! 2. `BackgroundColor` — from `bg-*`
//! 3. `BorderColor` — from `border-{color}`
//! 4. `ZIndex` — from `z-*`
//! 5. `TextFont` — from `text-{size}`, `font-{weight}`, `italic`
//! 6. `TextLayout` — from `text-left`/`text-center`/…
//! 7. `TextColor` — from `text-{color}`
//! 8. `Visibility` — from `visible`/`invisible`
//! 9. `BoxShadow` — from `shadow-*`
//! 10. `TextShadow` — from `text-shadow-*`
//! 11. `Outline` — from `outline-*`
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
//!   `p-px` = 1px.
//! - Fractions become percentages (`w-1/2` = 50%), `w-full` = 100%,
//!   `w-screen`/`h-screen` = 100vw/100vh.
//! - Arbitrary values work where you'd expect: `w-[32px]`, `h-[50%]`,
//!   `text-[18px]`, `bg-[#22ccff]`, `aspect-[21/9]`, `rounded-[3px]`.
//!   `rem` values are converted at 16px/rem for layout and kept as
//!   `FontSize::Rem` for text.
//! - Colors come from Bevy's built-in Tailwind palette
//!   (`bevy::color::palettes::tailwind`): `bg-slate-900`, `text-amber-300`,
//!   plus `white`, `black`, and `transparent`. Opacity modifiers are
//!   supported: `bg-black/50`. Every color expands to a `Color::Srgba`
//!   value — including `white`/`black`/`transparent`, which are *not*
//!   `Color::WHITE`/`BLACK`/`NONE` (those are `LinearRgba` constants, and a
//!   `Color` in one color space is never `==` to the same color in another).
//!
//! # Merging
//!
//! Classes merge last-one-wins per property, per side — `p-4 pl-2` pads
//! left by 8px and everything else by 16px, and `border-2 border-t-4`
//! thickens only the top edge, exactly like Tailwind.
//!
//! # Shadows
//!
//! `shadow-2xs` … `shadow-2xl` (and bare `shadow`, the v4 alias for
//! `shadow-sm`) expand to `BoxShadow`; `text-shadow-2xs` … `text-shadow-lg`
//! expand to `TextShadow`. Size and color are independent, like Tailwind's
//! own `--tw-shadow` / `--tw-shadow-color`, so `shadow-lg shadow-red-500/40`
//! and `shadow-red-500/40 shadow-lg` agree — and a color with no size emits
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
//! invisible rather than dropping it, as Bevy's own documentation asks —
//! repeatedly inserting and removing an `Outline` moves the entity between
//! archetype tables.
//!
//! # State variants
//!
//! The runtime half of `hover:` / `focus:` / `active:` lives in this crate:
//! [`TwStyle`] holds the style tables the macro bakes, [`TwState`] holds which
//! variants are live on an entity, and [`TailwindPlugin`] cascades one into the
//! other in `PostUpdate`. All of it is `&'static` data and one `Changed`-gated
//! system — nothing is parsed or allocated per frame.
//!
//! `tailwind!` does not emit [`TwStyle`] yet: a variant prefix in a class
//! string is still a compile error, so adding the plugin today changes nothing
//! about what your classes do.

// So that this crate's own tests and examples can compile macro output that
// names `::bevy_tailwind::*` — inside `src/`, the crate is otherwise only
// reachable as `crate`. Doctests link by name and do not need it.
extern crate self as bevy_tailwind;

mod plugin;
mod slot;
mod state;
mod style;
mod write;

pub use bevy_tailwind_macros::tailwind;
pub use plugin::{TailwindPlugin, TailwindSystems, apply_tw_style};
pub use slot::{PropMask, SLOT_COUNT, Set, Slot, SlotValue};
pub use state::{TwState, VARIANT_COUNT, VariantIdx, sync_interaction};
pub use style::TwStyle;
