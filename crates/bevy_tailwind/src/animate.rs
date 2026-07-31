//! Animations: Tailwind's four keyframe loops, and the driver that plays them.
//!
//! An animation is not a response to anything. Unlike a transition, it starts
//! when the style appears and runs forever whatever the entity's state, so
//! there is nothing to interrupt and nothing to retarget: every frame is
//! computed from the clock alone. That leaves only two things the driver cannot
//! derive — *when* this entity's loop started ([`AnimatePhase`]) and what its
//! paint colors count as fully opaque ([`AnimateBase`]) — and both arrive
//! through `#[require]` on [`TwStyle`], so the macro emits neither.

use bevy::color::Alpha;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::lifecycle::Add;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Query, Res};
use bevy::math::Rot2;
use bevy::time::Time;
use bevy::ui::Val;

use crate::slot::{Slot, SlotValue};
use crate::style::TwStyle;
use crate::tween::Easing;
use crate::write::{Targets, TargetsQuery, read_slot, set_guarded, write_slot};

/// One of Tailwind's four built-in keyframe animations.
///
/// A field on [`TwStyle`] rather than a component of its own: an entity has at
/// most one animation, `animate-none` is the absence of one, and riding along
/// in a component that is already there costs nothing in the macro's emitted
/// tuple.
///
/// The periods and curves are upstream's (`theme.css:438-473`), and each
/// animation writes exactly the slots its `@keyframes` block names:
///
/// | class | period | writes |
/// |---|---|---|
/// | `animate-spin` | 1s | [`Slot::Rotation`] |
/// | `animate-ping` | 1s | [`Slot::ScaleX`], [`Slot::ScaleY`], every paint slot's alpha |
/// | `animate-pulse` | 2s | every paint slot's alpha |
/// | `animate-bounce` | 1s | [`Slot::TranslateY`] |
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Animate {
    /// `animate-spin` — one clockwise turn per second, linear.
    Spin,
    /// `animate-ping` — scale to 2× while fading out, then hold for the last
    /// quarter of the loop.
    Ping,
    /// `animate-pulse` — fade to half opacity and back, over two seconds.
    Pulse,
    /// `animate-bounce` — hop up by a quarter of the node's own height and
    /// fall back, with a different curve each way.
    Bounce,
}

impl Animate {
    /// How long one full loop takes, in seconds (`theme.css:438-441`).
    pub const fn period(self) -> f32 {
        match self {
            Animate::Pulse => 2.0,
            _ => 1.0,
        }
    }

    /// Whether this animation modulates paint alpha, and so needs
    /// [`AnimateBase`] to be kept honest.
    pub const fn fades(self) -> bool {
        matches!(self, Animate::Ping | Animate::Pulse)
    }
}

/// When one entity's animation started.
///
/// CSS starts an element's animation when the element appears, so two spinners
/// spawned a frame apart are a frame out of step. Driving straight off the
/// clock instead would lock every spinner in the app together, which reads as
/// mechanical — and would make an animation that starts mid-loop jump on its
/// first frame.
///
/// The reading is `Time::elapsed_secs_wrapped`, not `elapsed_secs`: the latter
/// is an `f32` counting from app start, and its own documentation warns that
/// its precision degrades over a long session. The wrapped clock stays under
/// its wrap period — one hour by default, which is a whole number of every
/// period here — so a loop is still smooth on day three.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default)]
pub struct AnimatePhase {
    /// The clock reading when the loop started, on
    /// `Time::elapsed_secs_wrapped`'s scale.
    pub start: f32,
}

impl AnimatePhase {
    /// How far through one loop the animation is at `now`, in `0.0..1.0`.
    ///
    /// `rem_euclid` rather than `%` because the clock wraps: once it does,
    /// `now` is small and [`AnimatePhase::start`] is large, and a plain
    /// remainder would go negative.
    pub fn progress(self, animate: Animate, now: f32) -> f32 {
        ((now - self.start) / animate.period()).rem_euclid(1.0)
    }
}

