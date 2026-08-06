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
plain Bevy component bundle -- no runtime parsing and no stylesheet assets. The
example above expands to ordinary `Node`, `BackgroundColor`, `BorderColor`,
`TextFont`, `TextLayout`, and `TextColor` values, exactly as if you had written
them out by hand. State variants (`hover:`, `active:`, `focus:`,
`focus-visible:`, `focus-within:`), transitions (`transition-*`) and animations
(`animate-*`) add one component of `&'static` lookup tables and a short
`PostUpdate` chain; everything else needs no systems at all.

Misspell a class and your code doesn't compile:

```text
error: unknown Tailwind class `flex-box`; did you mean `flex-row`?
 --> src/main.rs:8:23
  |
8 |     let _ = tailwind!("flex flex-box gap-x-3");
  |                       ^^^^^^^^^^^^^^^^^^^^^^^
```

## Installation

Not yet on crates.io -- use a git dependency:

```toml
[dependencies]
bevy = "0.19"
bevy_tailwind = { git = "https://github.com/jannabiforever/bevy-tailwind" }
```

`bevy_tailwind` is the only crate you depend on. The repository is a workspace,
and the `bevy_tailwind_macros` crate next to it holds the proc-macro
implementation -- it is pulled in automatically and is not meant to be used
directly.

## What the macro emits

Only the components your classes imply, in a fixed order, as a tuple (or a single
component, or `()` for an empty string):

| # | Component | Set by |
|---|-----------|--------|
| 1 | `Node` | layout: display, flex, grid, sizing, spacing, position, overflow, border widths, radius |
| 2 | `BackgroundColor` | `bg-*` |
| 3 | `BorderColor` | `border-{color}`, per-side `border-t-{color}` ... |
| 4 | `ZIndex` | `z-*` |
| 5 | `TextFont` | `text-{size}`, `font-{weight}`, `italic` |
| 6 | `TextLayout` | `text-left`, `text-center`, ... |
| 7 | `TextColor` | `text-{color}` |
| 8 | `Visibility` | `visible`, `invisible` |
| 9 | `BoxShadow` | `shadow-*` |
| 10 | `TextShadow` | `text-shadow-*` |
| 11 | `Outline` | `outline-*` |
| 12 | `TwStyle` | `hover:*`, `active:*`, `focus*:*`, `transition-*`, `animate-*` -- the baked state-variant tables, transition timing and keyframe loop |

The order is a stable part of the API -- components added in future releases are
**appended**, never inserted -- so destructuring the tuple by position keeps
working.

Classes merge **last-one-wins, per property, per side** -- `p-4 pl-2` pads left by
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
| `m-4` `mx-auto` `-mt-2` ... | margin (auto + negatives supported) |
| `w-*` `h-*` `size-*` | width / height |
| `min-w-*` `min-h-*` `max-w-*` `max-h-*` | min/max sizing |

### Borders & radius

| Utility | Maps to |
|---------|---------|
| `border` `border-2` `border-x-4` `border-t` ... | border widths (literal pixels, like Tailwind) |
| `border-red-500` `border-t-red-500` ... | `BorderColor`, per side |
| `rounded` `rounded-lg` `rounded-full` `rounded-tl-none` `rounded-[3px]` ... | `Node::border_radius` |

### Typography & color

| Utility | Maps to |
|---------|---------|
| `text-xs` ... `text-9xl`, `text-[18px]`, `text-[1.5rem]` | `TextFont::font_size` |
| `font-thin` ... `font-black` | `TextFont::weight` (variable fonts) |
| `italic` `not-italic` | `TextFont::style` |
| `text-left` `text-center` `text-right` `text-justify` `text-start` `text-end` | `TextLayout::justify` |
| `text-white` `text-amber-300/80` | `TextColor` |
| `bg-slate-900` `bg-black/50` `bg-[#22ccff]` `bg-transparent` | `BackgroundColor` |

### Shadows

| Utility | Maps to |
|---------|---------|
| `shadow-2xs` `shadow-xs` `shadow-sm` `shadow-md` `shadow-lg` `shadow-xl` `shadow-2xl` | `BoxShadow` -- the Tailwind v4 scale, layer for layer |
| `shadow` | the same as `shadow-sm` (it is a deprecated v4 alias) |
| `shadow-none` | an empty `BoxShadow` -- a real value that draws nothing |
| `shadow-red-500` `shadow-black/25` `shadow-[#22ccff]` | recolors the layers |
| `shadow-lg/25` | overrides every layer's alpha |
| `text-shadow-2xs` `text-shadow-xs` `text-shadow-sm` `text-shadow-md` `text-shadow-lg` | `TextShadow` |
| `text-shadow-none` `text-shadow-{color}` `text-shadow-md/40` | as above; `none` emits no component |

