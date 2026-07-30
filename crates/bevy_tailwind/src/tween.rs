//! Transitions: the timing data `transition-*` bakes, and the tweens it drives.
//!
//! A [`Transition`] is one more field on [`TwStyle`](crate::TwStyle) rather
//! than a component of its own — Tailwind exposes exactly one duration, one
//! delay and one timing function per element, so there is nothing per-slot to
//! store. What *is* per-slot is the in-flight state, and that lives in
//! [`Tweens`], which [`TwStyle`](crate::TwStyle) supplies through `#[require]`.

use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy::math::cubic_splines::CubicSegment;
use bevy::math::curve::{Curve, EaseFunction};

use crate::slot::{PropMask, Slot, SlotValue};

/// A timing function: how far along a transition is, given how much of its
/// duration has passed.
///
/// Every arm is `const`-constructible, so the macro bakes one straight into
/// the emitted [`Transition`].
///
/// # Why a bezier arm rather than an [`EaseFunction`]
///
/// Bevy ships 39 built-in easing curves and not one of them is a CSS
/// cubic-bezier. For `ease-in` and `ease-out` the closest built-ins are off by
/// 0.015 and 0.036 of the value range — tolerable. For **`ease-in-out`, which
/// is Tailwind's default**, the best built-in is off by 0.28: a quarter of the
/// way up the range at the midpoint, which reads as a visibly different
/// animation. So the bezier arm is load-bearing, not a nicety.
///
/// Baking one costs nothing at runtime because `CubicSegment::coeff` is a
/// public field: the macro precomputes the polynomial coefficients with
/// [`Easing::cubic_bezier`] and the emitted expression is a constant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Easing {
    /// `ease-linear` — progress *is* the timing function.
    Linear,
    /// A CSS `cubic-bezier(x1, y1, x2, y2)`, pre-multiplied into polynomial
    /// coefficients by [`Easing::cubic_bezier`].
    Bezier(CubicSegment<Vec2>),
    /// One of Bevy's built-in curves, reachable through `ease-[bevy:<Variant>]`.
    ///
    /// Some of them overshoot: `BackOut` peaks at 1.1 and `ElasticOut` at 1.37,
    /// so a tween through them leaves the interval its endpoints describe.
    Function(EaseFunction),
}

impl Easing {
    /// A CSS `cubic-bezier(x1, y1, x2, y2)`, with the endpoints CSS fixes at
    /// (0, 0) and (1, 1).
    ///
    /// This is `CubicSegment::new_bezier`'s characteristic-matrix product
    /// (`bevy_math-0.19.0/src/cubic_splines/mod.rs:995`) reduced for those two
    /// fixed endpoints — the same arithmetic in the same association order, so
    /// the coefficients come out **bit-identical** to
    /// `CubicSegment::new_bezier_easing(p1, p2)`, which
    /// `baked_beziers_match_bevys_own_constructor` in `tests/transitions.rs`
    /// checks against Bevy itself. Doing it here rather than calling that
    /// constructor is what makes the result a `const`: it is not a `const fn`,
    /// and it is `alloc`-gated on top.
    pub const fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Easing::Bezier(CubicSegment {
            coeff: [
                Vec2::new(0.0, 0.0),
                Vec2::new(3.0 * x1, 3.0 * y1),
                Vec2::new(-6.0 * x1 + 3.0 * x2, -6.0 * y1 + 3.0 * y2),
                Vec2::new(3.0 * x1 - 3.0 * x2 + 1.0, 3.0 * y1 - 3.0 * y2 + 1.0),
            ],
        })
    }

    /// `ease-in` — `cubic-bezier(0.4, 0, 1, 1)`.
    pub const EASE_IN: Self = Self::cubic_bezier(0.4, 0.0, 1.0, 1.0);
    /// `ease-out` — `cubic-bezier(0, 0, 0.2, 1)`.
    pub const EASE_OUT: Self = Self::cubic_bezier(0.0, 0.0, 0.2, 1.0);
    /// `ease-in-out` — `cubic-bezier(0.4, 0, 0.2, 1)`, and the timing function
    /// every `transition-*` with no `ease-*` gets
    /// (`--default-transition-timing-function`, `theme.css:493`).
    pub const EASE_IN_OUT: Self = Self::cubic_bezier(0.4, 0.0, 0.2, 1.0);
    /// CSS's own `ease` keyword — `cubic-bezier(0.25, 0.1, 0.25, 1)`, which is
    /// what `ease-initial` resets the timing function to. Not the same curve as
    /// [`Easing::EASE_IN_OUT`], despite both being described as "ease in out".
    pub const EASE: Self = Self::cubic_bezier(0.25, 0.1, 0.25, 1.0);
    /// `animate-pulse`'s curve — `cubic-bezier(0.4, 0, 0.6, 1)`, applied to
    /// each half of the fade (`theme.css:440`).
    pub const PULSE: Self = Self::cubic_bezier(0.4, 0.0, 0.6, 1.0);
    /// The rising half of `animate-bounce` — `cubic-bezier(0.8, 0, 1, 1)`,
    /// declared inside the `0%` keyframe, so it governs the segment that
    /// *starts* there. The falling half uses [`Easing::EASE_OUT`].
    pub const BOUNCE_UP: Self = Self::cubic_bezier(0.8, 0.0, 1.0, 1.0);

    /// How far along the value is, given how far along the time is.
    ///
    /// `t` outside `0..=1` is clamped, so an overshooting *input* is never a
    /// way to leave the interval; an overshooting [`Easing::Function`] still
    /// is.
    pub fn sample(self, t: f32) -> f32 {
        match self {
            Easing::Linear => t.clamp(0.0, 1.0),
            // `CubicSegment::ease` clamps its input itself and solves x -> t by
            // Newton-Raphson in at most 8 iterations.
            Easing::Bezier(segment) => segment.ease(t),
            Easing::Function(function) => function.sample_clamped(t),
        }
    }
}

