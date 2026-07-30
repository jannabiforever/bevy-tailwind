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
plain Bevy component bundle — no runtime parsing, no stylesheet assets, no systems.
The example above expands to ordinary `Node`, `BackgroundColor`, `BorderColor`,
`TextFont`, `TextLayout`, and `TextColor` values, exactly as if you had written
them out by hand.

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

- State variants (`hover:`, `focus:`) and responsive breakpoints (`md:`) — these
  need runtime systems, which this crate deliberately avoids for now.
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
