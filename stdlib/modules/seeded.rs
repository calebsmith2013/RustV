// SPDX-License-Identifier: GPL-3.0-only
//! Random access to reproducible draws, permutations and value noise. Each
//! result depends only on the arguments, never on scheduling or a hidden RNG.
use rustv_std::RvList;
use std::collections::BTreeMap;

// SplitMix64, with the counter supplied by the caller. Keep wrapping explicit
// so optimized and checked builds agree even at the end of the u64 range.
const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub(crate) fn bits(seed: u64, index: u64) -> u64 {
    mix(seed.wrapping_add(index.wrapping_add(1).wrapping_mul(STEP)))
}

pub(crate) fn unit(word: u64) -> f32 {
    // The top 24 bits fit in an f32 without rounding up to 1.0.
    (word >> 40) as f32 * (1.0 / 16_777_216.0)
}

/// Multiply-high selection with rejection of the incomplete range. Retries
/// have a private counter so they don't consume the caller's following draw.
pub(crate) fn below(seed: u64, index: u64, limit: u64) -> Option<u64> {
    if limit == 0 {
        return None;
    }
    let mut word = bits(seed, index);
    let mut product = u128::from(word) * u128::from(limit);
    if (product as u64) < limit {
        let threshold = limit.wrapping_neg() % limit;
        while (product as u64) < threshold {
            word = word.wrapping_add(STEP);
            product = u128::from(mix(word)) * u128::from(limit);
        }
    }
    Some((product >> 64) as u64)
}

pub async fn rv_int_at(seed: u64, index: u64) -> u64 {
    bits(seed, index)
}

pub async fn rv_unit_at(seed: u64, index: u64) -> f32 {
    unit(bits(seed, index))
}

pub async fn rv_below_at(seed: u64, index: u64, limit: u64) -> Option<u64> {
    below(seed, index, limit)
}

pub async fn rv_pick<T: Clone>(items: RvList<T>, seed: u64, index: u64) -> Option<T> {
    below(seed, index, items.len() as u64).map(|i| items.element(i))
}

pub async fn rv_weighted_index(weights: RvList<u64>, seed: u64, index: u64) -> Result<u64, String> {
    let total = weights
        .elements()
        .try_fold(0u64, u64::checked_add)
        .ok_or("random.weighted_index total exceeds int")?;
    let mut slot = below(seed, index, total)
        .ok_or("random.weighted_index needs at least one positive weight")?;
    for (i, weight) in weights.elements().enumerate() {
        if slot < weight {
            return Ok(i as u64);
        }
        slot -= weight;
    }
    unreachable!("the draw is strictly less than the sum")
}

// Partial Fisher-Yates. A small hand drawn from a large deck needs just the
// touched positions. Either branch produces the same prefix of a full shuffle.
pub(crate) fn order(size: usize, count: u64, seed: u64) -> Vec<usize> {
    let count = count.min(size as u64) as usize;
    let target = |i: usize| i + below(seed, i as u64, (size - i) as u64).unwrap() as usize;
    if count > size / 8 {
        let mut indices: Vec<_> = (0..size).collect();
        for i in 0..count {
            indices.swap(i, target(i));
        }
        indices.truncate(count);
        indices
    } else {
        let mut moved = BTreeMap::new();
        (0..count)
            .map(|i| {
                let j = target(i);
                let here = moved.remove(&i).unwrap_or(i);
                if i == j {
                    here
                } else {
                    moved.insert(j, here).unwrap_or(j)
                }
            })
            .collect()
    }
}

pub async fn rv_sample<T: Clone>(items: RvList<T>, count: u64, seed: u64) -> RvList<T> {
    let indices = order(items.len(), count, seed);
    RvList::from_vec(
        indices
            .into_iter()
            .map(|i| items.element(i as u64))
            .collect(),
    )
}

pub async fn rv_shuffled<T: Clone>(items: RvList<T>, seed: u64) -> RvList<T> {
    rv_sample(items, u64::MAX, seed).await
}

const PERIOD: u64 = 1u64 << 32;

// A periodic lattice of 32-bit coordinate pairs. Widen before taking the
// floor so every finite f32 coordinate can be doubled for later octaves.
fn field(seed: u64, x: f64, y: f64, width: u64, height: u64) -> f64 {
    fn axis(x: f64, period: u64) -> (u64, u64, f64) {
        let a = x.floor().rem_euclid(period as f64) as u64;
        let f = x - x.floor();
        (a, (a + 1) % period, f * f * (3.0 - 2.0 * f))
    }
    let (left, right, u) = axis(x, width);
    let (top, bottom, v) = axis(y, height);
    let at = |i, j| f64::from(unit(bits(seed, (j << 32) | i)));
    let row = |j| at(left, j) * (1.0 - u) + at(right, j) * u;
    row(top) * (1.0 - v) + row(bottom) * v
}

pub(crate) fn noise(seed: u64, x: f32, y: f32) -> f32 {
    field(seed, x.into(), y.into(), PERIOD, PERIOD) as f32
}

pub async fn rv_noise(seed: u64, x: f32, y: f32) -> f32 {
    noise(seed, x, y)
}

pub async fn rv_tile_noise(
    seed: u64,
    x: f32,
    y: f32,
    columns: u64,
    rows: u64,
) -> Result<f32, String> {
    if !(1..=PERIOD).contains(&columns) || !(1..=PERIOD).contains(&rows) {
        return Err("random.tile_noise periods must be between 1 and 4294967296".into());
    }
    if !x.is_finite() || !y.is_finite() {
        return Err("random.tile_noise needs finite coordinates".into());
    }
    Ok(field(seed, x.into(), y.into(), columns, rows) as f32)
}

pub async fn rv_fractal_noise(seed: u64, x: f32, y: f32, layers: u64) -> Result<f32, String> {
    if !(1..=12).contains(&layers) {
        return Err("random.fractal_noise needs 1 to 12 layers".into());
    }
    if !x.is_finite() || !y.is_finite() {
        return Err("random.fractal_noise needs finite coordinates".into());
    }
    let mut total = 0.0;
    let mut weight = 0.0;
    for i in 0..layers {
        let scale = (1u64 << i) as f64;
        total += field(
            seed.wrapping_add(i),
            f64::from(x) * scale,
            f64::from(y) * scale,
            PERIOD,
            PERIOD,
        ) / scale;
        weight += 1.0 / scale;
    }
    Ok((total / weight) as f32)
}
