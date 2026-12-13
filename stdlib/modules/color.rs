// SPDX-License-Identifier: GPL-3.0-only
//! Colors for terminal output, textures and Lantern frames. Keep the source
//! color until conversion to a specific display format is requested.
use super::RvList;
use pastel::{
    ansi::{AnsiColor, Brush, Mode, Style},
    named::NAMED_COLORS,
    ColorblindnessType, Format, Fraction, LCh, Lab, OkLCh, OkLab, HSLA, RGBA,
};
use std::sync::Arc;

pub use pastel::Color as Value;

pub async fn rv_parse(text: String) -> Result<Value, String> {
    text.parse().map_err(|_| format!("invalid color: {text}"))
}

pub async fn rv_rgb(red: u64, green: u64, blue: u64) -> Value {
    Value::from_rgb(
        red.min(255) as u8,
        green.min(255) as u8,
        blue.min(255) as u8,
    )
}

pub async fn rv_gray(lightness: f64) -> Value {
    Value::graytone(lightness)
}

pub async fn rv_from_rgb(rgb: u64) -> Value {
    Value::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub async fn rv_from_rgba(rgba: u64) -> Value {
    Value::from_rgba(
        (rgba >> 24) as u8,
        (rgba >> 16) as u8,
        (rgba >> 8) as u8,
        (rgba & 255) as f64 / 255.0,
    )
}

pub async fn rv_packed(value: Value) -> u64 {
    u64::from(value.to_u32())
}

pub async fn rv_packed_rgba(value: Value) -> u64 {
    u64::from(value.to_u32()) << 8 | (255.0 * value.to_rgba().alpha).round() as u64
}

#[derive(Clone)]
pub struct Components {
    pub p_first: f64,
    pub p_second: f64,
    pub p_third: f64,
    pub p_alpha: f64,
}

pub async fn rv_components(value: Value, space: String) -> Result<Components, String> {
    let (p_first, p_second, p_third) = match space.to_ascii_lowercase().as_str() {
        "rgb" => {
            let c = value.to_rgba();
            (f64::from(c.r), f64::from(c.g), f64::from(c.b))
        }
        "rgb-float" => {
            let c = value.to_rgba_float();
            (c.r, c.g, c.b)
        }
        "hsl" => {
            let c = value.to_hsla();
            (c.h, c.s, c.l)
        }
        "hsv" => {
            let c = value.to_hsva();
            (c.h, c.s, c.v)
        }
        "lab" => {
            let c = value.to_lab();
            (c.l, c.a, c.b)
        }
        "lch" => {
            let c = value.to_lch();
            (c.l, c.c, c.h)
        }
        "oklab" => {
            let c = value.to_oklab();
            (c.l, c.a, c.b)
        }
        "oklch" => {
            let c = value.to_oklch();
            (c.l, c.c, c.h)
        }
        "xyz" => {
            let c = value.to_xyz();
            (c.x, c.y, c.z)
        }
        "lms" => {
            let c = value.to_lms();
            (c.l, c.m, c.s)
        }
        _ => return Err(format!("unknown color space: {space}")),
    };
    Ok(Components {
        p_first,
        p_second,
        p_third,
        p_alpha: value.to_hsla().alpha,
    })
}

pub async fn rv_make(space: String, x: f64, y: f64, z: f64, alpha: f64) -> Result<Value, String> {
    if ![x, y, z, alpha].into_iter().all(f64::is_finite) {
        return Err("expected finite color components".into());
    }
    Ok(match space.to_ascii_lowercase().as_str() {
        "rgb" => Value::from_rgba(x as u8, y as u8, z as u8, alpha),
        "rgb-float" => Value::from_rgba_float(x, y, z, alpha),
        "hsl" => Value::from_hsla(x, y, z, alpha),
        "hsv" => Value::from_hsva(x, y, z, alpha),
        "lab" => Value::from_lab(x, y, z, alpha),
        "lch" => Value::from_lch(x, y, z, alpha),
        "oklab" => Value::from_oklab(x, y, z, alpha),
        "oklch" => Value::from_oklch(x, y, z, alpha),
        "xyz" => Value::from_xyz(x, y, z, alpha),
        "lms" => Value::from_lms(x, y, z, alpha),
        _ => return Err(format!("unknown color space: {space}")),
    })
}

pub async fn rv_hex(value: Value) -> String {
    value.to_rgb_hex_string(true)
}

pub async fn rv_format(value: Value, space: String, compact: bool) -> Result<String, String> {
    let style = if compact {
        Format::NoSpaces
    } else {
        Format::Spaces
    };
    Ok(match space.to_ascii_lowercase().as_str() {
        "hex" => value.to_rgb_hex_string(!compact),
        "rgb" => value.to_rgb_string(style),
        "rgb-float" => value.to_rgb_float_string(style),
        "hsl" => value.to_hsl_string(style),
        "hsv" => value.to_hsv_string(style),
        "lab" => value.to_lab_string(style),
        "lch" => value.to_lch_string(style),
        "oklab" => value.to_oklab_string(style),
        "oklch" => value.to_oklch_string(style),
        "cmyk" => value.to_cmyk_string(style),
        _ => return Err(format!("unknown color format: {space}")),
    })
}

pub async fn rv_luminance(value: Value) -> f64 {
    value.luminance()
}
pub async fn rv_brightness(value: Value) -> f64 {
    value.brightness()
}
pub async fn rv_contrast(first: Value, second: Value) -> f64 {
    first.contrast_ratio(&second)
}
pub async fn rv_text_color(background: Value) -> Value {
    background.text_color()
}
pub async fn rv_composite(backdrop: Value, source: Value) -> Value {
    backdrop.composite(&source)
}
pub async fn rv_rotate(value: Value, degrees: f64) -> Value {
    value.rotate_hue(degrees)
}
pub async fn rv_complement(value: Value) -> Value {
    value.complementary()
}
pub async fn rv_grayscale(value: Value) -> Value {
    value.to_gray()
}
pub async fn rv_lighten(value: Value, amount: f64) -> Value {
    value.lighten(amount)
}
pub async fn rv_darken(value: Value, amount: f64) -> Value {
    value.darken(amount)
}
pub async fn rv_saturate(value: Value, amount: f64) -> Value {
    value.saturate(amount)
}
pub async fn rv_desaturate(value: Value, amount: f64) -> Value {
    value.desaturate(amount)
}

pub async fn rv_simulate(value: Value, kind: String) -> Result<Value, String> {
    let kind = match kind.to_ascii_lowercase().as_str() {
        "prot" | "protanopia" => ColorblindnessType::Protanopia,
        "deuter" | "deuteranopia" => ColorblindnessType::Deuteranopia,
        "trit" | "tritanopia" => ColorblindnessType::Tritanopia,
        _ => return Err(format!("unknown simulation: {kind}")),
    };
    Ok(value.simulate_colorblindness(kind))
}

pub async fn rv_distance(first: Value, second: Value, metric: String) -> Result<f64, String> {
    match metric.to_ascii_uppercase().as_str() {
        "CIE76" => Ok(first.distance_delta_e_cie76(&second)),
        "CIEDE2000" => Ok(first.distance_delta_e_ciede2000(&second)),
        _ => Err(format!("unknown distance metric: {metric}")),
    }
}

#[derive(Clone)]
pub struct Named {
    pub p_name: String,
    pub p_value: Value,
}

pub async fn rv_named() -> RvList<Named> {
    RvList::new(
        NAMED_COLORS
            .iter()
            .map(|item| Named {
                p_name: item.name.into(),
                p_value: item.color.clone(),
            })
            .collect(),
    )
}

pub async fn rv_nearest(value: Value, limit: u64) -> RvList<Named> {
    let mut choices: Vec<_> = NAMED_COLORS.iter().collect();
    choices
        .sort_by_cached_key(|item| (1000.0 * item.color.distance_delta_e_ciede2000(&value)) as u64);
    choices.dedup_by(|a, b| a.color == b.color);
    RvList::new(
        choices
            .into_iter()
            .take(limit.min(NAMED_COLORS.len() as u64) as usize)
            .map(|item| Named {
                p_name: item.name.into(),
                p_value: item.color.clone(),
            })
            .collect(),
    )
}

type Mixer = fn(&Value, &Value, Fraction) -> Value;
fn mixer(space: &str) -> Result<Mixer, String> {
    Ok(match space.to_ascii_lowercase().as_str() {
        "rgb" => Value::mix::<RGBA<f64>>,
        "hsl" => Value::mix::<HSLA>,
        "lab" => Value::mix::<Lab>,
        "lch" => Value::mix::<LCh>,
        "oklab" => Value::mix::<OkLab>,
        "oklch" => Value::mix::<OkLCh>,
        _ => return Err(format!("unknown interpolation space: {space}")),
    })
}

pub async fn rv_mix(
    first: Value,
    second: Value,
    amount: f64,
    space: String,
) -> Result<Value, String> {
    if !amount.is_finite() {
        return Err("expected a finite amount".into());
    }
    Ok(mixer(&space)?(&first, &second, Fraction::from(amount)))
}

#[derive(Clone)]
pub struct Gradient {
    stops: Arc<Vec<(f64, Value)>>,
    mix: Mixer,
}

pub async fn rv_gradient(colors: RvList<Value>, space: String) -> Result<Gradient, String> {
    if colors.len() < 2 {
        return Err("expected at least two gradient stops".into());
    }
    let span = (colors.len() - 1) as f64;
    let stops = colors
        .elements()
        .enumerate()
        .map(|(i, c)| (i as f64 / span, c))
        .collect();
    Ok(Gradient {
        stops: Arc::new(stops),
        mix: mixer(&space)?,
    })
}

pub async fn rv_sample(gradient: Gradient, position: f64) -> Result<Value, String> {
    if !position.is_finite() {
        return Err("expected a finite gradient position".into());
    }
    let position = position.clamp(0.0, 1.0);
    let stops = &gradient.stops;
    // Binary search also keeps large ramps cheap to sample once per pixel.
    let right = stops.partition_point(|(x, _)| *x < position);
    let (to, end) = &stops[right];
    let (from, start) = if *to == position {
        &stops[right]
    } else {
        &stops[right - 1]
    };
    let amount = if from == to {
        1.0
    } else {
        (position - from) / (to - from)
    };
    Ok((gradient.mix)(start, end, Fraction::from(amount)))
}

pub async fn rv_ansi_index(value: Value) -> u64 {
    u64::from(value.to_ansi_8bit())
}
pub async fn rv_ansi(value: Value, truecolor: bool) -> String {
    value.to_ansi_sequence(if truecolor {
        Mode::TrueColor
    } else {
        Mode::Ansi8Bit
    })
}
pub async fn rv_paint(
    text: String,
    fg: Option<Value>,
    bg: Option<Value>,
    mode: String,
    bold: bool,
    italic: bool,
    underline: bool,
) -> Result<String, String> {
    let mode = Mode::from_mode_str(&mode).map_err(|_| format!("unknown color mode: {mode}"))?;
    let mut style = Style::default();
    if let Some(c) = fg {
        style.foreground(&c);
    }
    if let Some(c) = bg {
        style.on(c);
    }
    style.bold(bold).italic(italic).underline(underline);
    Ok(Brush::from_mode(mode).paint(text, style))
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_random(strategy: String) -> Result<Value, String> {
    use pastel::random::{strategies, RandomizationStrategy};
    match strategy.as_str() {
        "vivid" => Ok(strategies::Vivid.generate()),
        "rgb" => Ok(strategies::UniformRGB.generate()),
        "gray" => Ok(strategies::UniformGray.generate()),
        "lch_hue" => Ok(strategies::UniformHueLCh.generate()),
        _ => Err(format!("unknown random color strategy: {strategy}")),
    }
}

#[derive(Clone)]
pub struct Iteration {
    pub p_index: u64,
    pub p_temperature: f64,
    pub p_mean: f64,
    pub p_minimum: f64,
    pub p_first: u64,
    pub p_second: u64,
    pub p_colors: RvList<Value>,
}

#[derive(Clone)]
pub struct Palette {
    pub p_colors: RvList<Value>,
    pub p_minimum: f64,
    pub p_history: RvList<Iteration>,
}

/// Optimize perceptual separation off the async executor. When every color
/// is fixed there is no optimization score, so measure the fixed set itself.
#[cfg(not(target_family = "wasm"))]
pub fn rv_distinct(
    count: u64,
    metric: String,
    fixed: RvList<Value>,
    history: bool,
) -> rustv_std::prelude::TaskFuture<Result<Palette, String>> {
    use pastel::distinct::{self, DistanceMetric};
    Box::pin(rustv_std::worker(move || {
        if !(2..=256).contains(&count) || fixed.len() > count as usize {
            return Err("expected 2 to 256 colors and at most that many fixed colors".into());
        }
        let metric = match metric.to_ascii_uppercase().as_str() {
            "CIE76" => DistanceMetric::CIE76,
            "CIEDE2000" => DistanceMetric::CIEDE2000,
            _ => return Err(format!("unknown distance metric: {metric}")),
        };
        let mut steps = Vec::new();
        let mut colors: Vec<_> = fixed.elements().collect();
        let minimum = if colors.len() == count as usize {
            let mut minimum = f64::INFINITY;
            for (i, value) in colors.iter().enumerate() {
                for other in &colors[..i] {
                    let d = match metric {
                        DistanceMetric::CIE76 => value.distance_delta_e_cie76(other),
                        DistanceMetric::CIEDE2000 => value.distance_delta_e_ciede2000(other),
                    };
                    minimum = minimum.min(d);
                }
            }
            minimum
        } else {
            let (values, result) =
                distinct::distinct_colors(count as usize, metric, colors, &mut |step| {
                    if history {
                        let distances = step.distance_result;
                        steps.push(Iteration {
                            p_index: step.iteration as u64,
                            p_temperature: step.temperature,
                            p_mean: distances.mean_closest_distance,
                            p_minimum: distances.min_closest_distance,
                            p_first: distances.closest_pair.0 as u64,
                            p_second: distances.closest_pair.1 as u64,
                            p_colors: RvList::new(step.colors.clone()),
                        });
                    }
                });
            colors = values;
            result.min_closest_distance
        };
        distinct::rearrange_sequence(&mut colors, metric);
        Ok(Palette {
            p_colors: RvList::new(colors),
            p_minimum: minimum,
            p_history: RvList::new(steps),
        })
    }))
}
