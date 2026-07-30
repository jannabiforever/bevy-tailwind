# bevy_tailwind

Write [Bevy](https://bevy.org) UI the way you write [Tailwind](https://tailwindcss.com).

```rust
use bevy::prelude::*;
use bevy_tailwind::tailwind;

fn setup(mut commands: Commands) {
    commands
        .spawn(tailwind!("flex flex-col items-center justify-center w-full h-full gap-4"))
        .with_children(|parent| {
            parent
                .spawn(tailwind!("p-6 rounded-xl bg-slate-800 border border-slate-600"))
                .with_child((
                    Text::new("Hello, Tailwind!"),
                    tailwind!("text-2xl font-bold text-center text-white"),
                ));
        });
}
```

The `tailwind!` macro parses the class string **at compile time** and expands to a
plain Bevy component bundle — no runtime parsing and no stylesheet assets. The
example above expands to ordinary `Node`, `BackgroundColor`, `BorderColor`,
`TextFont`, `TextLayout`, and `TextColor` values, exactly as if you had written
them out by hand. State variants (`hover:`, `active:`) add one component of
`&'static` lookup tables and one change-gated system; everything else needs no
systems at all.

Misspell a class and your code doesn't compile:

```text
error: unknown Tailwind class `flex-box`; did you mean `flex-row`?
 --> src/main.rs:8:23
  |
8 |     let _ = tailwind!("flex flex-box gap-x-3");
  |                       ^^^^^^^^^^^^^^^^^^^^^^^
```

## Installation

Not yet on crates.io — use a git dependency:

```toml
[dependencies]
bevy = "0.19"
bevy_tailwind = { git = "https://github.com/jannabiforever/bevy-tailwind" }
```

`bevy_tailwind` is the only crate you depend on. The repository is a workspace,
and the `bevy_tailwind_macros` crate next to it holds the proc-macro
implementation — it is pulled in automatically and is not meant to be used
directly.

## What the macro emits

Only the components your classes imply, in a fixed order, as a tuple (or a single
component, or `()` for an empty string):

| # | Component | Set by |
|---|-----------|--------|
| 1 | `Node` | layout: display, flex, grid, sizing, spacing, position, overflow, border widths, radius |
| 2 | `BackgroundColor` | `bg-*` |
| 3 | `BorderColor` | `border-{color}`, per-side `border-t-{color}` … |
| 4 | `ZIndex` | `z-*` |
| 5 | `TextFont` | `text-{size}`, `font-{weight}`, `italic` |
| 6 | `TextLayout` | `text-left`, `text-center`, … |
| 7 | `TextColor` | `text-{color}` |
| 8 | `Visibility` | `visible`, `invisible` |
| 9 | `BoxShadow` | `shadow-*` |
| 10 | `TextShadow` | `text-shadow-*` |
| 11 | `Outline` | `outline-*` |
| 12 | `TwStyle` | `hover:*`, `active:*`, `focus*:*` — the baked state-variant tables |

The order is a stable part of the API — components added in future releases are
**appended**, never inserted — so destructuring the tuple by position keeps
working.

Classes merge **last-one-wins, per property, per side** — `p-4 pl-2` pads left by
8px and the rest by 16px; `border-2 border-t-4` thickens only the top edge.

## Supported utilities

### Layout

| Utility | Maps to |
|---------|---------|
| `flex` `grid` `block` `hidden` | `Node::display` |
| `relative` `absolute` | `Node::position_type` |
| `top-*` `right-*` `bottom-*` `left-*` `inset-*` `inset-x-*` `inset-y-*` | offsets (negatives like `-top-2` work) |
| `overflow-{visible,hidden,clip,scroll,auto}` (+ `-x-`/`-y-`) | `Node::overflow` |
| `aspect-square` `aspect-video` `aspect-auto` `aspect-16/9` `aspect-[1.85]` | `Node::aspect_ratio` |
| `z-10` `-z-10` `z-[42]` | `ZIndex` |
| `box-border` `box-content` | `Node::box_sizing` |
| `visible` `invisible` | `Visibility` |

### Flexbox

| Utility | Maps to |
|---------|---------|
| `flex-row` `flex-col` (+ `-reverse`) | `flex_direction` |
| `flex-wrap` `flex-nowrap` `flex-wrap-reverse` | `flex_wrap` |
| `flex-1` `flex-auto` `flex-initial` `flex-none` | grow/shrink/basis shorthands |
| `grow` `grow-0` `grow-[2.5]` `shrink` `shrink-0` | `flex_grow` / `flex_shrink` |
| `basis-*` | `flex_basis` |
| `justify-*` `items-*` `content-*` `self-*` | main/cross-axis alignment |
| `justify-items-*` `justify-self-*` `place-*` | grid alignment + shorthands |
| `gap-2` `gap-x-2` `gap-y-2` | `row_gap` / `column_gap` |

### Grid

| Utility | Maps to |
|---------|---------|
| `grid-cols-3` `grid-rows-2` `grid-cols-none` | `repeat(n, minmax(0, 1fr))` track lists |
| `col-span-2` `col-span-full` `col-start-1` `col-end-3` (same for `row-`) | `grid_column` / `grid_row` |
| `grid-flow-row` `grid-flow-col` (+ `-dense`) | `grid_auto_flow` |

### Spacing & sizing

| Utility | Maps to |
|---------|---------|
| `p-4` `px-2` `py-2` `pt-` `pr-` `pb-` `pl-` | padding |
| `m-4` `mx-auto` `-mt-2` … | margin (auto + negatives supported) |
| `w-*` `h-*` `size-*` | width / height |
| `min-w-*` `min-h-*` `max-w-*` `max-h-*` | min/max sizing |

### Borders & radius

| Utility | Maps to |
|---------|---------|
| `border` `border-2` `border-x-4` `border-t` … | border widths (literal pixels, like Tailwind) |
| `border-red-500` `border-t-red-500` … | `BorderColor`, per side |
| `rounded` `rounded-lg` `rounded-full` `rounded-tl-none` `rounded-[3px]` … | `Node::border_radius` |

### Typography & color

| Utility | Maps to |
|---------|---------|
| `text-xs` … `text-9xl`, `text-[18px]`, `text-[1.5rem]` | `TextFont::font_size` |
| `font-thin` … `font-black` | `TextFont::weight` (variable fonts) |
| `italic` `not-italic` | `TextFont::style` |
| `text-left` `text-center` `text-right` `text-justify` `text-start` `text-end` | `TextLayout::justify` |
| `text-white` `text-amber-300/80` | `TextColor` |
| `bg-slate-900` `bg-black/50` `bg-[#22ccff]` `bg-transparent` | `BackgroundColor` |

### Shadows

| Utility | Maps to |
|---------|---------|
| `shadow-2xs` `shadow-xs` `shadow-sm` `shadow-md` `shadow-lg` `shadow-xl` `shadow-2xl` | `BoxShadow` — the Tailwind v4 scale, layer for layer |
| `shadow` | the same as `shadow-sm` (it is a deprecated v4 alias) |
| `shadow-none` | an empty `BoxShadow` — a real value that draws nothing |
| `shadow-red-500` `shadow-black/25` `shadow-[#22ccff]` | recolors the layers |
| `shadow-lg/25` | overrides every layer's alpha |
| `text-shadow-2xs` `text-shadow-xs` `text-shadow-sm` `text-shadow-md` `text-shadow-lg` | `TextShadow` |
| `text-shadow-none` `text-shadow-{color}` `text-shadow-md/40` | as above; `none` emits no component |

Size and color are **independent slots**, exactly like Tailwind's own
`--tw-shadow` / `--tw-shadow-color`, so `shadow-lg shadow-red-500` and
`shadow-red-500 shadow-lg` mean the same thing. Alpha resolves in the order
color modifier (`shadow-red-500/40`) → size modifier (`shadow-lg/25`) → the
scale's own alpha. As upstream, **a color with no size emits nothing** — a
lone `shadow-red-500` produces no `box-shadow` declaration in CSS either.

Bevy renders shadows only with the **`bevy_ui_render`** feature. It is part of
bevy's defaults (`ui` → `ui_bevy_render` → `bevy_ui_render`), so a plain
`bevy = "0.19"` needs nothing; on `default-features = false` the components
still compile and simply draw nothing.

Two fidelity caveats, both inherent to Bevy 0.19 rather than to this crate:

- **Spread is proportional, not uniform.** Bevy widens a shadow by the spread
  and then scales its height by the same *ratio*, where CSS adds the spread to
  each side. The two agree exactly on square nodes and diverge as a node gets
  wider — with Tailwind's small negative spreads the difference is a few
  pixels, smeared under the blur.
- **`text-shadow-sm`/`-md`/`-lg` are lossy.** `TextShadow` is one unblurred
  layer, so Tailwind's three blurred layers are collapsed into the
  largest-offset one with their alphas composited. `text-shadow-2xs` is exact
  and `text-shadow-xs` is near-exact; the composited alphas of the rest are a
  perceptual calibration, kept as named constants in
  `crates/bevy_tailwind_macros/src/shadow.rs`.

Rejected at compile time, with the reason: `shadow-inner` and `inset-shadow-*`
(`ShadowStyle` has no inset flag), `drop-shadow-*` (Bevy UI has no filter
pipeline), `ring-*` and `inset-ring-*` (CSS builds rings out of box shadows —
use `outline-*` below), `shadow-current` / `shadow-inherit`.

### Outlines

| Utility | Maps to |
|---------|---------|
| `outline` `outline-0` `outline-2` `outline-[3px]` | `Outline::width` — literal pixels, like border widths |
| `outline-sky-500` `outline-white/50` `outline-[#22ccff]` | `Outline::color` |
| `outline-offset-2` `-outline-offset-2` `outline-offset-[0.5rem]` | `Outline::offset` (negative offsets tuck the ring inside the edge) |
| `outline-none` | a zero-width transparent outline |
| `outline-hidden` | a 2px transparent outline, offset 2px |

Width, offset and color are three independent slots, so naming any one of them
emits the component with the other two at `Outline`'s own defaults: 1px wide,
no offset, white. Outlines do not take up space in the layout, and `Node` does
not imply one — an `outline-*` class is the only thing that adds it.

Neither `outline-none` nor `outline-hidden` removes the component: Bevy's
`Outline` documentation asks callers to hide an outline by setting its color,
because inserting and removing the component moves the entity between
archetype tables. `outline-{solid,dashed,dotted,double}` are rejected at
compile time — Bevy's `Outline` has no style field, so every outline is solid.

### State variants

| Variant | Fires when |
|---------|------------|
| `hover:` | the pointer is over the node (`Interaction::Hovered`) |
| `active:` | the node is being pressed (`Interaction::Pressed`) |
| `focus:` `focus-visible:` `focus-within:` | **parses today, fires in a later release** — the state bits and table slots exist, but nothing writes them yet |

```rust
use bevy::prelude::*;
use bevy_tailwind::{TailwindPlugin, tailwind};

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, TailwindPlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn(tailwind!(
        "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 active:bg-slate-900"
    ));
}
```

A class string that uses a variant emits one extra component, `TwStyle`, holding
`&'static` tables of what each state sets. `TailwindPlugin` cascades those into
the real components in `PostUpdate`. The data lives in `.rodata`, the driver
components (`Interaction`, `TwState`) arrive through `#[require]`, and the apply
system is gated on `Changed` — so idle entities cost nothing and entities with no
variant class are never queried at all.

**Add `TailwindPlugin`, or nothing happens.** Without it a variant class still
compiles and still spawns its base style; the variants simply never fire.

The `hover:`/`active:` driver is `bevy_ui::Interaction`, which `bevy_ui`
registers unconditionally — no `bevy_picking`, no `bevy_ui_widgets`, no extra
Cargo features. It does need a camera rendering to a `Window`; headless apps and
render-to-texture UI get no pointer state.

#### What can vary

| Utility | Slot |
|---------|------|
| `hover:bg-*` | `BackgroundColor` |
| `hover:border-{color}`, `hover:border-t-{color}`, … | `BorderColor`, per side |
| `hover:border-2`, `hover:border-t-4`, … | `Node::border`, per side |
| `hover:rounded-lg`, `hover:rounded-tl-[3px]`, … | `Node::border_radius`, per corner |
| `hover:text-{color}` | `TextColor` |
| `hover:z-50` | `ZIndex` |
| `hover:outline-2` `hover:outline-offset-2` `hover:outline-sky-500` | `Outline` |

Everything else is a compile error that names the reason rather than just
refusing: `hover:text-center` (`TextLayout` has no `PartialEq`, so a write
cannot be checked against what is already there), `hover:text-xl` /
`hover:font-bold` (a changed `TextFont` makes Bevy re-shape and re-atlas the
text), `hover:grid-cols-3` (grid track lists are `Vec`s and cannot be baked into
a `'static` table), `hover:shadow-lg` (`BoxShadow` owns a `Vec`, so writing it
allocates), and layout utilities like `hover:w-64` (v1 variants are paint-only,
so a state change never triggers a layout pass). Stacked variants
(`hover:focus:`), `group-*:` / `peer-*:`, arbitrary `[&:hover]:` selectors and
breakpoints (`md:`) are rejected the same way.

#### Variants own the slots they name

This is the one contract worth internalising. While `TwStyle` is present, the
slots your classes name belong to `bevy_tailwind`: a write of your own into one
of them survives until the next state change and is then overwritten by the
cascade. Slots no class names are never touched, so drive game-logic colors from
an entity — or a component — that carries no variant for them.

That is inherent to any revert scheme, not an implementation shortcut: reverting
means writing the base value back, and the base value is what the class string
said.

#### Divergences from CSS, all deliberate

- **Touch counts as hover.** Tailwind v4 wraps `hover:` in
  `@media (hover: hover)` precisely so it never fires on touch devices. Bevy
  feeds touch positions through the same cursor path, so a tap reads as hover
  *and* press.
- **Overlapping siblings both hover.** `Node` requires `FocusPolicy::Pass`, and
  Bevy's hit walk only stops at `FocusPolicy::Block` — so every node under the
  cursor hovers. For *nesting* that matches CSS; for two absolutely positioned
  overlapping siblings it does not. Note the flip side: `bevy_ui::widget::Button`
  requires `FocusPolicy::Block`, so `hover:` on a `Button`'s **ancestor**
  silently stops working.
- **Drag-off stays pressed.** Bevy has no "pressed but not hovered" state, so
  `Interaction::Pressed` lights both `hover:` and `active:`, and dragging off a
  pressed node keeps both. Right-click never presses.
- **`hover:text-*` does not inherit.** Bevy has no `TextColor` propagation, so a
  hovered container does not tint its child text. Put `hover:text-white` on the
  `Text` entity itself — it is a UI node with its own `Interaction`.
- **`active:` beats `hover:`**, which beats `focus:`… in Tailwind's own variant
  registration order (`focus-within < hover < focus < focus-visible < active`).
  Two variants that are live at once on *different* slots both apply, and
  switching one off reverts only the slots it named.

#### Testing variants

`Interaction` is written by `bevy_ui` from real pointer input, which a headless
test does not have. Drive it by hand instead — that is exactly how this crate's
own tests work:

```rust
use bevy::color::palettes::tailwind as palette;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::prelude::*;
use bevy_tailwind::{apply_tw_style, sync_interaction, tailwind};

#[test]
fn the_button_lights_up() {
    let mut world = World::new();
    let mut schedule = Schedule::default();
    schedule.add_systems((sync_interaction, apply_tw_style).chain());

    let entity = world.spawn(tailwind!("bg-slate-800 hover:bg-slate-700")).id();
    *world.entity_mut(entity).get_mut::<Interaction>().unwrap() = Interaction::Hovered;
    schedule.run(&mut world);

    assert_eq!(
        world.get::<BackgroundColor>(entity).unwrap().0,
        Color::Srgba(palette::SLATE_700),
    );
}
```

`TwStyle` supplies `Interaction` and `TwState` through `#[require]`, so the
spawn above is all the setup there is.

## Values

- **Spacing scale** is Tailwind's: one unit = 4px (`p-4` = 16px), `p-px` = 1px,
  and any number works (`gap-3.5` = 14px).
- **Fractions** become percentages: `w-1/2` = 50%, `basis-2/3` ≈ 66.7%.
- **Keywords**: `w-full` = 100%, `w-screen` = 100vw, `h-screen` = 100vh, `m-auto`.
- **Arbitrary values**: `w-[32px]`, `h-[50%]`, `top-[3vh]`, `rounded-[3px]`,
  `text-[18px]`, `aspect-[21/9]`, `bg-[#ff8800]`. `rem` converts at 16px/rem for
  layout and stays `FontSize::Rem` for text.
- **Colors** use Bevy's built-in Tailwind palette
  (`bevy::color::palettes::tailwind`) — all 22 families, shades 50–950 — plus
  `white`, `black`, `transparent`, and hex. Opacity modifiers: `bg-black/50`,
  `text-white/[0.35]`. Every color expands to a `Color::Srgba` value, so
  colors from different classes compare and blend consistently. In particular
  `text-white` is `Color::Srgba(Srgba::WHITE)`, not `Color::WHITE` — the
  latter is a `LinearRgba` constant, and `Color`'s `PartialEq` is per color
  space.

## Not supported (yet)

- `focus:`, `focus-visible:` and `focus-within:` compile and reserve their place
  in the cascade, but nothing sets their state yet — they land in a later
  release, together with the `bevy_input_focus` mirror that feeds them.
- Variants on anything outside the paint-and-edge slot set above — see
  [State variants](#state-variants) for the list and the reason for each.
- Stacked variants (`hover:focus:`), `group-*:` / `peer-*:`, arbitrary variants
  (`[&:hover]:`) and responsive breakpoints (`md:`).
- Gradients, transitions, and animations.
- Arbitrary shadows (`shadow-[0_2px_4px_rgba(0,0,0,0.3)]`) — the scale only.
- Font families (`font-sans`) — fonts are assets in Bevy.
- `w-min`/`w-max`/`w-fit` — Bevy's `Val` has no content-based sizing.

## Compatibility

| bevy_tailwind | bevy |
|---------------|------|
| 0.2 | 0.19 |
| 0.1 | 0.19 |

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