/// The paint slots, in [`Slot`] order — every slot whose group is
/// `PropMask::COLORS`, which is what an opacity keyframe modulates.
///
/// `BoxShadow` is deliberately absent: its layer stack owns a `Vec`, so fading
/// it would allocate every frame.
const PAINT_SLOTS: [Slot; 7] = [
    Slot::Background,
    Slot::BorderColorTop,
    Slot::BorderColorRight,
    Slot::BorderColorBottom,
    Slot::BorderColorLeft,
    Slot::TextColor,
    Slot::OutlineColor,
];

/// A paint slot's index into [`AnimateBase`]'s table, or `None` for a slot
/// that holds no color.
const fn paint_index(slot: Slot) -> Option<usize> {
    match slot {
        Slot::Background => Some(0),
        Slot::BorderColorTop => Some(1),
        Slot::BorderColorRight => Some(2),
        Slot::BorderColorBottom => Some(3),
        Slot::BorderColorLeft => Some(4),
        Slot::TextColor => Some(5),
        Slot::OutlineColor => Some(6),
        _ => None,
    }
}

/// What each paint slot's alpha means by "fully opaque".
///
/// `animate-pulse` fades an element to half *its own* opacity and back, so the
/// driver needs a fixed reference to multiply. Reading the live alpha instead
/// would compound — each frame halving what the last frame already halved —
/// and the element would vanish inside a second.
///
/// The reference is captured when the style appears and updated whenever the
/// cascade resolves a paint slot, so `animate-pulse hover:bg-red-500` pulses
/// around the *hovered* color's opacity rather than drifting towards the one it
/// had at spawn.
///
/// Slots that hold no color have no entry; everything starts fully opaque.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct AnimateBase([f32; PAINT_SLOTS.len()]);

impl Default for AnimateBase {
    fn default() -> Self {
        Self([1.0; PAINT_SLOTS.len()])
    }
}

impl AnimateBase {
    /// What `slot` counts as fully opaque, or `None` if it holds no color.
    pub fn alpha(&self, slot: Slot) -> Option<f32> {
        Some(self.0[paint_index(slot)?])
    }

    /// Records `alpha` as `slot`'s fully-opaque reference. A slot that holds no
    /// color is ignored.
    pub fn set_alpha(&mut self, slot: Slot, alpha: f32) {
        if let Some(index) = paint_index(slot) {
            self.0[index] = alpha;
        }
    }
}

/// Starts an animated entity's clock and captures its opacity reference.
///
/// An observer rather than a system because both jobs happen exactly once, at
/// the moment the style arrives — and because reading the paint components
/// *then* is what makes the reference the values the macro emitted, before any
/// cascade or driver has touched them.
///
/// Both components are already present by `#[require]`, so this writes them in
/// place instead of queueing an insert: a deferred command would not land until
/// the next sync point, and [`drive_animations`] would play one frame from the
/// defaults first.
///
/// Replacing an entity's [`TwStyle`] wholesale does *not* re-run this — `Add`
/// fires only when the component was absent — so an animation swapped in later
/// keeps the phase of the one it replaced.
pub fn on_add_animate(
    add: On<Add, TwStyle>,
    time: Option<Res<Time>>,
    mut query: Query<(&TwStyle, &mut AnimatePhase, &mut AnimateBase, TargetsQuery)>,
) {
    let Ok((style, mut phase, mut base, target_components)) = query.get_mut(add.entity) else {
        return;
    };
    if style.animate.is_none() {
        return;
    }
    phase.start = time.map_or(0.0, |time| time.elapsed_secs_wrapped());

    // Reading through `Targets` rather than through a query of its own so that
    // the reference comes from exactly the components the driver will write.
    // `read_slot` goes through `Mut`'s `Deref`, so nothing is marked changed.
    let targets = Targets::new(target_components);
    for slot in PAINT_SLOTS {
        if let Some(SlotValue::Color(color)) = read_slot(slot, &targets) {
            base.set_alpha(slot, color.alpha());
        }
    }
}

