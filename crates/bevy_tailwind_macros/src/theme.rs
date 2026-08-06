//! Compile-time theme tokens from a `tailwind.theme.css` file at the root of
//! the crate invoking the macro (next to its `Cargo.toml`).
//!
//! The file is ordinary CSS -- `@theme { --color-primary: #38bdf8; }`, the same
//! custom properties under `:root`, or a preset file copied in wholesale. The
//! parser reads only `--name: value;` declarations and ignores every selector
//! and at-rule around them, so real-world preset CSS drops in unchanged.
//! Tokens named `--color-*` become utility colors: `--color-primary` enables
//! `bg-primary`, `text-primary`, `border-primary/50`, and the rest.
//! `--text-*` tokens shadow and extend the font-size presets, `--radius-*`
//! (and bare `--radius`) the `rounded-*` presets, `--aspect-*`,
//! `--font-weight-*` and `--ease-*` theirs; `--spacing` rescales the
//! numeric scale and `--spacing-*` names its own steps; the
//! `--default-transition-*` pair replaces the transition defaults.
//!
//! Values may be hex, `rgb()`/`rgba()`, `hsl()`/`hsla()`, `oklch()`, or a
//! `var(--other)` reference resolved through the file -- a chain that dead-ends
//! on a built-in name (`var(--color-sky-500)`) falls through to the palette.
//! Everything folds to a concrete sRGB constant at expansion time; nothing of
//! this exists at runtime.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::color::{ColorKind, builtin_color, parse_hex};

pub const FILE_NAME: &str = "tailwind.theme.css";

struct Theme {
    /// Utility color name (without the `--color-` prefix) to its resolution --
    /// `Err` keeps the reason a declaration could not be resolved, so the
    /// class that names it can say why instead of a bare "invalid value".
    colors: HashMap<String, Result<ColorKind, String>>,
    /// Every raw `--name: value` declaration, for the non-color tokens
    /// (`--text-*`, `--spacing-*`, `--ease-*`, ...), which resolve on demand.
    props: HashMap<String, String>,
    /// Absolute path of the file, for the `include_bytes!` rebuild tie.
    path: String,
}

thread_local! {
    /// Whether the current expansion resolved a theme token. `expand` reads
    /// this to decide whether to tie the call site to the file.
    static USED: Cell<bool> = const { Cell::new(false) };
}

/// Looks up a utility color name (`primary`, `brand-500`) in the theme.
pub fn lookup(name: &str) -> Option<ColorKind> {
    let kind = current()?.colors.get(name)?.clone().ok()?;
    USED.set(true);
    Some(kind)
}

/// Why `name` failed to resolve, if it names a theme token whose declaration
/// the theme could not make sense of. For error messages only.
pub fn error_for(name: &str) -> Option<String> {
    current()?.colors.get(name)?.clone().err()
}

/// Call at the start of an expansion, so a flag left over from an earlier one
/// on this thread cannot leak in.
pub fn reset_used() {
    USED.set(false);
}

/// The theme file's absolute path, if this expansion resolved a token from
/// it. The macro emits an `include_bytes!` of the path so that editing the
/// file rebuilds exactly the call sites that depend on it. Clears the flag.
pub fn take_used() -> Option<String> {
    USED.replace(false)
        .then(|| current().map(|theme| theme.path.clone()))
        .flatten()
}

fn current() -> Option<Arc<Theme>> {
    // Keyed by manifest dir rather than a bare OnceLock: rustc runs one
    // process per crate, but rust-analyzer keeps a single proc-macro server
    // alive across the whole workspace, and one crate's theme must not leak
    // into another's expansion there.
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Theme>>>>> = OnceLock::new();
    let dir = std::env::var_os("CARGO_MANIFEST_DIR")?;
    let path = Path::new(&dir).join(FILE_NAME);
    CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .entry(path.clone())
        .or_insert_with(|| {
            let css = std::fs::read_to_string(&path).ok()?;
            let props = parse_custom_properties(&css);
            Some(Arc::new(Theme {
                colors: resolve_colors(&props),
                props,
                path: path.to_string_lossy().into_owned(),
            }))
        })
        .clone()
}

/// A theme token by full key: `Some` iff the file declares `--{key}`,
/// carrying its value with every `var()` reference substituted -- or the
/// reason substitution failed. Marks the theme used, for the rebuild tie.
pub fn token(key: &str) -> Option<Result<String, String>> {
    let theme = current()?;
    if !theme.props.contains_key(key) {
        return None;
    }
    USED.set(true);
    Some(chase_value(&theme.props, key, 0))
}

