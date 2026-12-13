// SPDX-License-Identifier: GPL-3.0-only
//! Storage for RustV-SDL's incremental PCM converter. The RustV kernel
//! chooses the output length and the small suffix needed by the next call.
use super::{port, wave, Arc, AudioSpec, RvList};
use std::sync::{Mutex, OnceLock};

type Layout = port::rv_SdlAudioSpec;

struct State {
    from: Layout,
    to: Layout,
    limit: u64,
    tail: Vec<u8>,
    origin: u64,
}

/// Copies share a position. Each push and finish is a single operation.
#[derive(Clone)]
pub struct AudioStream(Arc<Mutex<State>>);

fn filter() -> Result<&'static [u8], String> {
    // All supported rates use the same six-lobe kernel. Share a single
    // immutable table, including across handles in the playground.
    static TABLE: OnceLock<Option<[u8; 1536]>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let mut data = [0; 1536];
            port::rv_sdl_resample_filter(&mut data, 6).then_some(data)
        })
        .as_ref()
        .map(|data| data.as_slice())
        .ok_or_else(|| "SDL audio filter initialization failed".into())
}

impl AudioStream {
    pub(crate) fn open(from: AudioSpec, to: AudioSpec, limit: u64) -> Result<Self, String> {
        Ok(Self(Arc::new(Mutex::new(State {
            from: from.native()?,
            to: to.native()?,
            limit,
            tail: Vec::new(),
            origin: 0,
        }))))
    }

    pub(super) fn push(&self, data: Arc<[u8]>, finish: bool) -> Result<Arc<[u8]>, String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let (from, to, origin) = (state.from, state.to, state.origin);
        let check = |bytes: u64| {
            wave::check_size(bytes)?;
            if bytes > state.limit {
                return Err(format!("SDL audio block exceeds {} bytes", state.limit));
            }
            Ok::<_, String>(())
        };
        check(data.len() as u64)?;
        let size = state.tail.len() + data.len();
        let batch = port::rv_sdl_audio_batch(size as u64, from, to, origin, finish);
        let plan = batch.p_output;
        if !plan.p_valid {
            return Err("SDL audio requires complete interleaved sample frames".into());
        }
        check(plan.p_size)?;
        if from == to {
            return Ok(data);
        }

        // Avoid another full recording in memory. Equal-rate conversions
        // need no prefix, and a flush can borrow just the retained tail.
        let joined;
        let source = if state.tail.is_empty() {
            &data[..]
        } else if data.is_empty() {
            &state.tail[..]
        } else {
            joined = [state.tail.as_slice(), &data].concat();
            &joined
        };
        let mut output = vec![0; plan.p_size as usize];
        let mut work = vec![0; plan.p_work as usize];
        let table = if from.p_rate == to.p_rate {
            &[]
        } else {
            filter()?
        };
        if !port::rv_sdl_push_audio(
            &mut output,
            source,
            &mut work,
            from,
            to,
            origin,
            finish,
            table,
        ) {
            return Err("SDL streaming audio conversion failed".into());
        }

        // Copy just the suffix. A slice of an Arc could retain the entire
        // previous block. An error above leaves both cursor and tail intact.
        state.tail = source[size - batch.p_keep as usize..].to_vec();
        state.origin = batch.p_next;
        Ok(output.into())
    }
}

pub(super) fn remap(
    data: Arc<[u8]>,
    spec: AudioSpec,
    channels: RvList<i64>,
) -> Result<Arc<[u8]>, String> {
    let layout = spec.native()?;
    let count = layout.p_channels;
    if channels.len() != count as usize {
        return Err(format!("SDL channel map needs {count} entries"));
    }
    let mut mapping = Vec::with_capacity(channels.len() * 4);
    for index in channels.elements() {
        if !(-1..count as i64).contains(&index) {
            return Err(format!(
                "SDL channel index must be -1 or 0 through {}",
                count - 1
            ));
        }
        mapping.extend_from_slice(&(index as i32).to_ne_bytes());
    }
    wave::check_size(data.len() as u64)?;
    if !port::rv_sdl_audio_plan(data.len() as u64, layout, layout).p_valid {
        return Err("SDL audio requires complete interleaved sample frames".into());
    }
    if data.is_empty() || port::rv_sdl_default_channels(&mapping, count) {
        return Ok(data);
    }
    let io = port::rv_SdlChannels(layout.p_format, count);
    let mut output = vec![0; data.len()];
    if !port::rv_sdl_convert_audio(
        &mut output,
        &data,
        &mut [],
        io,
        io,
        &mapping,
        &[],
        1.0,
        1,
        true,
    ) {
        return Err("SDL channel remapping failed".into());
    }
    Ok(output.into())
}