Size and color are **independent slots**, exactly like Tailwind's own
`--tw-shadow` / `--tw-shadow-color`, so `shadow-lg shadow-red-500` and
`shadow-red-500 shadow-lg` mean the same thing. Alpha resolves in the order
color modifier (`shadow-red-500/40`) -> size modifier (`shadow-lg/25`) -> the
scale's own alpha. As upstream, **a color with no size emits nothing** -- a
lone `shadow-red-500` produces no `box-shadow` declaration in CSS either.

Bevy renders shadows only with the **`bevy_ui_render`** feature. It is part of
bevy's defaults (`ui` -> `ui_bevy_render` -> `bevy_ui_render`), so a plain
`bevy = "0.19"` needs nothing; on `default-features = false` the components
still compile and simply draw nothing.

Two fidelity caveats, both inherent to Bevy 0.19 rather than to this crate:

- **Spread is proportional, not uniform.** Bevy widens a shadow by the spread
  and then scales its height by the same *ratio*, where CSS adds the spread to
  each side. The two agree exactly on square nodes and diverge as a node gets
  wider -- with Tailwind's small negative spreads the difference is a few
  pixels, smeared under the blur.
- **`text-shadow-sm`/`-md`/`-lg` are lossy.** `TextShadow` is one unblurred
  layer, so Tailwind's three blurred layers are collapsed into the
  largest-offset one with their alphas composited. `text-shadow-2xs` is exact
  and `text-shadow-xs` is near-exact; the composited alphas of the rest are a
  perceptual calibration, kept as named constants in
  `crates/bevy_tailwind_macros/src/shadow.rs`.

Rejected at compile time, with the reason: `shadow-inner` and `inset-shadow-*`
(`ShadowStyle` has no inset flag), `drop-shadow-*` (Bevy UI has no filter
pipeline), `ring-*` and `inset-ring-*` (CSS builds rings out of box shadows --
use `outline-*` below), `shadow-current` / `shadow-inherit`.

### Outlines

| Utility | Maps to |
|---------|---------|
| `outline` `outline-0` `outline-2` `outline-[3px]` | `Outline::width` -- literal pixels, like border widths |
| `outline-sky-500` `outline-white/50` `outline-[#22ccff]` | `Outline::color` |
| `outline-offset-2` `-outline-offset-2` `outline-offset-[0.5rem]` | `Outline::offset` (negative offsets tuck the ring inside the edge) |
| `outline-none` | a zero-width transparent outline |
| `outline-hidden` | a 2px transparent outline, offset 2px |

Width, offset and color are three independent slots, so naming any one of them
emits the component with the other two at `Outline`'s own defaults: 1px wide,
no offset, white. Outlines do not take up space in the layout, and `Node` does
not imply one -- an `outline-*` class is the only thing that adds it.

Neither `outline-none` nor `outline-hidden` removes the component: Bevy's
`Outline` documentation asks callers to hide an outline by setting its color,
because inserting and removing the component moves the entity between
archetype tables. `outline-{solid,dashed,dotted,double}` are rejected at
compile time -- Bevy's `Outline` has no style field, so every outline is solid.

### State variants

| Variant | Fires when |
|---------|------------|
| `hover:` | the pointer is over the node (`Interaction::Hovered`) |
| `active:` | the node is being pressed (`Interaction::Pressed`) |
| `focus:` | the node holds input focus (`InputFocus == entity`) |
| `focus-visible:` | that **and** `InputFocusVisible` -- keyboard focus, not a mouse click |
| `focus-within:` | the node *or* one of its descendants holds input focus |