/// What `transition-*`, `duration-*`, `delay-*` and `ease-*` bake into.
///
/// One per entity, held by [`TwStyle`](crate::TwStyle). Tailwind has no
/// per-property duration lists — `transition-colors duration-200` sets one
/// duration for every color — so neither does this.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transition {
    /// The property groups this transition covers. A slot outside them is
    /// written directly, as if there were no transition at all.
    pub properties: PropMask,
    /// How long the value takes to travel, in seconds. Zero is an instant
    /// write, which is what `duration-initial` asks for.
    pub duration: f32,
    /// How long the old value is held before the travel starts, in seconds.
    pub delay: f32,
    /// The timing function applied to progress.
    pub easing: Easing,
}

impl Transition {
    /// Tailwind's defaults: 150ms, no delay, `ease-in-out`
    /// (`--default-transition-duration` / `--default-transition-timing-function`,
    /// `theme.css:492-493`), over bare `transition`'s property list.
    pub const DEFAULT: Self = Self {
        properties: PropMask::DEFAULT,
        duration: 0.15,
        delay: 0.0,
        easing: Easing::EASE_IN_OUT,
    };

    /// Whether a change to `slot` should travel rather than jump.
    ///
    /// Two independent questions: does the class string ask for this slot's
    /// group, and can the slot's value type be interpolated at all. A
    /// `transition-all` over a `BoxShadow` slot answers yes to the first and no
    /// to the second.
    pub const fn covers(&self, slot: Slot) -> bool {
        self.properties.contains(slot.group()) && slot.is_lerpable()
    }
}

/// One slot travelling from one value to another.
///
/// Duration, delay and easing are *not* here: they live on the entity's one
/// [`Transition`], which halves what an in-flight slot costs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tween {
    /// The slot being written every frame while this runs.
    pub slot: Slot,
    /// Where the travel started — the value that was on screen when the tween
    /// was created, *not* necessarily a value any class named.
    pub from: SlotValue,
    /// Where it is going.
    pub to: SlotValue,
    /// Seconds since the tween started, **including** the delay.
    pub elapsed: f32,
}

impl Tween {
    /// A tween that has not started travelling yet.
    pub const fn new(slot: Slot, from: SlotValue, to: SlotValue) -> Self {
        Self {
            slot,
            from,
            to,
            elapsed: 0.0,
        }
    }

    /// How far through the travel this is, in `0..=1`.
    ///
    /// The delay is subtracted first, so it holds [`Tween::from`] rather than
    /// slowing the travel down. A zero duration is fully progressed from the
    /// start, which is what makes `duration-0` an instant write instead of a
    /// division by zero.
    pub fn progress(&self, transition: &Transition) -> f32 {
        if transition.duration <= 0.0 {
            return 1.0;
        }
        ((self.elapsed - transition.delay) / transition.duration).clamp(0.0, 1.0)
    }

