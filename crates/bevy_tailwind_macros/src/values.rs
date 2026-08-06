//! Parsing of Tailwind-style values (spacing scale, fractions, arbitrary
//! values, `calc()` expressions) into concrete lengths.

use proc_macro2::TokenStream;
use quote::quote;

/// A resolved length that maps onto [`bevy::ui::Val`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    Auto,
    Px(f32),
    Percent(f32),
    Vw(f32),
    Vh(f32),
    VMin(f32),
    VMax(f32),
}

impl Length {
    pub fn to_val_tokens(self) -> TokenStream {
        match self {
            Length::Auto => quote!(::bevy::ui::Val::Auto),
            Length::Px(v) => quote!(::bevy::ui::Val::Px(#v)),
            Length::Percent(v) => quote!(::bevy::ui::Val::Percent(#v)),
            Length::Vw(v) => quote!(::bevy::ui::Val::Vw(#v)),
            Length::Vh(v) => quote!(::bevy::ui::Val::Vh(#v)),
            Length::VMin(v) => quote!(::bevy::ui::Val::VMin(#v)),
            Length::VMax(v) => quote!(::bevy::ui::Val::VMax(#v)),
        }
    }

    pub fn negate(self) -> Self {
        match self {
            Length::Auto => Length::Auto,
            Length::Px(v) => Length::Px(-v),
            Length::Percent(v) => Length::Percent(-v),
            Length::Vw(v) => Length::Vw(-v),
            Length::Vh(v) => Length::Vh(-v),
            Length::VMin(v) => Length::VMin(-v),
            Length::VMax(v) => Length::VMax(-v),
        }
    }
}

/// Which viewport axis `screen` refers to for a given property.
#[derive(Clone, Copy)]
pub enum ScreenAxis {
    X,
    Y,
}

/// Keywords a particular utility family accepts on top of plain lengths.
#[derive(Clone, Copy, Default)]
pub struct LengthOpts {
    pub allow_auto: bool,
    pub allow_full: bool,
    pub allow_fraction: bool,
    pub screen: Option<ScreenAxis>,
}

impl LengthOpts {
    pub const SPACING: Self = Self {
        allow_auto: false,
        allow_full: false,
        allow_fraction: false,
        screen: None,
    };

    pub const MARGIN: Self = Self {
        allow_auto: true,
        ..Self::SPACING
    };

    pub const INSET: Self = Self {
        allow_auto: true,
        allow_full: true,
        allow_fraction: true,
        screen: None,
    };

    pub const SIZE: Self = Self {
        allow_auto: true,
        allow_full: true,
        allow_fraction: true,
        screen: None,
    };

    pub const fn with_screen(self, axis: ScreenAxis) -> Self {
        Self {
            screen: Some(axis),
            ..self
        }
    }
}

/// Parses a plain non-negative decimal number (digits and at most one `.`).
pub fn parse_number(token: &str) -> Option<f32> {
    if token.is_empty()
        || !token.chars().all(|c| c.is_ascii_digit() || c == '.')
        || token.chars().filter(|&c| c == '.').count() > 1
    {
        return None;
    }
    token.parse().ok()
}

/// Parses a value from the Tailwind spacing scale into pixels.
///
/// One spacing unit is the theme's `--spacing`, defaulting to Tailwind's
/// `0.25rem` = 4px (`p-4` = 16px); `px` is one pixel either way.
pub fn parse_scale(token: &str) -> Option<f32> {
    if token == "px" {
        return Some(1.0);
    }
    let unit = match crate::theme::spacing() {
        Some(Ok(unit)) => unit,
        // The class fails, and `invalid_value` names the broken token.
        Some(Err(_)) => return None,
        None => 4.0,
    };
    parse_number(token).map(|n| n * unit)
}

/// Parses a fraction like `1/2` into a percentage.
pub fn parse_fraction(token: &str) -> Option<f32> {
    let (a, b) = token.split_once('/')?;
    let a = parse_number(a)?;
    let b = parse_number(b)?;
    if b == 0.0 {
        return None;
    }
    Some(a / b * 100.0)
}

/// Returns the contents of an arbitrary value (`[32px]` -> `32px`).
pub fn arbitrary(token: &str) -> Option<&str> {
    token.strip_prefix('[')?.strip_suffix(']')
}

/// Parses a CSS-ish length inside an arbitrary value: `13px`, `50%`, `2vw`,
/// `1.5rem` (1rem = 16px), a bare number (treated as pixels), or a `calc()`
/// expression that folds to one of those.
pub fn parse_css_length(s: &str) -> Option<Length> {
    if s.starts_with("calc(") {
        return parse_calc(s).ok();
    }
    if let Some(v) = s.strip_suffix("px") {
        return parse_number(v).map(Length::Px);
    }
    if let Some(v) = s.strip_suffix('%') {
        return parse_number(v).map(Length::Percent);
    }
    if let Some(v) = s.strip_suffix("vw") {
        return parse_number(v).map(Length::Vw);
    }
    if let Some(v) = s.strip_suffix("vh") {
        return parse_number(v).map(Length::Vh);
    }
    if let Some(v) = s.strip_suffix("vmin") {
        return parse_number(v).map(Length::VMin);
    }
    if let Some(v) = s.strip_suffix("vmax") {
        return parse_number(v).map(Length::VMax);
    }
    if let Some(v) = s.strip_suffix("rem") {
        return parse_number(v).map(|n| Length::Px(n * 16.0));
    }
    parse_number(s).map(Length::Px)
}

/// Parses the value part of a length-valued utility (`4`, `px`, `full`,
/// `auto`, `screen`, `1/2`, `[32px]`) according to `opts`.
pub fn parse_length(value: &str, opts: LengthOpts) -> Option<Length> {
    if opts.allow_auto && value == "auto" {
        return Some(Length::Auto);
    }
    if opts.allow_full && value == "full" {
        return Some(Length::Percent(100.0));
    }
    if value == "screen" {
        return match opts.screen {
            Some(ScreenAxis::X) => Some(Length::Vw(100.0)),
            Some(ScreenAxis::Y) => Some(Length::Vh(100.0)),
            None => None,
        };
    }
    if let Some(inner) = arbitrary(value) {
        return parse_css_length(inner);
    }
    // `--spacing-*` theme tokens name their own steps (`--spacing-big`
    // enables `p-big`, `w-big`, ...) and shadow the numeric scale.
    if let Some(resolved) = crate::theme::token(&format!("spacing-{value}")) {
        return resolved.ok().as_deref().and_then(parse_css_length);
    }
    if let Some(px) = parse_scale(value) {
        return Some(Length::Px(px));
    }
    if opts.allow_fraction
        && let Some(pct) = parse_fraction(value)
    {
        return Some(Length::Percent(pct));
    }
    None
}

/// The unit a `calc()` operand carries. `Scalar` is a bare number: inside the
/// expression it only multiplies and divides (as in CSS), but a scalar-only
/// *result* means pixels, the same as `w-[5]` does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum CalcUnit {
    Scalar,
    Px,
    Percent,
    Vw,
    Vh,
    VMin,
    VMax,
}

impl CalcUnit {
    fn name(self) -> &'static str {
        match self {
            CalcUnit::Scalar => "a plain number",
            CalcUnit::Px => "`px`",
            CalcUnit::Percent => "`%`",
            CalcUnit::Vw => "`vw`",
            CalcUnit::Vh => "`vh`",
            CalcUnit::VMin => "`vmin`",
            CalcUnit::VMax => "`vmax`",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum CalcToken {
    Num(f32, CalcUnit),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
}

/// Parses a `calc(...)` expression and folds it to a single length at compile
/// time.
///
/// Only expressions that reduce to one unit can fold -- `calc(100% - 2rem)`
/// has no [`bevy::ui::Val`] to become, since `Val` holds a single unit -- so a
/// mix is a specific error rather than a silent misparse. `rem` folds into
/// pixels at 16px/rem, like everywhere else. Underscores read as spaces,
/// Tailwind's convention for arbitrary values (`w-[calc(100%_-_25%)]`).
pub fn parse_calc(s: &str) -> Result<Length, String> {
    let inner = s
        .strip_prefix("calc(")
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(|| "malformed calc() expression".to_string())?;
    let tokens = lex_calc(inner)?;
    let mut parser = CalcParser {
        tokens: &tokens,
        i: 0,
    };
    let (value, unit) = parser.expr()?;
    if parser.i != tokens.len() {
        return Err("malformed calc() expression".to_string());
    }
    Ok(match unit {
        CalcUnit::Scalar | CalcUnit::Px => Length::Px(value),
        CalcUnit::Percent => Length::Percent(value),
        CalcUnit::Vw => Length::Vw(value),
        CalcUnit::Vh => Length::Vh(value),
        CalcUnit::VMin => Length::VMin(value),
        CalcUnit::VMax => Length::VMax(value),
    })
}

fn lex_calc(s: &str) -> Result<Vec<CalcToken>, String> {
    let bytes = s.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            // Class strings cannot contain spaces, so Tailwind spells them `_`.
            b' ' | b'_' | b'\t' => i += 1,
            b'+' => {
                tokens.push(CalcToken::Plus);
                i += 1;
            }
            b'-' => {
                tokens.push(CalcToken::Minus);
                i += 1;
            }
            b'*' => {
                tokens.push(CalcToken::Star);
                i += 1;
            }
            b'/' => {
                tokens.push(CalcToken::Slash);
                i += 1;
            }
            b'(' => {
                tokens.push(CalcToken::Open);
                i += 1;
            }
            b')' => {
                tokens.push(CalcToken::Close);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                let number = parse_number(&s[start..i])
                    .ok_or_else(|| format!("bad number `{}` in calc()", &s[start..i]))?;
                let unit_start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'%') {
                    i += 1;
                }
                let (value, unit) = match &s[unit_start..i] {
                    "" => (number, CalcUnit::Scalar),
                    "px" => (number, CalcUnit::Px),
                    "%" => (number, CalcUnit::Percent),
                    "vw" => (number, CalcUnit::Vw),
                    "vh" => (number, CalcUnit::Vh),
                    "vmin" => (number, CalcUnit::VMin),
                    "vmax" => (number, CalcUnit::VMax),
                    "rem" => (number * 16.0, CalcUnit::Px),
                    other => return Err(format!("unsupported unit `{other}` in calc()")),
                };
                tokens.push(CalcToken::Num(value, unit));
            }
            // The only word allowed mid-expression is a nested `calc(`, which
            // is just parentheses.
            _ if s[i..].starts_with("calc(") => {
                tokens.push(CalcToken::Open);
                i += 5;
            }
            other => return Err(format!("unexpected `{}` in calc()", other as char)),
        }
    }
    Ok(tokens)
}

struct CalcParser<'a> {
    tokens: &'a [CalcToken],
    i: usize,
}

impl CalcParser<'_> {
    fn next(&mut self) -> Option<CalcToken> {
        let token = self.tokens.get(self.i).copied();
        self.i += token.is_some() as usize;
        token
    }

    fn peek(&self) -> Option<CalcToken> {
        self.tokens.get(self.i).copied()
    }

    fn expr(&mut self) -> Result<(f32, CalcUnit), String> {
        let (mut value, unit) = self.term()?;
        while let Some(op @ (CalcToken::Plus | CalcToken::Minus)) = self.peek() {
            self.i += 1;
            let (rhs, rhs_unit) = self.term()?;
            if unit != rhs_unit {
                return Err(format!(
                    "calc() mixes {} and {}; bevy's `Val` holds a single unit, so only \
                     same-unit arithmetic can be folded at compile time",
                    unit.name(),
                    rhs_unit.name()
                ));
            }
            match op {
                CalcToken::Plus => value += rhs,
                _ => value -= rhs,
            }
        }
        Ok((value, unit))
    }

    fn term(&mut self) -> Result<(f32, CalcUnit), String> {
        let (mut value, mut unit) = self.factor()?;
        while let Some(op @ (CalcToken::Star | CalcToken::Slash)) = self.peek() {
            self.i += 1;
            let (rhs, rhs_unit) = self.factor()?;
            match op {
                CalcToken::Star => match (unit, rhs_unit) {
                    (_, CalcUnit::Scalar) => value *= rhs,
                    (CalcUnit::Scalar, _) => {
                        value *= rhs;
                        unit = rhs_unit;
                    }
                    _ => {
                        return Err(
                            "calc() multiplies two lengths; one side must be a plain number"
                                .to_string(),
                        );
                    }
                },
                _ => {
                    if rhs_unit != CalcUnit::Scalar {
                        return Err(
                            "calc() divides by a length; the divisor must be a plain number"
                                .to_string(),
                        );
                    }
                    if rhs == 0.0 {
                        return Err("calc() divides by zero".to_string());
                    }
                    value /= rhs;
                }
            }
        }
        Ok((value, unit))
    }

    fn factor(&mut self) -> Result<(f32, CalcUnit), String> {
        match self.next() {
            Some(CalcToken::Plus) => self.factor(),
            Some(CalcToken::Minus) => {
                let (value, unit) = self.factor()?;
                Ok((-value, unit))
            }
            Some(CalcToken::Num(value, unit)) => Ok((value, unit)),
            Some(CalcToken::Open) => {
                let result = self.expr()?;
                match self.next() {
                    Some(CalcToken::Close) => Ok(result),
                    _ => Err("missing `)` in calc()".to_string()),
                }
            }
            _ => Err("malformed calc() expression".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_folds_same_unit_arithmetic() {
        for (expression, expected) in [
            ("calc(1rem+4px)", Length::Px(20.0)),
            ("calc(100%/3)", Length::Percent(100.0 / 3.0)),
            ("calc(100%_-_25%)", Length::Percent(75.0)),
            ("calc(2*16px)", Length::Px(32.0)),
            ("calc(16px*2)", Length::Px(32.0)),
            ("calc((1+2)*4px)", Length::Px(12.0)),
            ("calc(100vw-10vw)", Length::Vw(90.0)),
            ("calc(1px+calc(2px*2))", Length::Px(5.0)),
            // A scalar-only result is pixels, like every other bare number.
            ("calc(3*4)", Length::Px(12.0)),
            ("calc(-4px+10px)", Length::Px(6.0)),
            ("calc(10px/4)", Length::Px(2.5)),
            ("calc(1.5rem)", Length::Px(24.0)),
        ] {
            assert_eq!(parse_calc(expression), Ok(expected), "{expression}");
        }
    }

    #[test]
    fn calc_rejects_what_val_cannot_hold() {
        let error = parse_calc("calc(100%-2rem)").unwrap_err();
        assert!(error.contains("`%`") && error.contains("`px`"), "{error}");
        assert!(error.contains("single unit"), "{error}");

        let error = parse_calc("calc(1px+2)").unwrap_err();
        assert!(error.contains("a plain number"), "{error}");

        assert!(
            parse_calc("calc(2px*3px)")
                .unwrap_err()
                .contains("plain number")
        );
        assert!(parse_calc("calc(4/2px)").unwrap_err().contains("divisor"));
        assert!(parse_calc("calc(1px/0)").unwrap_err().contains("zero"));
        assert!(parse_calc("calc(1px+)").is_err());
        assert!(parse_calc("calc()").is_err());
        assert!(parse_calc("calc(1qx)").unwrap_err().contains("unit"));
        assert!(parse_calc("calc(1..2px)").unwrap_err().contains("number"));
        assert!(parse_calc("calc(50% extra)").is_err());
    }

    #[test]
    fn calc_reaches_lengths_through_the_arbitrary_path() {
        assert_eq!(
            parse_length("[calc(100%/4)]", LengthOpts::SIZE),
            Some(Length::Percent(25.0))
        );
        assert_eq!(parse_css_length("calc(1rem+2px)"), Some(Length::Px(18.0)));
        assert_eq!(parse_css_length("calc(100%-2rem)"), None);
    }
}