The focus three need wiring you have to add yourself -- see
[Making focus work](#making-focus-work), and read it before concluding they are
broken.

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
system is gated on `Changed` -- so idle entities cost nothing and entities with no
variant class are never queried at all.

**Add `TailwindPlugin`, or nothing happens.** Without it a variant class still
compiles and still spawns its base style; the variants simply never fire.

The `hover:`/`active:` driver is `bevy_ui::Interaction`, which `bevy_ui`
registers unconditionally -- no `bevy_picking`, no `bevy_ui_widgets`, no extra
Cargo features. It does need a camera rendering to a `Window`; headless apps and
render-to-texture UI get no pointer state.

The focus three are driven by a second mirror that reads `bevy_input_focus`'s
two resources. It is the only feature-gated code in the crate; see
[Making focus work](#making-focus-work).

#### What can vary

| Utility | Slot |
|---------|------|
| `hover:bg-*` | `BackgroundColor` |
| `hover:border-{color}`, `hover:border-t-{color}`, ... | `BorderColor`, per side |
| `hover:border-2`, `hover:border-t-4`, ... | `Node::border`, per side |
| `hover:rounded-lg`, `hover:rounded-tl-[3px]`, ... | `Node::border_radius`, per corner |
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
so a state change never triggers a layout pass). `hover:transition-colors` and
`hover:animate-spin` are rejected for a different reason: both describe the
entity rather than one of its states. Stacked variants (`hover:focus:`),
`group-*:` / `peer-*:`, arbitrary `[&:hover]:` selectors and breakpoints (`md:`)
are rejected the same way.

One wrinkle worth knowing: the cascade **writes** components, it never inserts
them, so a variant can only move a component the entity already has. That is
free for everything except `Outline` -- `Node` requires `BackgroundColor`,
`BorderColor` and `ZIndex`, the border widths and radii are `Node` fields, and
`Text` requires `TextColor`, but nothing in Bevy requires `Outline`. So when
your variants name an outline and your base classes do not, the macro adds an
invisible one (zero width, transparent) to the emitted tuple for you. Without
that, `focus-visible:outline-2` would compile and then paint nothing.

#### Making focus work

**Nothing in Bevy 0.19 focuses a UI node on its own.** `hover:` and `active:`
work as soon as you add `TailwindPlugin`. `focus:` does not -- write
`tailwind!("focus:bg-sky-900")`, add nothing else, and you will see absolutely
nothing happen, with no error. This is Bevy's shape, not this crate's, and there
are three tiers of wiring:

**Tier 1 -- `AutoFocus`, zero config.** It is a component hook, so it fires at
spawn regardless of plugins and needs no `TabIndex`. Good for a dialog's first
field, and the fastest way to see `focus:` actually work:

```rust
use bevy::input_focus::AutoFocus;

commands.spawn((tailwind!("bg-slate-800 focus:bg-sky-900"), AutoFocus));
```

**Tier 2 -- real keyboard and click focus.** Three things, all required:

```rust
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex, TabNavigationPlugin};

// TabNavigationPlugin is NOT in DefaultPlugins. Every bevy UI example adds it
// by hand, and so must you.
App::new().add_plugins((DefaultPlugins, TailwindPlugin, TabNavigationPlugin));

// TabIndex is the SOLE gate on becoming focused — for tab *and* for click.
// Nothing in bevy_ui, bevy_ui_widgets or bevy_a11y ever inserts it, not even
// on Button. A TabIndex with no TabGroup ancestor errors out with NoTabGroups.
commands
    .spawn((tailwind!("flex flex-col gap-2"), TabGroup::new(0)))
    .with_children(|parent| {
        parent.spawn((
            tailwind!(
                "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 \
                 focus-visible:outline-2 focus-visible:outline-offset-2 \
                 focus-visible:outline-sky-500"
            ),
            TabIndex(0),
        ));
    });
```

Click-to-focus additionally needs Bevy's `bevy_picking` feature: the observer
that does it is `#[cfg(feature = "bevy_picking")]`, so with picking off
`TabNavigationPlugin` still builds and clicks still never focus.

`bevy_tailwind` deliberately does **not** insert `TabIndex` for you. It is an
accessibility declaration carrying a tab-order number, not a style; putting one
on every node with a `focus:` class would make every styled `div` tabbable and
quietly wreck the tab order of the whole app.

**Tier 3 -- drive it yourself.** `InputFocus` is a plain resource:

```rust
fn focus_the_thing(entity: Entity, mut focus: ResMut<InputFocus>) {
    focus.set(entity, FocusCause::Navigated);
}
```

##### `focus-visible:` is narrower than `focus:`

`focus-visible:` is `focus:` **and** `InputFocusVisible`, exactly as
`bevy_input_focus` defines it. Only two things in Bevy ever set that flag:

| What the user does | `InputFocus` | `InputFocusVisible` | Needs |
|--------------------|--------------|---------------------|-------|
| Tab / Shift+Tab | moves | **true** | `TabNavigationPlugin` + `TabIndex` + `TabGroup` |
| Primary click | nearest `TabIndex` ancestor | **false** | the above + `bevy_picking` |
| Spawn with `AutoFocus` | that entity | unchanged | nothing |
| Gamepad / directional nav | moves | **never touched** | `DirectionalNavigationPlugin` |
| App startup | the primary window | `false` | `InputFocusPlugin` |

So a click gives you `focus:` without a ring -- which is the whole point of
`:focus-visible` in CSS -- and **gamepad navigation gives you `focus:` but never
`focus-visible:`**. If you are building a console-style UI, set
`InputFocusVisible(true)` once at startup, which is what Bevy's own
documentation for the resource recommends.

##### The `focus` Cargo feature

| Feature | Default | Enables | Why you might turn it off |
|---------|---------|---------|---------------------------|
| `focus` | **on** | `bevy/bevy_input_focus` and the mirror system | you never use `focus*:` and want a smaller dependency graph |

Only the mirror is gated. The state bits, the table slots and everything the
macro emits are feature-independent, so `focus:` classes compile either way and
a class string written against one build keeps working against the other:

```toml
bevy_tailwind = { version = "0.2", default-features = false }
```

If you use `bevy`'s default features you already have `bevy_input_focus`, via
`ui` -> `ui_api`. Only `default-features = false` users need to check: `bevy_ui`
alone does **not** imply it, even though the `bevy_ui` crate depends on the
`bevy_input_focus` crate -- the `bevy` facade only re-exports `bevy::input_focus`
behind the feature.

##### Focus caveats

- **At most one entity is focused, ever.** `InputFocus` is a global resource
  holding one `Option<Entity>`, not a per-entity marker.
- **Focus starts on the window.** `set_initial_focus` parks it on the primary
  window at `PostStartup`, so `InputFocus::get()` is `Some(window)` rather than
  `None`. Harmless -- the window carries no style -- but confusing when debugging.
- **A despawned focused entity leaves a dangling id** until the next input event
  clears it. The mirror handles it; a `dbg!` on `InputFocus` will not look like
  it.
- **`focus-within:` is computed on focus changes only.** An entity spawned into
  (or reparented under) an already-focused subtree does not pick up its
  `focus-within:` bit until focus next moves. That is the price of a mirror that
  costs one ancestor walk instead of a scan over every styled entity.

##### Testing focus headlessly

Same shape as the `Interaction` recipe below -- insert the two resources and move
focus by hand, with `sync_focus` added to the schedule:

```rust
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy_tailwind::{apply_tw_style, sync_focus, sync_interaction};

let mut world = World::new();
world.init_resource::<InputFocus>();
world.init_resource::<InputFocusVisible>();

let mut schedule = Schedule::default();
schedule.add_systems(((sync_interaction, sync_focus), apply_tw_style).chain());

let entity = world.spawn(tailwind!("bg-slate-800 focus:bg-sky-900")).id();
world.resource_mut::<InputFocus>().set(entity, FocusCause::Navigated);
schedule.run(&mut world);
```

#### Variants own the slots they name

This is the one contract worth internalising. While `TwStyle` is present, the
slots your classes name belong to `bevy_tailwind`: a write of your own into one
of them survives until the next state change and is then overwritten by the
cascade. Slots no class names are never touched, so drive game-logic colors from
an entity -- or a component -- that carries no variant for them.

That is inherent to any revert scheme, not an implementation shortcut: reverting
means writing the base value back, and the base value is what the class string
said.

#### Divergences from CSS, all deliberate

- **Touch counts as hover.** Tailwind v4 wraps `hover:` in
  `@media (hover: hover)` precisely so it never fires on touch devices. Bevy
  feeds touch positions through the same cursor path, so a tap reads as hover
  *and* press.
- **Overlapping siblings both hover.** `Node` requires `FocusPolicy::Pass`, and
  Bevy's hit walk only stops at `FocusPolicy::Block` -- so every node under the
  cursor hovers. For *nesting* that matches CSS; for two absolutely positioned
  overlapping siblings it does not. Note the flip side: `bevy_ui::widget::Button`
  requires `FocusPolicy::Block`, so `hover:` on a `Button`'s **ancestor**
  silently stops working.
- **Drag-off stays pressed.** Bevy has no "pressed but not hovered" state, so
  `Interaction::Pressed` lights both `hover:` and `active:`, and dragging off a
  pressed node keeps both. Right-click never presses.
- **`hover:text-*` does not inherit.** Bevy has no `TextColor` propagation, so a
  hovered container does not tint its child text. Put `hover:text-white` on the
  `Text` entity itself -- it is a UI node with its own `Interaction`.
- **Priority is Tailwind's own variant registration order**, lowest first:
  `focus-within: < hover: < focus: < focus-visible: < active:`. So `focus:`
  outranks `hover:` on a slot they both name, and `active:` outranks everything.
  Two variants live at once on *different* slots both apply, and switching one
  off reverts only the slots it named -- a keyboard-focused button that is also
  hovered keeps its focus ring *and* takes the hover tint.
- **`focus-visible:` layers on `focus:`, it does not replace it.** It is a
  strict subset (focused *and* the flag), matching CSS, so
  `focus:bg-sky-900 focus-visible:outline-2` under keyboard focus gives you both
  the background and the ring.

#### Testing variants

`Interaction` is written by `bevy_ui` from real pointer input, which a headless
test does not have. Drive it by hand instead -- that is exactly how this crate's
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

### Transitions

| Utility | Means |
|---------|-------|
| `transition-colors` | background, border, text and outline **colors** travel -- the v1 property list |
| `transition` | colors, opacity, shadows and transforms; of those, only colors have slots today |
| `transition-all` | the above **plus** border widths, corner radii and outline metrics |
| `transition-opacity` `transition-shadow` | parse and cover nothing yet (no opacity concept in Bevy; shadow stacks own a `Vec`) |
| `transition-none` | emits no transition at all -- every change is a write |
| `duration-200` `duration-[0.25s]` `duration-initial` | how long the travel takes; bare values are milliseconds |
| `delay-75` `delay-[80ms]` | how long the old value is held first |
| `ease-linear` `ease-in` `ease-out` `ease-in-out` `ease-initial` | Tailwind's curves, exactly |
| `ease-[cubic-bezier(0.68,-0.55,0.27,1.55)]` | any CSS cubic-bezier |
| `ease-[bevy:BackOut]` | *extension* -- any fieldless `bevy::math::curve::EaseFunction` variant |

```rust
use bevy_tailwind::tailwind;

let _ = tailwind!(
    "px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-600 \
     transition-colors duration-200 ease-out"
);
```

Naming any one of the four sets all four: the unnamed ones come from Tailwind's
defaults, 150ms and `ease-in-out` (or the `--default-transition-duration` /
`--default-transition-timing-function` theme tokens -- see
[Theme tokens](#theme-tokens)). Naming *only* the timing is a compile error,
because `duration-200` with no `transition-*` sets a duration on a property list
of `none` -- legal upstream, and completely inert. Add `transition-colors`, or
`transition-none` if you meant it.

There is no fixed duration scale: Tailwind v4 takes any positive integer of
milliseconds, and the numbers its editor plugin suggests are only suggestions.

The curves are **exact**, not approximated. Bevy ships 39 easing functions and
none of them is a cubic-bezier; the closest one to Tailwind's default
`ease-in-out` is off by 0.28 of the value range, which reads as a different
animation. So the macro precomputes the bezier's polynomial coefficients -- a
`CubicSegment`'s `coeff` field is public -- and the expansion is a constant. A
test checks those coefficients against Bevy's own `new_bezier_easing`, bit for
bit.

Everything rides in the `TwStyle` that variants already emit, so transitions add
no component to the tuple. In-flight tween state arrives through `#[require]`.

#### What travels, and what does not

A slot travels when the property list covers its group **and** its value can be
interpolated. Two cannot: `BoxShadow` holds a layer stack with no meaningful
midpoint and an allocating write, and `ZIndex` is a discrete integer whose
interpolation would re-sort the UI every frame for no visible gain.

`transition-transform` is a compile error rather than a silent no-op: it needs
`scale-*` / `rotate-*` / `translate-*` utilities, which this crate does not have
yet. `transition-discrete` and `transition-normal` are rejected too -- CSS's
`transition-behavior` is about interpolating discrete properties, which has no
Bevy equivalent.

Prefer `transition-colors` to `transition-all`. Colors live in paint components
that layout never reads, so a color tween costs one guarded write per frame.
`transition-all` reaches border widths and corner radii, which live in `Node` --
and Bevy re-uploads a changed `Node` to Taffy, so a 300ms width tween re-runs
layout for that subtree on every one of its ~18 frames.

#### Behaviours worth knowing before you meet them

- **Lengths in different units snap.** `Val` interpolates within one unit only,
  so `rounded-lg hover:rounded-[50%]` jumps on the first frame instead of
  travelling. That is Bevy's `TryStableInterpolate` contract, and its own
  documentation names snapping as the intended response -- a `Px`-to-`Percent`
  midpoint does not exist without a layout pass.
- **Fading in from nothing keeps its hue.** Every paint slot reverts to
  transparent, so `hover:bg-red-500` with no background of its own starts from
  `transparent`. Interpolating that channel-wise would fade through *black* and
  put a grey smudge halfway. As CSS does, the transparent end takes the other
  end's color and only the alpha travels.
- **Nothing travels on the frame an entity spawns.** A transition describes how
  a value *changes*, and an entity's first style is not a change. Same rule as
  CSS, and without it every styled node would fade in from Bevy's component
  defaults.
- **Reversing restarts the clock.** Leaving a hover 10% into a 200ms transition
  takes another 200ms to travel that 10% back -- it starts from the color on
  screen, so there is no jump, but CSS's shortened reverse is not implemented.
- **Ownership now lasts the length of the transition.** A travelling slot is
  written every frame, so a write of your own into it is overwritten for the
  whole duration rather than until the next state change.
- **No per-property lists.** One duration, one delay and one curve per entity,
  which is all Tailwind exposes too.

Transitions are per-entity, so `hover:transition-colors` is a compile error:
`transition-*`, `duration-*`, `delay-*` and `ease-*` go in the base classes.

Testing one headlessly needs a `Time` to advance -- `world.init_resource::<Time>()`
then `time.advance_by(..)` between `schedule.run(..)` calls, with
`drive_transitions` chained after `apply_tw_style`. `tests/transitions.rs` is
written that way throughout.

### Animations

| Utility | Means |
|---------|-------|
| `animate-spin` | one clockwise turn a second, linear -- `UiTransform::rotation` |
| `animate-ping` | scale to 2× while fading out over three quarters of a second, then hold |
| `animate-pulse` | fade to half opacity and back, over two seconds |
| `animate-bounce` | hop up by a quarter of the node's own height and fall back, once a second |
| `animate-none` | emits nothing |

```rust
use bevy_tailwind::tailwind;

let _ = tailwind!("size-8 rounded-full border-2 border-sky-500 animate-spin");
let _ = tailwind!("size-3 rounded-full bg-sky-400 animate-ping");
```

An animation needs no variant and nothing to react to: it runs on its own clock
from the moment the entity appears. Each one starts *when its entity does*
rather than at a shared epoch, so two spinners spawned a frame apart are a frame
out of step -- as in CSS, and because the alternative looks mechanical.

Everything rides in the `TwStyle` that variants already emit, so animations add
no component to the tuple either. The phase offset and the opacity reference
arrive through `#[require]`, and `UiTransform` -- which the spin, ping and bounce
keyframes write -- comes from `Node`, which already requires it.

The periods, curves and keyframes are upstream's, down to the detail that
`animate-bounce` uses a *different* curve each way (`cubic-bezier(0.8,0,1,1)`
rising, `cubic-bezier(0,0,0.2,1)` falling) because its `@keyframes` block
declares a timing function inside each keyframe. `animate-ping`'s travel
finishes at 75% and the last quarter holds, which is what makes the ripple pause
before it restarts.

#### The opacity caveat

**Bevy 0.19 has no opacity concept.** There is no `Opacity` component and
nothing on `Node`; the word does not appear in `bevy_ui`'s source. So
`animate-pulse` and `animate-ping` fade the **alpha of each paint component on
the entity** -- `BackgroundColor`, each `BorderColor` side, `TextColor` and
`Outline::color`.

That is not the same thing as CSS `opacity`, and the difference is visible:
CSS composites the whole subtree, so a faded parent fades its children too. Here
it does not -- a pulsing container leaves its text at full strength. Put the
animation on the leaves you actually want to fade. `BoxShadow` is left out
entirely: its layer stack owns a `Vec`, so fading it would allocate every frame.

The fade is a *proportion* of each slot's own opacity, captured when the style
appears and re-captured whenever a variant resolves that slot. So
`bg-red-500/40 animate-pulse` pulses between 40% and 20%, not between 100% and
50%, and `animate-pulse hover:bg-red-500/40` follows the hover rather than
drifting.

#### Behaviours worth knowing before you meet them

- **An animation beats a transition on the same slot**, matching CSS. The
  drivers run in that order, so `animate-pulse transition-colors` lets the
  transition move the hue while the animation owns the alpha.
- **An animation belongs to the entity, not to one of its states.**
  `hover:animate-spin` is a compile error; `animate-*` goes in the base classes,
  like `transition-*`.
- **`animate-bounce` writes percentages, always.** `translateY` resolves against
  the node's own height, exactly as in CSS -- and the `transform: none` keyframe
  is emitted as `Val::Percent(0)`, never `Val::ZERO`, because that is `Px(0)`
  and a single px frame would make every later transition on the slot snap.
- **Replacing a `TwStyle` wholesale does not restart the clock.** The phase is
  captured when the component is *added*, so an animation swapped in later
  inherits the phase of the one it replaced.
- **No custom `@keyframes`.** `animate-[wiggle_1s_infinite]` is rejected: a
  class string has nowhere to put the keyframe body it names, and a proc-macro
  has nowhere to put a keyframe DSL.

Testing one headlessly needs the same hand-advanced `Time` as a transition, plus
`world.add_observer(on_add_animate)` -- that is what the plugin registers to
start an entity's clock. `tests/animations.rs` is written that way throughout.

## Runtime requirements

Most of the crate is pure codegen and needs nothing at all. This is the whole
list of what the parts that *do* need something need:

| Feature | Cargo features | `TailwindPlugin` | Camera + window | Extra wiring |
|---------|----------------|------------------|-----------------|--------------|
| Layout, colors, text, borders, radius, outlines | none | no | to *see* it | none |
| `shadow-*` / `text-shadow-*` | bevy's `bevy_ui_render` (on by default) | no | to *see* it | none |
| `hover:` / `active:` | none | **yes** | **yes** -- `ui_focus_system` reads the primary window's cursor | none |
| `focus:` / `focus-within:` | `bevy_tailwind/focus` (on by default) -> bevy's `bevy_input_focus` | **yes** | to *see* it | something must focus the node: `AutoFocus`, or `TabNavigationPlugin` + `TabGroup` + `TabIndex`, or your own `InputFocus::set` |
| `focus-visible:` | as above | **yes** | to *see* it | as above, **and** `InputFocusVisible` must be true -- only `TabNavigationPlugin`'s keyboard handler ever sets it |
| click-to-focus | as above, **plus** bevy's `bevy_picking` | **yes** | **yes** | as above |
| `transition-*` | none | **yes** | to *see* it | `TimePlugin` (in both `MinimalPlugins` and `DefaultPlugins`) |
| `animate-*` | none | **yes** | to *see* it | `TimePlugin`, as above |

Two notes that the table cannot hold:

- **Without `TailwindPlugin`, none of the runtime features fail -- they simply
  never fire.** The base style still spawns, and a `hover:` class is inert. That
  is deliberate: a class string has to compile and spawn the same way whether or
  not the app that hosts it has a runtime.
- **`TabNavigationPlugin` is not in `DefaultPlugins`**, and nothing in Bevy
  inserts a `TabIndex` for you. That is the single most common reason a `focus:`
  class appears to do nothing; see [Making focus work](#making-focus-work).

## Scenes (`bsn!`)

Bevy 0.19's `bsn!` composes `Scene`s, and no Bevy component is one, so a bundle
cannot be written into a scene as it stands -- `{tailwind!("flex")}` fails with
``the trait bound `Node: Scene` is not satisfied``. The `bsn` Cargo feature adds
`tw`, the adapter:

```toml
bevy_tailwind = { git = "...", features = ["bsn"] }
```

```rust
use bevy::prelude::*;
use bevy_tailwind::{tailwind, tw};

let scene = bsn! {
    {tw(tailwind!("flex flex-col gap-4 p-6 bg-slate-800 hover:bg-slate-700"))}
    Children [
        (Text::new("Hello, Tailwind!") {tw(tailwind!("text-2xl font-bold text-white"))})
    ]
};
```

The feature is off by default because it pulls in `bevy_scene`, and with it
`bevy_asset`, which a crate spawning bundles directly does not otherwise need.
Nothing else changes: the macro's output is identical either way.

### One entity, one owner per component

`tw` adds a *bundle template*, which Bevy inserts whole. Everything else in
`bsn!` adds *patches*, which start from a component's `Default` and are applied
**after** every bundle template. So on one entity, a `bsn!` patch of a component
beats `tw`'s value of that same component entirely -- not field by field, and
regardless of which came first in the block:

```rust
// Don't: the patch replaces the whole `Node`, so `flex` and `p-4` are lost.
bsn! {
    {tw(tailwind!("flex p-4"))}
    Node { width: percent(50.0) }
}

// Do: give the component one owner.
bsn! {
    {tw(tailwind!("flex p-4 w-1/2"))}
}
```

Components `tailwind!` never emits are unaffected, so `Name`, your own markers,
`Button`, `on(..)` observers and `Children` compose with `tw` as usual. The
twelve it does emit are listed in [What the macro emits](#what-the-macro-emits).

## Values

- **Spacing scale** is Tailwind's: one unit = 4px (`p-4` = 16px), `p-px` = 1px,
  and any number works (`gap-3.5` = 14px). A `--spacing` theme token rescales
  it -- see [Theme tokens](#theme-tokens).
- **Fractions** become percentages: `w-1/2` = 50%, `basis-2/3` ≈ 66.7%.
- **Keywords**: `w-full` = 100%, `w-screen` = 100vw, `h-screen` = 100vh, `m-auto`.
- **Arbitrary values**: `w-[32px]`, `h-[50%]`, `top-[3vh]`, `rounded-[3px]`,
  `text-[18px]`, `aspect-[21/9]`, `bg-[#ff8800]`. `rem` converts at 16px/rem for
  layout and stays `FontSize::Rem` for text.
- **calc()** folds at compile time inside arbitrary values:
  `w-[calc(100%/3)]`, `h-[calc(1rem+4px)]`, `-mt-[calc(2*4px)]`,
  `top-[calc(100%_-_25%)]` -- underscores read as spaces, Tailwind's
  convention. Nested `calc()` and parentheses work; `rem` folds in at
  16px/rem. Only expressions that reduce to a single unit can fold --
  `calc(100% - 2rem)` needs a unit mix Bevy's `Val` cannot represent -- so a
  mixed-unit expression is a compile error that says exactly that, as are
  division by zero and multiplying two lengths.
- **Colors** use Bevy's built-in Tailwind palette
  (`bevy::color::palettes::tailwind`) -- all 22 families, shades 50-950 -- plus
  `white`, `black`, `transparent`, and hex. Opacity modifiers: `bg-black/50`,
  `text-white/[0.35]`. Every color expands to a `Color::Srgba` value, so
  colors from different classes compare and blend consistently. In particular
  `text-white` is `Color::Srgba(Srgba::WHITE)`, not `Color::WHITE` -- the
  latter is a `LinearRgba` constant, and `Color`'s `PartialEq` is per color
  space.

## Theme tokens

Put a `tailwind.theme.css` next to your `Cargo.toml` and its custom
properties become part of the class language, resolved at compile time:

```css
@theme {
  --color-primary: #38bdf8;
  --color-surface: oklch(0.279 0.041 260.031);
  --color-danger: rgb(239 68 68 / 0.9);
  --color-accent: var(--color-primary);   /* var() chains resolve in-file  */
  --color-link: var(--color-sky-500);     /* …or into the built-in palette */

  --spacing: 0.25rem;                     /* the numeric scale's base unit */
  --spacing-gutter: 1.5rem;               /* enables p-gutter, gap-gutter  */
  --text-huge: 2.5rem;                    /* enables text-huge             */
  --radius: 0.625rem;                     /* bare `rounded`                */
  --radius-card: calc(var(--radius) + 2px); /* enables rounded-card        */
  --ease-snappy: cubic-bezier(0.2, 0, 0, 1); /* enables ease-snappy        */
  --default-transition-duration: 200ms;   /* what unset durations become   */
}
```

```rust
let button = tailwind!("bg-primary hover:bg-accent text-huge rounded-card p-4");
```

- The file is ordinary CSS: only `--name: value;` declarations are read, and
  every selector and at-rule around them is ignored -- so a preset file (a
  Tailwind v4 `@theme` block, a shadcn/tweakcn theme) drops in nearly
  unchanged. `--color-*` tokens become utilities; everything else is inert
  but reachable through `var()`.
- Values may be hex, `rgb()`/`rgba()`, `hsl()`/`hsla()`, `oklch()` (each in
  modern or legacy argument syntax), or a `var(--other)` reference. A
  `var()` that dead-ends on a palette name (`var(--color-sky-500)`) resolves
  to the built-in palette. Anything else -- `color-mix()`, `lab()` -- is a
  compile error naming the token and the file.
- Everything folds to a `Color::Srgba` constant at expansion; there is no
  runtime lookup, and a token the file doesn't define stays a compile error
  like any other unknown class. A baked alpha (`rgb(... / 0.9)`) composes with
  opacity modifiers the way hex alphas do: `bg-danger/25` wins.
- `--text-*` tokens shadow and extend the font sizes: `--text-sm: 15px`
  re-sizes `text-sm`, `--text-huge: 2.5rem` enables `text-huge` (`rem` stays
  `FontSize::Rem`, exactly as with `text-[2.5rem]`).
- `--radius-*` does the same for `rounded-*`, sides included
  (`rounded-t-card`); bare `rounded` and side-only `rounded-t` read
  `--radius`, the token preset files use for their base radius.
- `--spacing` rescales the whole numeric scale: with `--spacing: 0.3rem`,
  `p-4` is 19.2px. `p-px` stays one physical pixel. Named steps add their
  own values: `--spacing-gutter: 1.5rem` enables `p-gutter`, `w-gutter`,
  `gap-gutter`, and the rest of the length families.
- `--aspect-*` (`--aspect-cinema: 21 / 9` enables `aspect-cinema`) and
  `--font-weight-*` (`--font-weight-thick: 550` enables `font-thick`)
  extend their families the same way.
- `--ease-*` names easing curves -- `cubic-bezier(...)`, a CSS keyword, or
  the `bevy:` escape hatch -- so `--ease-snappy` enables `ease-snappy`. And
  `--default-transition-duration` / `--default-transition-timing-function`
  replace the 150ms / `ease-in-out` defaults that fill unset transition
  slots.
- Length tokens take lengths, `calc()`, and `var()` chains -- a preset's
  derived token (`--radius-card: calc(var(--radius) + 2px)`) folds all the
  way down to one `Val`.
- Theme tokens shadow the built-ins (defining `--color-red-500` overrides
  `RED_500`, `--text-sm` overrides the 14px preset), the way a user `@theme`
  overrides Tailwind's defaults.
- Each `tailwind!` call that resolves a theme token ties itself to the file
  with an `include_bytes!`, so editing the CSS rebuilds exactly the call
  sites that depend on it -- and nothing else.

## Not supported (yet)

- Variants on anything outside the paint-and-edge slot set above -- see
  [State variants](#state-variants) for the list and the reason for each.
- Stacked variants (`hover:focus:`), `group-*:` / `peer-*:`, arbitrary variants
  (`[&:hover]:`) and responsive breakpoints (`md:`).
- Gradients.
- Custom animations (`animate-[wiggle_1s_infinite]`) -- the four built-in
  keyframe loops only; see [Animations](#animations).
- `transition-transform` (no transform utilities yet), `transition-discrete`,
  and per-property transition lists -- see [Transitions](#transitions).
- `motion-safe:` / `motion-reduce:` -- Bevy 0.19 exposes no reduced-motion
  signal to read.
- Arbitrary shadows (`shadow-[0_2px_4px_rgba(0,0,0,0.3)]`) -- the scale only.
- Font families (`font-sans`) -- fonts are assets in Bevy.
- `w-min`/`w-max`/`w-fit` -- Bevy's `Val` has no content-based sizing.
- Mixed-unit `calc()` (`calc(100% - 2rem)`) -- Bevy's `Val` holds a single
  unit, so only same-unit expressions can fold; the error explains this.
- `--font-*` family tokens (fonts are assets in Bevy), `--shadow-*` tokens,
  and `--text-*--line-height` sub-tokens.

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