    /// The value this tween puts on screen right now.
    pub fn sample(&self, transition: &Transition) -> SlotValue {
        SlotValue::lerp(
            self.from,
            self.to,
            transition.easing.sample(self.progress(transition)),
        )
    }

    /// Whether the travel is over and the tween can be retired.
    pub fn finished(&self, transition: &Transition) -> bool {
        self.elapsed >= transition.delay + transition.duration
    }
}

/// The tweens currently running on one entity, at most one per slot.
///
/// Supplied by `#[require]` on [`TwStyle`](crate::TwStyle) rather than emitted,
/// so it costs nothing in the macro's component tuple. An entity that never
/// transitions carries an empty `Vec`, which never allocates.
#[derive(Component, Default, Clone, Debug)]
pub struct Tweens(Vec<Tween>);

impl Tweens {
    /// The tween running on `slot`, if any.
    pub fn get(&self, slot: Slot) -> Option<&Tween> {
        self.0.iter().find(|tween| tween.slot == slot)
    }

    /// Every tween currently running, in no meaningful order.
    pub fn iter(&self) -> impl Iterator<Item = &Tween> {
        self.0.iter()
    }

    /// How many slots are travelling.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nothing is travelling. The driver's early-out.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Stops every tween where it is. The next cascade decides what happens
    /// next.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Starts `tween`, replacing whatever was running on its slot.
    ///
    /// Replacing rather than stacking is what makes an interrupted transition
    /// retarget: the new tween's `from` is the interrupted one's current
    /// sample, so the value continues from where it visibly is.
    pub(crate) fn upsert(&mut self, tween: Tween) {
        match self
            .0
            .iter_mut()
            .find(|existing| existing.slot == tween.slot)
        {
            Some(existing) => *existing = tween,
            None => self.0.push(tween),
        }
    }

    /// Drops any tween on `slot` — used when a state change resolves a slot to
    /// the value it already holds.
    pub(crate) fn retire(&mut self, slot: Slot) {
        self.0.retain(|tween| tween.slot != slot);
    }

    /// Every tween, mutably, for the driver to advance.
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Tween> {
        self.0.iter_mut()
    }

