//! Guarded writes into the components a [`Slot`] can address.
//!
//! Everything in here exists because of one Bevy detail: `Mut::deref_mut`
//! calls `set_changed()` unconditionally, so *touching* a component marks it
//! changed whether or not the value moved. That matters most for `Node`:
//! `ui_layout_system` gates its Taffy upsert on `node.is_changed()`, so a
//! paint-only hover that wrote `Node` through a plain `&mut` would re-run
//! layout for the whole tree on every pointer enter and leave.
//!
//! So every write here reads through `bypass_change_detection()` first and
//! only takes a `&mut` when the value actually differs.

use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::text::TextColor;
use bevy::ui::{
    BackgroundColor, BorderColor, BoxShadow, Node, Outline, ShadowStyle, UiTransform, Val, ZIndex,
};

use crate::slot::{Slot, SlotValue};

/// Writes `value` into `field`, marking the component changed only if the
/// value moved.
pub(crate) fn set_guarded<C: ?Sized, T: PartialEq>(
    component: &mut Mut<'_, C>,
    field: impl Fn(&mut C) -> &mut T,
    value: T,
) {
    if *field(component.bypass_change_detection()) != value {
        // The one deliberate `deref_mut`: this is where `set_changed` fires.
        *field(&mut **component) = value;
    }
}

/// The components a cascade can write on one entity.
///
/// All optional: a text entity has a `TextColor` and no `Node`, a plain
/// container has a `Node` and no `TextColor`, and `Outline` is never
/// auto-inserted by Bevy. A slot whose component is absent is skipped —
/// silently, because a class list that names it will also have emitted the
/// component in the same bundle.
pub(crate) struct Targets<'w> {
    pub node: Option<Mut<'w, Node>>,
    pub background: Option<Mut<'w, BackgroundColor>>,
    pub border_color: Option<Mut<'w, BorderColor>>,
    pub text_color: Option<Mut<'w, TextColor>>,
    pub outline: Option<Mut<'w, Outline>>,
    pub transform: Option<Mut<'w, UiTransform>>,
    pub z_index: Option<Mut<'w, ZIndex>>,
    pub box_shadow: Option<Mut<'w, BoxShadow>>,
}

/// [`Targets`] as a query fragment, so the cascade and the tween driver ask for
/// the same components in the same order.
pub(crate) type TargetsQuery = (
    Option<&'static mut Node>,
    Option<&'static mut BackgroundColor>,
    Option<&'static mut BorderColor>,
    Option<&'static mut TextColor>,
    Option<&'static mut Outline>,
    Option<&'static mut UiTransform>,
    Option<&'static mut ZIndex>,
    Option<&'static mut BoxShadow>,
);

/// One entity's worth of [`TargetsQuery`].
pub(crate) type TargetsItem<'w> = (
    Option<Mut<'w, Node>>,
    Option<Mut<'w, BackgroundColor>>,
    Option<Mut<'w, BorderColor>>,
    Option<Mut<'w, TextColor>>,
    Option<Mut<'w, Outline>>,
    Option<Mut<'w, UiTransform>>,
    Option<Mut<'w, ZIndex>>,
    Option<Mut<'w, BoxShadow>>,
);

impl<'w> Targets<'w> {
    pub(crate) fn new(item: TargetsItem<'w>) -> Self {
        let (node, background, border_color, text_color, outline, transform, z_index, box_shadow) =
            item;
        Self {
            node,
            background,
            border_color,
            text_color,
            outline,
            transform,
            z_index,
            box_shadow,
        }
    }
}