/// Plays every running animation.
///
/// Runs in [`TailwindSystems::Animate`](crate::TailwindSystems::Animate),
/// *after* the tween driver, because in CSS an animation on a property beats a
/// transition on the same one — so whatever a transition wrote this frame is
/// overwritten here rather than the other way round.
///
/// Like the tween driver this has no `Changed` filter, since a loop advances
/// because time passed. The per-entity cost when nothing is animating is one
/// branch on an `Option`.
///
/// `Time` is optional so a bare `App` with no `TimePlugin` does not fail
/// parameter validation; without it nothing moves.
pub fn drive_animations(
    time: Option<Res<Time>>,
    mut query: Query<(&TwStyle, &AnimatePhase, &AnimateBase, TargetsQuery)>,
) {
    let Some(time) = time else { return };
    let now = time.elapsed_secs_wrapped();

    for (style, phase, base, target_components) in &mut query {
        let Some(animate) = style.animate else {
            continue;
        };
        let progress = phase.progress(animate, now);
        let mut targets = Targets::new(target_components);

        match animate {
            // `@keyframes spin { to { transform: rotate(360deg) } }`, linear.
            //
            // Phase-driven rather than tweened, and it has to be: `Rot2` is a
            // unit complex number, so `Rot2::degrees(360.)` *is*
            // `Rot2::IDENTITY` and a tween between them would stand still.
            // `turn_fraction` loops cleanly instead. A positive fraction reads
            // clockwise on a `UiTransform`, which is CSS's direction too.
            Animate::Spin => write_slot(
                Slot::Rotation,
                SlotValue::Rot2(Rot2::turn_fraction(progress)),
                &mut targets,
            ),
            // `@keyframes ping { 75%, 100% { transform: scale(2); opacity: 0 } }`,
            // `cubic-bezier(0, 0, 0.2, 1)` over the whole loop — so the travel
            // finishes at 75% and the last quarter holds the end state.
            Animate::Ping => {
                let eased = Easing::EASE_OUT.sample((progress / 0.75).min(1.0));
                let scale = SlotValue::F32(1.0 + eased);
                write_slot(Slot::ScaleX, scale, &mut targets);
                write_slot(Slot::ScaleY, scale, &mut targets);
                fade(&mut targets, base, 1.0 - eased);
            }
            // `@keyframes pulse { 50% { opacity: .5 } }` over two seconds.
            Animate::Pulse => fade(&mut targets, base, pulse_opacity(progress)),
            // `@keyframes bounce { 0%, 100% { translateY(-25%) } 50% { none } }`.
            Animate::Bounce => write_slot(
                Slot::TranslateY,
                SlotValue::Val(bounce_offset(progress)),
                &mut targets,
            ),
        }
    }
}

/// `animate-pulse`'s opacity at `progress`: 1 to ½ and back.
///
/// The curve is applied to each half separately rather than to the loop as a
/// whole, which is what an `animation-timing-function` on a two-keyframe
/// animation means — it governs the segment leaving each keyframe.
fn pulse_opacity(progress: f32) -> f32 {
    let (from, to, segment) = if progress < 0.5 {
        (1.0, 0.5, progress / 0.5)
    } else {
        (0.5, 1.0, (progress - 0.5) / 0.5)
    };
    from + (to - from) * Easing::PULSE.sample(segment)
}