/// The `--spacing` base unit in pixels, if the file declares one. `p-4` is
/// 4 x this; without the token the scale stays Tailwind's 0.25rem = 4px.
pub fn spacing() -> Option<Result<f32, String>> {
    Some(token("spacing")?.and_then(|value| spacing_unit(&value)))
}

fn spacing_unit(value: &str) -> Result<f32, String> {
    match crate::values::parse_css_length(value) {
        Some(crate::values::Length::Px(px)) if px > 0.0 => Ok(px),
        _ => Err(format!(
            "`--spacing` in {FILE_NAME} must be a positive px or rem length, not `{value}`"
        )),
    }
}

/// The declared value of `--{key}` with every `var()` substituted,
/// recursively. Depth-limited so cycles surface as errors instead of hangs.
fn chase_value(props: &HashMap<String, String>, key: &str, depth: u32) -> Result<String, String> {
    if depth > 8 {
        return Err(format!(
            "`--{key}` is a circular var() chain in {FILE_NAME}"
        ));
    }
    let value = props
        .get(key)
        .ok_or_else(|| format!("`--{key}` is not defined in {FILE_NAME}"))?;
    substitute_vars(props, value, depth)
}

/// Replaces each `var(--target[, fallback])` in `value` with the target's
/// chased value -- or the fallback when the target is not declared. This is
/// what lets a preset's derived tokens (`calc(var(--radius) - 4px)`) fold.
fn substitute_vars(
    props: &HashMap<String, String>,
    value: &str,
    depth: u32,
) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = value;
    while let Some(position) = rest.find("var(") {
        out.push_str(&rest[..position]);
        let inner_start = position + 4;
        let inner_end = matching_paren(&rest[inner_start..])
            .ok_or_else(|| format!("unbalanced `var(` in `{value}` in {FILE_NAME}"))?
            + inner_start;
        let inner = &rest[inner_start..inner_end];
        let (target, fallback) = match inner.split_once(',') {
            Some((target, fallback)) => (target.trim(), Some(fallback.trim())),
            None => (inner.trim(), None),
        };
        let Some(target) = target.strip_prefix("--") else {
            return Err(format!("malformed reference `var({inner})` in {FILE_NAME}"));
        };
        match (props.contains_key(target), fallback) {
            (false, Some(fallback)) => out.push_str(&substitute_vars(props, fallback, depth + 1)?),
            _ => out.push_str(&chase_value(props, target, depth + 1)?),
        }
        rest = &rest[inner_end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Index of the `)` closing the parenthesis just before `s`, minding nesting.
fn matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, byte) in s.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' if depth == 0 => return Some(i),
            b')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Every `--name: value` declaration in the file, keyed without the leading
/// `--`. Selectors, at-rules and nesting are ignored; the last declaration of
/// a name wins, as in CSS.
fn parse_custom_properties(css: &str) -> HashMap<String, String> {
    let css = strip_comments(css);
    let mut props = HashMap::new();
    for chunk in css.split(';') {
        // Anything before the last brace is selector or at-rule text.
        let declaration = chunk.rsplit(['{', '}']).next().unwrap_or("").trim();
        if let Some(rest) = declaration.strip_prefix("--")
            && let Some((name, value)) = rest.split_once(':')
        {
            props.insert(name.trim().to_string(), value.trim().to_string());
        }
    }
    props
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .split_once("*/")
            .map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    out
}

fn resolve_colors(props: &HashMap<String, String>) -> HashMap<String, Result<ColorKind, String>> {
    props
        .keys()
        .filter_map(|key| key.strip_prefix("color-"))
        .map(|name| {
            (
                name.to_string(),
                resolve(props, &format!("color-{name}"), 0),
            )
        })
        .collect()
}

fn resolve(props: &HashMap<String, String>, key: &str, depth: u32) -> Result<ColorKind, String> {
    if depth > 8 {
        return Err(format!(
            "`--{key}` is a circular var() chain in {FILE_NAME}"
        ));
    }
    let Some(value) = props.get(key) else {
        // A var() target the file does not define falls through to the
        // built-in utility colors, so `var(--color-sky-500)` works without
        // restating the palette.
        return key
            .strip_prefix("color-")
            .and_then(builtin_color)
            .ok_or_else(|| {
                format!("`--{key}` is not defined in {FILE_NAME} and is not a built-in color")
            });
    };
    let value = value.trim();
    if let Some(inner) = value.strip_prefix("var(").and_then(|r| r.strip_suffix(')')) {
        // `var(--x, fallback)`: the fallback is for browsers that may miss the
        // property; here the file is the whole world, so only the target counts.
        let target = inner.split(',').next().unwrap_or("").trim();
        let Some(target) = target.strip_prefix("--") else {
            return Err(format!(
                "malformed reference `{value}` for `--{key}` in {FILE_NAME}"
            ));
        };
        return resolve(props, target, depth + 1);
    }
    parse_color_value(value)
        .ok_or_else(|| format!("unsupported color value `{value}` for `--{key}` in {FILE_NAME}"))
}

fn parse_color_value(value: &str) -> Option<ColorKind> {
    if value.starts_with('#') {
        return parse_hex(value);
    }
    let function = |name: &str| {
        value
            .strip_prefix(name)?
            .strip_prefix('(')?
            .strip_suffix(')')
    };
    if let Some(inner) = function("rgb").or_else(|| function("rgba")) {
        let ([r, g, b], alpha) = color_args(inner)?;
        let channel = |v: f32| (0.0..=255.0).contains(&v).then_some(v / 255.0);
        return Some(ColorKind::Custom {
            r: channel(r)?,
            g: channel(g)?,
            b: channel(b)?,
            a: alpha.unwrap_or(1.0),
        });
    }
    if let Some(inner) = function("hsl").or_else(|| function("hsla")) {
        let ([h, s, l], alpha) = color_args(inner)?;
        let (r, g, b) = hsl_to_srgb(h, s, l);
        return Some(ColorKind::Custom {
            r,
            g,
            b,
            a: alpha.unwrap_or(1.0),
        });
    }
    if let Some(inner) = function("oklch") {
        let ([l, c, h], alpha) = color_args(inner)?;
        let (r, g, b) = oklch_to_srgb(l, c, h);
        return Some(ColorKind::Custom {
            r,
            g,
            b,
            a: alpha.unwrap_or(1.0),
        });
    }
    None
}

/// Splits a color function's arguments -- modern (`59 130 246 / 0.5`) or
/// legacy (`59, 130, 246, 0.5`) syntax -- into three components and an
/// optional alpha. `%` scales to 0-1 and `deg` is dropped, so each component
/// comes back as the number its function expects.
fn color_args(inner: &str) -> Option<([f32; 3], Option<f32>)> {
    let (main, alpha) = match inner.split_once('/') {
        Some((main, alpha)) => (main, Some(alpha)),
        None => (inner, None),
    };
    let mut parts = main
        .split([',', ' '])
        .filter(|part| !part.is_empty())
        .map(component);
    let components = [parts.next()??, parts.next()??, parts.next()??];
    let alpha = match (parts.next(), alpha) {
        // A fourth comma-separated argument is the legacy-syntax alpha.
        (Some(fourth), None) => Some(fourth?),
        (None, Some(alpha)) => Some(component(alpha)?),
        (None, None) => None,
        _ => return None,
    };
    parts.next().is_none().then_some((components, alpha))
}

fn component(part: &str) -> Option<f32> {
    let part = part.trim();
    if let Some(percent) = part.strip_suffix('%') {
        return percent.trim().parse::<f32>().ok().map(|v| v / 100.0);
    }
    part.strip_suffix("deg").unwrap_or(part).parse().ok()
}

fn hsl_to_srgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}