/// Writes one resolved slot value into whichever component owns it.
///
/// A value of the wrong kind for its slot is ignored. The macro pairs slots
/// with values and can never emit a mismatch, so this is only reachable from
/// a hand-built [`TwStyle`](crate::TwStyle) — where dropping the write is far
/// friendlier than panicking mid-frame.
pub(crate) fn write_slot(slot: Slot, value: SlotValue, targets: &mut Targets<'_>) {
    match slot {
        Slot::Background => color(targets.background.as_mut(), value, |c| &mut c.0),
        Slot::BorderColorTop => color(targets.border_color.as_mut(), value, |c| &mut c.top),
        Slot::BorderColorRight => color(targets.border_color.as_mut(), value, |c| &mut c.right),
        Slot::BorderColorBottom => color(targets.border_color.as_mut(), value, |c| &mut c.bottom),
        Slot::BorderColorLeft => color(targets.border_color.as_mut(), value, |c| &mut c.left),
        Slot::BorderWidthTop => length(targets.node.as_mut(), value, |n| &mut n.border.top),
        Slot::BorderWidthRight => length(targets.node.as_mut(), value, |n| &mut n.border.right),
        Slot::BorderWidthBottom => length(targets.node.as_mut(), value, |n| &mut n.border.bottom),
        Slot::BorderWidthLeft => length(targets.node.as_mut(), value, |n| &mut n.border.left),
        Slot::RadiusTopLeft => length(targets.node.as_mut(), value, |n| {
            &mut n.border_radius.top_left
        }),
        Slot::RadiusTopRight => length(targets.node.as_mut(), value, |n| {
            &mut n.border_radius.top_right
        }),
        Slot::RadiusBottomRight => length(targets.node.as_mut(), value, |n| {
            &mut n.border_radius.bottom_right
        }),
        Slot::RadiusBottomLeft => length(targets.node.as_mut(), value, |n| {
            &mut n.border_radius.bottom_left
        }),
        Slot::TextColor => color(targets.text_color.as_mut(), value, |c| &mut c.0),
        Slot::ZIndex => {
            debug_assert!(matches!(value, SlotValue::F32(_)), "{slot:?} takes an F32");
            if let (Some(target), SlotValue::F32(z)) = (targets.z_index.as_mut(), value) {
                set_guarded(target, |i| &mut i.0, z as i32);
            }
        }
        Slot::OutlineWidth => length(targets.outline.as_mut(), value, |o| &mut o.width),
        Slot::OutlineOffset => length(targets.outline.as_mut(), value, |o| &mut o.offset),
        Slot::OutlineColor => color(targets.outline.as_mut(), value, |o| &mut o.color),
        Slot::TranslateX => length(targets.transform.as_mut(), value, |t| &mut t.translation.x),
        Slot::TranslateY => length(targets.transform.as_mut(), value, |t| &mut t.translation.y),
        Slot::ScaleX => scalar(targets.transform.as_mut(), value, |t| &mut t.scale.x),
        Slot::ScaleY => scalar(targets.transform.as_mut(), value, |t| &mut t.scale.y),
        Slot::Rotation => {
            debug_assert!(matches!(value, SlotValue::Rot2(_)), "{slot:?} takes a Rot2");
            if let (Some(target), SlotValue::Rot2(rotation)) = (targets.transform.as_mut(), value) {
                set_guarded(target, |t| &mut t.rotation, rotation);
            }
        }
        Slot::BoxShadow => {
            debug_assert!(
                matches!(value, SlotValue::Shadow(_)),
                "{slot:?} takes a Shadow"
            );
            if let (Some(target), SlotValue::Shadow(layers)) = (targets.box_shadow.as_mut(), value)
            {
                shadow(target, layers);
            }
        }
    }
}