    /// Drops the tweens that have finished travelling.
    pub(crate) fn retire_finished(&mut self, transition: &Transition) {
        self.0.retain(|tween| !tween.finished(transition));
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::Color;
    use bevy::color::palettes::tailwind as palette;

    use super::*;

    /// The endpoints CSS fixes are exact for every curve, whatever the control
    /// points do in between.
    #[test]
    fn every_curve_starts_at_zero_and_ends_at_one() {
        for easing in [
            Easing::Linear,
            Easing::EASE_IN,
            Easing::EASE_OUT,
            Easing::EASE_IN_OUT,
            Easing::EASE,
            Easing::Function(EaseFunction::SmoothStep),
        ] {
            assert_eq!(easing.sample(0.0), 0.0, "{easing:?} at 0");
            assert_eq!(easing.sample(1.0), 1.0, "{easing:?} at 1");
            // Out-of-range input is clamped rather than extrapolated.
            assert_eq!(easing.sample(-1.0), 0.0, "{easing:?} below 0");
            assert_eq!(easing.sample(2.0), 1.0, "{easing:?} above 1");
        }
    }

    /// The shape of each curve, in the one property that names it: `in` lags
    /// early, `out` leads early, `in-out` does both.
    #[test]
    fn the_named_curves_have_the_shape_their_names_claim() {
        assert_eq!(Easing::Linear.sample(0.25), 0.25);
        assert!(Easing::EASE_IN.sample(0.25) < 0.25);
        assert!(Easing::EASE_OUT.sample(0.25) > 0.25);
        assert!(Easing::EASE_IN_OUT.sample(0.1) < 0.1);
        assert!(Easing::EASE_IN_OUT.sample(0.9) > 0.9);
        // CSS `ease` is a different curve from Tailwind's `ease-in-out`, and
        // `ease-initial` resets to the former.
        assert_ne!(Easing::EASE, Easing::EASE_IN_OUT);
    }

    /// A style lives in `.rodata`, so the whole transition has to survive const
    /// evaluation — including an arbitrary bezier, which is exactly why the
    /// coefficients are precomputed.
    #[test]
    fn a_transition_is_a_const() {
        const ARBITRARY: Transition = Transition {
            properties: PropMask::COLORS,
            duration: 0.25,
            delay: 0.05,
            easing: Easing::cubic_bezier(0.68, -0.55, 0.27, 1.55),
        };
        assert_eq!(ARBITRARY.duration, 0.25);
        assert_eq!(Transition::DEFAULT.duration, 0.15);
        assert_eq!(Transition::DEFAULT.easing, Easing::EASE_IN_OUT);
        assert_eq!(Transition::DEFAULT.properties, PropMask::DEFAULT);
    }

    /// Both halves of `covers`: the class string has to name the slot's group,
    /// *and* the slot's value has to be interpolable.
    #[test]
    fn covers_needs_both_the_group_and_a_lerpable_slot() {
        const COLORS: Transition = Transition {
            properties: PropMask::COLORS,
            ..Transition::DEFAULT
        };
        assert!(COLORS.covers(Slot::Background));
        assert!(COLORS.covers(Slot::OutlineColor));
        assert!(
            !COLORS.covers(Slot::BorderWidthTop),
            "a width is not a color"
        );

        const ALL: Transition = Transition {
            properties: PropMask::ALL,
            ..Transition::DEFAULT
        };
        assert!(ALL.covers(Slot::BorderWidthTop));
        assert!(
            !ALL.covers(Slot::BoxShadow),
            "a shadow stack has no interpolation"
        );
        assert!(!ALL.covers(Slot::ZIndex), "a z-index is discrete");
    }

    #[test]
    fn delay_holds_the_start_value_and_progress_stays_in_range() {
        const DELAYED: Transition = Transition {
            duration: 0.1,
            delay: 0.1,
            ..Transition::DEFAULT
        };
        let mut tween = Tween::new(
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_800)),
            SlotValue::Color(Color::Srgba(palette::SLATE_400)),
        );
        assert_eq!(tween.progress(&DELAYED), 0.0);
        tween.elapsed = 0.05;
        assert_eq!(tween.progress(&DELAYED), 0.0, "still inside the delay");
        assert_eq!(tween.sample(&DELAYED), tween.from);
        tween.elapsed = 0.15;
        assert!((tween.progress(&DELAYED) - 0.5).abs() < 1e-5);
        assert!(!tween.finished(&DELAYED));
        tween.elapsed = 0.2;
        assert_eq!(tween.progress(&DELAYED), 1.0);
        assert!(tween.finished(&DELAYED));
    }

    /// `duration-0` and `duration-initial` both mean "no travel", which has to
    /// be a full progress rather than a division by zero.
    #[test]
    fn a_zero_duration_is_fully_progressed_from_the_start() {
        const INSTANT: Transition = Transition {
            duration: 0.0,
            ..Transition::DEFAULT
        };
        let tween = Tween::new(
            Slot::Background,
            SlotValue::Color(Color::Srgba(palette::SLATE_800)),
            SlotValue::Color(Color::Srgba(palette::SLATE_400)),
        );
        assert_eq!(tween.progress(&INSTANT), 1.0);
        assert!(tween.finished(&INSTANT));
    }

    #[test]
    fn tweens_hold_at_most_one_entry_per_slot() {
        let mut tweens = Tweens::default();
        assert!(tweens.is_empty());
        let value = |shade| SlotValue::Color(Color::Srgba(shade));
        tweens.upsert(Tween::new(
            Slot::Background,
            value(palette::SLATE_800),
            value(palette::SLATE_400),
        ));
        tweens.upsert(Tween::new(
            Slot::TextColor,
            value(palette::SLATE_300),
            value(palette::SLATE_100),
        ));
        assert_eq!(tweens.len(), 2);

        // A second tween on a live slot replaces it rather than stacking.
        tweens.upsert(Tween::new(
            Slot::Background,
            value(palette::SLATE_400),
            value(palette::SLATE_900),
        ));
        assert_eq!(tweens.len(), 2);
        assert_eq!(
            tweens.get(Slot::Background).unwrap().to,
            value(palette::SLATE_900)
        );

        tweens.retire(Slot::Background);
        assert!(tweens.get(Slot::Background).is_none());
        assert_eq!(tweens.len(), 1);
        tweens.clear();
        assert!(tweens.is_empty());
    }
}