/// Oklch -> sRGB, per Björn Ottosson's reference conversion. Out-of-gamut
/// channels clamp, which is what browsers render for such tokens too.
fn oklch_to_srgb(l: f32, c: f32, h: f32) -> (f32, f32, f32) {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let b = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    (gamma(r), gamma(g), gamma(b))
}

fn gamma(linear: f32) -> f32 {
    let linear = linear.clamp(0.0, 1.0);
    if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(css: &str) -> HashMap<String, Result<ColorKind, String>> {
        resolve_colors(&parse_custom_properties(css))
    }

    fn custom(kind: &Result<ColorKind, String>) -> (f32, f32, f32, f32) {
        match kind {
            Ok(ColorKind::Custom { r, g, b, a }) => (*r, *g, *b, *a),
            other => panic!("not a custom color: {other:?}"),
        }
    }

    fn assert_close(actual: (f32, f32, f32, f32), expected: (u8, u8, u8), a: f32) {
        let (r, g, b) = (
            f32::from(expected.0) / 255.0,
            f32::from(expected.1) / 255.0,
            f32::from(expected.2) / 255.0,
        );
        // Two 8-bit steps of slack: the reference values are themselves
        // rounded conversions.
        for (channel, expected) in [(actual.0, r), (actual.1, g), (actual.2, b), (actual.3, a)] {
            assert!(
                (channel - expected).abs() < 2.5 / 255.0,
                "{actual:?} vs {expected}"
            );
        }
    }

    #[test]
    fn declarations_survive_selectors_comments_and_nesting() {
        let colors = resolved(
            "/* a preset, pasted wholesale */\n\
             @theme inline {\n  --color-primary: #38bdf8;\n}\n\
             :root, .dark--mode {\n  --color-flat: #102030;\n  --radius: 4px;\n}\n\
             --color-loose: #ffffff80;",
        );
        assert_eq!(
            colors["primary"],
            Ok(ColorKind::Hex {
                r: 0x38,
                g: 0xbd,
                b: 0xf8,
                a: None
            })
        );
        assert!(colors.contains_key("flat") && colors.contains_key("loose"));
        // Non-color tokens are var() targets, not utility colors.
        assert!(!colors.contains_key("radius"));
    }

    #[test]
    fn var_chains_resolve_through_the_file_and_into_the_palette() {
        let colors = resolved(
            "--brand: #ff8800;\n\
             --color-primary: var(--brand);\n\
             --color-accent: var(--color-primary);\n\
             --color-link: var(--color-sky-500);\n\
             --color-ghost: var(--color-white);",
        );
        let brand = Ok(ColorKind::Hex {
            r: 0xff,
            g: 0x88,
            b: 0x00,
            a: None,
        });
        assert_eq!(colors["primary"], brand);
        assert_eq!(colors["accent"], brand);
        assert_eq!(colors["link"], Ok(ColorKind::Palette("SKY_500".into())));
        assert_eq!(colors["ghost"], Ok(ColorKind::White));
    }

    #[test]
    fn unresolvable_declarations_keep_their_reason() {
        let colors = resolved(
            "--color-spin: var(--color-loop);\n--color-loop: var(--color-spin);\n\
             --color-mixed: color-mix(in oklab, red, blue);\n\
             --color-gone: var(--nowhere);",
        );
        assert!(colors["spin"].as_ref().unwrap_err().contains("circular"));
        assert!(colors["mixed"].as_ref().unwrap_err().contains("color-mix"));
        assert!(colors["gone"].as_ref().unwrap_err().contains("not defined"));
    }

    #[test]
    fn length_tokens_chase_vars_including_inside_calc() {
        let props = parse_custom_properties(
            "--radius: 6px;\n\
             --radius-derived: calc(var(--radius) + 2px);\n\
             --pad: var(--missing, 0.5rem);\n\
             --a: var(--b);\n--b: var(--a);",
        );
        assert_eq!(
            chase_value(&props, "radius-derived", 0).unwrap(),
            "calc(6px + 2px)"
        );
        assert_eq!(chase_value(&props, "pad", 0).unwrap(), "0.5rem");
        assert!(
            chase_value(&props, "a", 0)
                .unwrap_err()
                .contains("circular")
        );
        assert!(
            chase_value(&props, "nope", 0)
                .unwrap_err()
                .contains("not defined")
        );
    }

    #[test]
    fn the_spacing_unit_is_a_positive_pixel_length() {
        assert_eq!(spacing_unit("0.25rem"), Ok(4.0));
        assert_eq!(spacing_unit("3px"), Ok(3.0));
        assert_eq!(spacing_unit("calc(0.25rem/2)"), Ok(2.0));
        assert!(spacing_unit("50%").is_err());
        assert!(spacing_unit("0px").is_err());
        assert!(spacing_unit("auto").is_err());
    }

    #[test]
    fn rgb_hsl_and_oklch_fold_to_srgb() {
        let colors = resolved(
            "--color-legacy: rgba(59, 130, 246, 0.5);\n\
             --color-modern: rgb(59 130 246 / 50%);\n\
             --color-blue-hsl: hsl(217deg 91% 60%);\n\
             --color-blue-oklch: oklch(0.6231 0.188 259.81);\n\
             --color-white-oklch: oklch(100% 0 0);\n\
             --color-bad: rgb(300 0 0);",
        );
        // Tailwind blue-500 (#3b82f6) written four ways.
        for name in ["legacy", "modern", "blue-hsl", "blue-oklch"] {
            let alpha = if name.starts_with("blue") { 1.0 } else { 0.5 };
            assert_close(custom(&colors[name]), (0x3b, 0x82, 0xf6), alpha);
        }
        assert_close(custom(&colors["white-oklch"]), (0xff, 0xff, 0xff), 1.0);
        assert!(colors["bad"].is_err());
    }
}