/// `animate-bounce`'s vertical offset at `progress`.
///
/// Always a `Val::Percent`, and that is load-bearing rather than incidental.
/// The keyframe at 50% is CSS's `transform: none`, whose obvious spelling here
/// would be `Val::ZERO` — but `Val::ZERO` is `Px(0.)`, as are `Val2::ZERO` and
/// `UiTransform::IDENTITY`, and `Val` only interpolates within one unit. A
/// single `Px` frame would therefore make every later transition on this slot
/// snap. `Percent(0.)` is the same place on screen and stays in the same unit.
///
/// Percent is also the *right* unit: `Val2`'s `y` resolves against the node's
/// own computed height, exactly as CSS's `translateY(%)` does.
fn bounce_offset(progress: f32) -> Val {
    // Two segments, two curves: the timing function inside a keyframe governs
    // the segment starting at it, so `0%`'s `cubic-bezier(0.8, 0, 1, 1)` covers
    // the rise and `50%`'s `cubic-bezier(0, 0, 0.2, 1)` covers the fall.
    if progress < 0.5 {
        let eased = Easing::BOUNCE_UP.sample(progress / 0.5);
        Val::Percent(-25.0 + 25.0 * eased)
    } else {
        let eased = Easing::EASE_OUT.sample((progress - 0.5) / 0.5);
        Val::Percent(-25.0 * eased)
    }
}

/// Scales every paint slot's alpha to `opacity` of its [`AnimateBase`].
///
/// Bevy 0.19 has no opacity concept at all — no `Opacity` component, nothing on
/// `Node` — so the only thing to fade is the alpha of each paint component on
/// the entity. That is a real divergence from CSS, where `opacity` composites
/// the whole subtree: a faded parent here leaves its children at full strength.
fn fade(targets: &mut Targets<'_>, base: &AnimateBase, opacity: f32) {
    for slot in PAINT_SLOTS {
        let Some(SlotValue::Color(color)) = read_slot(slot, targets) else {
            continue;
        };
        let alpha = base.alpha(slot).unwrap_or(1.0) * opacity;
        write_slot(slot, SlotValue::Color(color.with_alpha(alpha)), targets);
    }
}

/// Records what the cascade resolved for `slot` as its fully-opaque reference.
///
/// Called from the cascade for every slot it resolves, which is what keeps a
/// fading animation honest when a variant changes the color underneath it: the
/// alpha the class named becomes the new 100%, rather than the animation
/// scaling a fresh color by a stale reference and drifting.
///
/// Taking the *resolved* value rather than the component's means a transitioned
/// slot re-references immediately, on the alpha it is travelling towards, which
/// is the one the class asked for.
pub(crate) fn resnapshot(base: &mut Mut<'_, AnimateBase>, slot: Slot, value: SlotValue) {
    let (Some(index), SlotValue::Color(color)) = (paint_index(slot), value) else {
        return;
    };
    set_guarded(base, |base| &mut base.0[index], color.alpha());
}

#[cfg(test)]
mod tests {
    use bevy::color::{Color, Srgba};

    use super::*;
    use crate::slot::PropMask;