/// Reads what a slot currently holds, or `None` when its component is absent.
///
/// This is where a tween's starting value comes from, so it has to run
/// **before** the cascade writes the slot — otherwise every transition would
/// start from the value it is travelling to. Reading through `Mut`'s `Deref`
/// touches no change flags.
pub(crate) fn read_slot(slot: Slot, targets: &Targets<'_>) -> Option<SlotValue> {
    let paint = |value: Color| Some(SlotValue::Color(value));
    let len = |value: Val| Some(SlotValue::Val(value));
    match slot {
        Slot::Background => paint(targets.background.as_ref()?.0),
        Slot::BorderColorTop => paint(targets.border_color.as_ref()?.top),
        Slot::BorderColorRight => paint(targets.border_color.as_ref()?.right),
        Slot::BorderColorBottom => paint(targets.border_color.as_ref()?.bottom),
        Slot::BorderColorLeft => paint(targets.border_color.as_ref()?.left),
        Slot::BorderWidthTop => len(targets.node.as_ref()?.border.top),
        Slot::BorderWidthRight => len(targets.node.as_ref()?.border.right),
        Slot::BorderWidthBottom => len(targets.node.as_ref()?.border.bottom),
        Slot::BorderWidthLeft => len(targets.node.as_ref()?.border.left),
        Slot::RadiusTopLeft => len(targets.node.as_ref()?.border_radius.top_left),
        Slot::RadiusTopRight => len(targets.node.as_ref()?.border_radius.top_right),
        Slot::RadiusBottomRight => len(targets.node.as_ref()?.border_radius.bottom_right),
        Slot::RadiusBottomLeft => len(targets.node.as_ref()?.border_radius.bottom_left),
        Slot::TextColor => paint(targets.text_color.as_ref()?.0),
        Slot::ZIndex => Some(SlotValue::F32(targets.z_index.as_ref()?.0 as f32)),
        Slot::OutlineWidth => len(targets.outline.as_ref()?.width),
        Slot::OutlineOffset => len(targets.outline.as_ref()?.offset),
        Slot::OutlineColor => paint(targets.outline.as_ref()?.color),
        Slot::TranslateX => len(targets.transform.as_ref()?.translation.x),
        Slot::TranslateY => len(targets.transform.as_ref()?.translation.y),
        Slot::ScaleX => Some(SlotValue::F32(targets.transform.as_ref()?.scale.x)),
        Slot::ScaleY => Some(SlotValue::F32(targets.transform.as_ref()?.scale.y)),
        Slot::Rotation => Some(SlotValue::Rot2(targets.transform.as_ref()?.rotation)),
        // Never reached: a stack is not lerpable, so nothing ever asks where a
        // tween on it would start.
        Slot::BoxShadow => None,
    }
}

fn color<C: ?Sized>(
    target: Option<&mut Mut<'_, C>>,
    value: SlotValue,
    field: impl Fn(&mut C) -> &mut Color,
) {
    debug_assert!(
        matches!(value, SlotValue::Color(_)),
        "a color slot was paired with {value:?}"
    );
    if let (Some(target), SlotValue::Color(new)) = (target, value) {
        set_guarded(target, field, new);
    }
}

fn length<C: ?Sized>(
    target: Option<&mut Mut<'_, C>>,
    value: SlotValue,
    field: impl Fn(&mut C) -> &mut Val,
) {
    debug_assert!(
        matches!(value, SlotValue::Val(_)),
        "a length slot was paired with {value:?}"
    );
    if let (Some(target), SlotValue::Val(new)) = (target, value) {
        set_guarded(target, field, new);
    }
}

fn scalar<C: ?Sized>(
    target: Option<&mut Mut<'_, C>>,
    value: SlotValue,
    field: impl Fn(&mut C) -> &mut f32,
) {
    debug_assert!(
        matches!(value, SlotValue::F32(_)),
        "a scalar slot was paired with {value:?}"
    );
    if let (Some(target), SlotValue::F32(new)) = (target, value) {
        set_guarded(target, field, new);
    }
}

/// The one allocating write path.
///
/// `BoxShadow` owns a `Vec`, so it cannot be swapped in as a `Copy` value. The
/// layer list is reused rather than reallocated, and — as everywhere else —
/// nothing is touched unless the stack actually differs.
fn shadow(target: &mut Mut<'_, BoxShadow>, layers: &'static [ShadowStyle]) {
    if target.bypass_change_detection().0.as_slice() != layers {
        let stack = &mut **target;
        stack.0.clear();
        stack.0.extend_from_slice(layers);
    }
}