    /// The table and the group have to agree, or a slot would be faded that
    /// `transition-colors` does not cover — or, worse, missed.
    #[test]
    fn the_paint_table_is_exactly_the_color_group() {
        let from_groups: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|slot| slot.group() == PropMask::COLORS)
            .collect();
        assert_eq!(from_groups, PAINT_SLOTS);
        for (index, slot) in PAINT_SLOTS.into_iter().enumerate() {
            assert_eq!(paint_index(slot), Some(index), "{slot:?}");
        }
        assert_eq!(paint_index(Slot::Rotation), None);
        assert_eq!(
            paint_index(Slot::BoxShadow),
            None,
            "fading a shadow stack would allocate every frame"
        );
    }

    #[test]
    fn periods_are_tailwinds_own() {
        assert_eq!(Animate::Spin.period(), 1.0);
        assert_eq!(Animate::Ping.period(), 1.0);
        assert_eq!(Animate::Bounce.period(), 1.0);
        assert_eq!(Animate::Pulse.period(), 2.0, "pulse is the slow one");
        assert!(Animate::Pulse.fades() && Animate::Ping.fades());
        assert!(!Animate::Spin.fades() && !Animate::Bounce.fades());
    }

    /// The phase offset is what stops every spinner in an app from being
    /// lock-stepped, and it has to survive the clock wrapping round.
    #[test]
    fn progress_is_relative_to_the_start_and_wraps_both_ways() {
        let phase = AnimatePhase { start: 10.0 };
        assert_eq!(phase.progress(Animate::Spin, 10.0), 0.0);
        assert_eq!(phase.progress(Animate::Spin, 10.25), 0.25);
        assert_eq!(phase.progress(Animate::Spin, 11.0), 0.0, "one turn later");
        assert_eq!(
            phase.progress(Animate::Spin, 100.25),
            0.25,
            "and much later"
        );
        // Two seconds a loop, so the same wall-clock offset is half as far in.
        assert_eq!(phase.progress(Animate::Pulse, 10.5), 0.25);
        // Once `Time`'s wrapped clock rolls over, `now` is behind `start`.
        assert_eq!(
            AnimatePhase { start: 3599.5 }.progress(Animate::Spin, 0.25),
            0.75,
            "a wrapped clock must not go backwards"
        );
    }

    /// `50% { opacity: .5 }`, and the endpoints exact.
    #[test]
    fn pulse_fades_to_half_and_back() {
        assert_eq!(pulse_opacity(0.0), 1.0);
        assert!((pulse_opacity(0.5) - 0.5).abs() < 1e-6);
        assert!(pulse_opacity(0.25) < 1.0 && pulse_opacity(0.25) > 0.5);
        assert!(pulse_opacity(0.75) > 0.5 && pulse_opacity(0.75) < 1.0);
        // Symmetric: the curve is the same either way round the trough.
        assert!((pulse_opacity(0.25) - pulse_opacity(0.75)).abs() < 1e-5);
        // And it closes the loop, so there is no jump at the wrap.
        assert!((pulse_opacity(0.999) - 1.0).abs() < 1e-2);
    }

    /// `0%, 100% { translateY(-25%) }` and `50% { none }` — in percent
    /// throughout, which is the whole trap.
    #[test]
    fn bounce_stays_in_percent_and_hits_both_keyframes() {
        assert_eq!(bounce_offset(0.0), Val::Percent(-25.0));
        assert_eq!(bounce_offset(0.5), Val::Percent(-0.0));
        for step in 0..=100 {
            let offset = bounce_offset(step as f32 / 100.0);
            let Val::Percent(percent) = offset else {
                panic!("`Val::Px` would break every later lerp on this slot: {offset:?}")
            };
            assert!((-25.0..=0.0).contains(&percent), "{percent} at {step}");
        }
        // The two halves use different curves, so the motion is not symmetric.
        let Val::Percent(rising) = bounce_offset(0.25) else {
            panic!()
        };
        let Val::Percent(falling) = bounce_offset(0.75) else {
            panic!()
        };
        assert!(
            rising < falling,
            "the rise starts slow and the fall starts fast: {rising} vs {falling}"
        );
    }

    #[test]
    fn the_opacity_reference_starts_fully_opaque_and_is_keyed_by_slot() {
        let mut base = AnimateBase::default();
        assert_eq!(base.alpha(Slot::Background), Some(1.0));
        assert_eq!(base.alpha(Slot::Rotation), None);
        base.set_alpha(Slot::Background, 0.5);
        assert_eq!(base.alpha(Slot::Background), Some(0.5));
        assert_eq!(
            base.alpha(Slot::TextColor),
            Some(1.0),
            "the slots are independent"
        );
        // A slot with no color is ignored rather than panicking.
        base.set_alpha(Slot::Rotation, 0.25);
        assert_eq!(base.alpha(Slot::Rotation), None);
    }

    /// The macro bakes an animation into a `const` style, so the value has to
    /// survive const evaluation like everything else in the table.
    #[test]
    fn an_animation_is_a_const() {
        const SPIN: Animate = Animate::Spin;
        assert_eq!(SPIN.period(), 1.0);
        assert_eq!(core::mem::size_of::<Animate>(), 1);
        // The whole per-entity cost of the feature, next to `Tweens`' 24.
        assert_eq!(core::mem::size_of::<AnimatePhase>(), 4);
        assert_eq!(core::mem::size_of::<AnimateBase>(), 28);
        let _ = Color::Srgba(Srgba::NONE);
    }
}
