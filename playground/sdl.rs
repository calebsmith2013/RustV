// SPDX-License-Identifier: GPL-3.0-only
//! Marshal values to the slice-based RustV-SDL implementation in this worker.
use super::*;
use crate::sdl;

fn float(value: &Value) -> Result<f32, String> {
    string(value)?.parse().map_err(|_| "expected an f32".into())
}

fn items<T>(
    value: &Value,
    parse: impl Fn(&Value) -> Result<T, String>,
) -> Result<RvList<T>, String> {
    let points = value
        .as_array()
        .ok_or("expected a list of drawing records")?;
    if points.len() > 4096 {
        return Err("use at most 4096 items in a drawing batch".into());
    }
    let mut out = Vec::with_capacity(points.len());
    for p in points {
        out.push(parse(p)?);
    }
    Ok(RvList::from_vec(out))
}

fn points(value: &Value) -> Result<RvList<sdl::Point>, String> {
    items(value, |p| {
        Ok(sdl::Point {
            p_x: float(&p[0])?,
            p_y: float(&p[1])?,
        })
    })
}

fn rect(r: &Value) -> Result<sdl::Rect, String> {
    Ok(sdl::Rect {
        p_x: float(&r[0])?,
        p_y: float(&r[1])?,
        p_width: number(&r[2])?,
        p_height: number(&r[3])?,
    })
}

fn rects(value: &Value) -> Result<RvList<sdl::Rect>, String> {
    items(value, rect)
}

// The interpreter keeps its sprite sheets and frames in JS. Ask RustV
// which tiles are needed before copying any pixels across the boundary.
thread_local! {
    static REGION: std::cell::Cell<Option<sdl::stamp::Region>> = const { std::cell::Cell::new(None) };
}

fn prepare_region(args: &Value) -> Reply {
    REGION.with(|slot| slot.set(None));
    let (w, h) = (number(&args[1])?, number(&args[2])?);
    let (sw, sh) = (number(&args[3])?, number(&args[4])?);
    if !super::canvas_size(w, h) || !super::canvas_size(sw, sh) {
        return Err("invalid sprite or canvas size".into());
    }
    let plan = sdl::stamp::Region::new(
        (sw as usize, sh as usize),
        (w as usize, h as usize),
        rect(&args[5])?,
        rect(&args[6])?,
        number(&args[7])?,
        string(&args[8])?,
    )?;
    let rects = plan.as_ref().map(|region| region.rects());
    REGION.with(|slot| slot.set(plan));
    Ok(json!(rects))
}

#[no_mangle]
pub extern "C" fn sprite_paint() -> i32 {
    let result = REQUEST.with_borrow_mut(|wire| -> Result<(), String> {
        let region = REGION
            .with(|slot| slot.take())
            .ok_or("missing sprite copy plan")?;
        let [[_, _, sw, sh], [_, _, w, h]] = region.rects();
        if wire.len() != 4 * (sw * sh + w * h) {
            return Err("invalid sprite tile sizes".into());
        }
        let (source, target) = wire.split_at_mut(4 * sw * sh);
        region.paint(source, target)
    });
    match result {
        Ok(()) => 0,
        Err(message) => -(write_response(&message) as i32),
    }
}

fn vertices(value: &Value) -> Result<RvList<sdl::Vertex>, String> {
    items(value, |p| {
        Ok(sdl::Vertex {
            p_x: float(&p[0])?,
            p_y: float(&p[1])?,
            p_u: float(&p[2])?,
            p_v: float(&p[3])?,
            p_rgba: number(&p[4])?,
        })
    })
}

fn index_spec(value: &Value) -> Result<sdl::IndexSpec, String> {
    Ok(sdl::IndexSpec {
        p_bits: number(&value[0])?,
        p_order: text(&value[1])?,
    })
}

fn pixel_spec(value: &Value) -> Result<sdl::PixelSpec, String> {
    Ok(sdl::PixelSpec {
        p_format: text(&value[0])?,
        p_space: text(&value[1])?,
    })
}

// Bound expanded buffers before converting, including a small RGB332
// source expanded to 16 bytes per pixel. The wire encodes each byte twice.
async fn pixel_output(width: u64, height: u64, spec: &sdl::PixelSpec) -> Result<(), String> {
    if sdl::rv_pixel_bytes(width, height, spec.clone()).await? > MAX_TEXT as u64 {
        return Err("playground pixel buffers are limited to 128 KiB".into());
    }
    Ok(())
}

fn audio_spec(value: &Value) -> Result<sdl::AudioSpec, String> {
    Ok(sdl::AudioSpec {
        p_format: text(&value[0])?,
        p_channels: number(&value[1])?,
        p_rate: number(&value[2])?,
    })
}

fn signed(value: &Value) -> Result<i64, String> {
    string(value)?.parse().map_err(|_| "expected an i64".into())
}

fn date_time(value: &Value) -> Result<sdl::DateTime, String> {
    Ok(sdl::DateTime {
        p_year: signed(&value[0])?,
        p_month: number(&value[1])?,
        p_day: number(&value[2])?,
        p_hour: number(&value[3])?,
        p_minute: number(&value[4])?,
        p_second: number(&value[5])?,
        p_nanosecond: number(&value[6])?,
        p_utc_offset: signed(&value[7])?,
    })
}

fn date_fields(date: sdl::DateTime) -> Value {
    json!([
        date.p_year,
        date.p_month,
        date.p_day,
        date.p_hour,
        date.p_minute,
        date.p_second,
        date.p_nanosecond,
        date.p_utc_offset
    ])
}

fn channel_map(value: &Value) -> Result<RvList<i64>, String> {
    let layout = value.as_array().ok_or("expected a channel list")?;
    if layout.len() > 8 {
        return Err("SDL channel maps support at most 8 entries".into());
    }
    let mut indices = Vec::with_capacity(layout.len());
    for index in layout {
        indices.push(signed(index)?);
    }
    Ok(RvList::from_vec(indices))
}

pub(super) async fn dispatch(op: &str, args: &Value) -> Reply {
    let (a, b, c, d) = (&args[1], &args[2], &args[3], &args[4]);
    let picture = |value| save(Object::Picture(value));
    match op {
        "sdl.memory" => save(Object::Stream(sdl::Stream::open(
            &bytes(a)?, string(b)?, MAX_TEXT,
        )?)),
        "sdl.writer" => save(Object::Stream(sdl::Stream::writer(MAX_TEXT))),
        "sdl.tell" => Ok(json!(sdl::rv_tell(handle!(a, Stream)).await)),
        "sdl.stream_size" => Ok(json!(sdl::rv_stream_size(handle!(a, Stream)).await)),
        "sdl.seek" => {
            let offset = signed(b)?;
            Ok(json!(sdl::rv_seek(handle!(a, Stream), offset, text(c)?).await?))
        }
        "sdl.contents" => byte_reply(sdl::rv_contents(handle!(a, Stream)).await),
        "sdl.read_bytes" => byte_reply(sdl::rv_read_bytes(handle!(a, Stream), number(b)?).await),
        "sdl.read_exact" => byte_reply(sdl::rv_read_exact(handle!(a, Stream), number(b)?).await?),
        "sdl.write_bytes" => Ok(json!(sdl::rv_write_bytes(handle!(a, Stream), bytes(b)?).await?)),
        "sdl.read_uint" => Ok(json!(sdl::rv_read_uint(handle!(a, Stream), text(b)?).await?.to_string())),
        "sdl.read_int" => Ok(json!(sdl::rv_read_int(handle!(a, Stream), text(b)?).await?.to_string())),
        "sdl.write_uint" => {
            sdl::rv_write_uint(handle!(a, Stream), text(b)?, number(c)?).await?;
            Ok(Value::Null)
        }
        "sdl.write_int" => {
            let value = signed(c)?;
            sdl::rv_write_int(handle!(a, Stream), text(b)?, value).await?;
            Ok(Value::Null)
        }
        "sdl.date" => Ok(date_fields(
            sdl::rv_date(signed(a)?, number(b)?, number(c)?).await?,
        )),
        "sdl.utc" => Ok(date_fields(sdl::rv_utc(signed(a)?).await)),
        "sdl.day_info" => {
            let day = sdl::rv_day_info(date_time(a)?).await?;
            Ok(json!([
                day.p_days_since_epoch.to_string(),
                day.p_weekday,
                day.p_day_of_year,
                day.p_days_in_month
            ]))
        }
        "sdl.timestamp" => Ok(json!(sdl::rv_timestamp(date_time(a)?).await?.to_string())),
        "sdl.to_filetime" => Ok(json!(sdl::rv_to_filetime(signed(a)?).await.to_string())),
        "sdl.from_filetime" => Ok(json!(sdl::rv_from_filetime(number(a)?).await.to_string())),
        "sdl.ticks_ns" => Ok(json!(sdl::rv_ticks_ns(number(a)?, number(b)?, number(c)?)
            .await?
            .to_string())),
        "sdl.ticks_ms" => Ok(json!(sdl::rv_ticks_ms(number(a)?, number(b)?, number(c)?)
            .await?
            .to_string())),
        "sdl.gamepad_label" => Ok(json!(sdl::rv_gamepad_label(text(a)?, text(b)?).await?)),
        "sdl.gamepad_value" => {
            let raw = signed(c)?;
            Ok(json!(sdl::rv_gamepad_value(text(a)?, text(b)?, raw)
                .await?
                .to_string()))
        }
        "sdl.roll" => {
            let draw = sdl::rv_roll(number(a)?, number(b)?).await?;
            Ok(json!([draw.p_state.to_string(), draw.p_value]))
        }
        "sdl.crc16" => Ok(json!(sdl::rv_crc16(number(a)?, bytes(b)?).await)),
        "sdl.crc32" => Ok(json!(sdl::rv_crc32(number(a)?, bytes(b)?).await)),
        "sdl.murmur3" => Ok(json!(sdl::rv_murmur3(bytes(a)?, number(b)?).await)),
        "sdl.resize" => {
            picture(sdl::rv_resize(handle!(a, Picture), number(b)?, number(c)?, text(d)?).await?)
        }
        "sdl.rotate" => picture(sdl::rv_rotate(handle!(a, Picture), float(b)?, text(c)?).await?),
        "sdl.surface" => picture(sdl::rv_surface(number(a)?, number(b)?, number(c)?).await?),
        "sdl.blit" => picture(
            sdl::rv_blit(
                handle!(a, Picture),
                handle!(b, Picture),
                rect(c)?,
                number(d)?,
                text(&args[5])?,
            )
            .await?,
        ),
        "sdl.blit_region" => picture(
            sdl::rv_blit_region(
                handle!(a, Picture),
                handle!(b, Picture),
                rect(c)?,
                rect(d)?,
                number(&args[5])?,
                text(&args[6])?,
            )
            .await?,
        ),
        "sdl._prepare_region" => prepare_region(args),
        "sdl.draw_points" => picture(
            sdl::rv_draw_points(handle!(a, Picture), points(b)?, number(c)?, text(d)?).await?,
        ),
        "sdl.draw_lines" => picture(
            sdl::rv_draw_lines(handle!(a, Picture), points(b)?, number(c)?, text(d)?).await?,
        ),
        "sdl.fill_rects" => {
            picture(sdl::rv_fill_rects(handle!(a, Picture), rects(b)?, number(c)?, text(d)?).await?)
        }
        "sdl.geometry" => picture(
            sdl::rv_geometry(
                handle!(a, Picture),
                handle!(b, Picture),
                vertices(c)?,
                integers(d)?,
            )
            .await?,
        ),
        "sdl.flip" => picture(sdl::rv_flip(handle!(a, Picture), flag(b)?, flag(c)?).await?),
        "sdl.closest" => Ok(json!(sdl::rv_closest(integers(a)?, number(b)?).await?)),
        "sdl.quantize" => picture(sdl::rv_quantize(handle!(a, Picture), integers(b)?).await?),
        "sdl.pack" => Ok(json!(sdl::rv_pack(text(a)?, number(b)?).await?)),
        "sdl.unpack" => Ok(json!(sdl::rv_unpack(text(a)?, number(b)?).await?)),
        "sdl.index_spec" => {
            let spec = sdl::rv_index_spec(number(a)?, text(b)?).await?;
            Ok(json!([spec.p_bits, spec.p_order]))
        }
        "sdl.index_bytes" => Ok(json!(
            sdl::rv_index_bytes(number(a)?, number(b)?, index_spec(c)?).await?
        )),
        "sdl.pack_indices" => byte_reply(
            sdl::rv_pack_indices(bytes(a)?, number(b)?, number(c)?, index_spec(d)?).await?,
        ),
        "sdl.unpack_indices" => {
            let (width, height) = (number(b)?, number(c)?);
            if width.saturating_mul(height) > MAX_TEXT as u64 {
                return Err("playground index buffers are limited to 128 KiB".into());
            }
            byte_reply(sdl::rv_unpack_indices(bytes(a)?, width, height, index_spec(d)?).await?)
        }
        "sdl.encode_indexed" => {
            let source = handle!(a, Picture);
            let spec = index_spec(b)?;
            let (w, h) = source.dimensions();
            if sdl::rv_index_bytes(w as u64, h as u64, spec.clone()).await? > MAX_TEXT as u64 {
                return Err("playground index buffers are limited to 128 KiB".into());
            }
            byte_reply(sdl::rv_encode_indexed(source, spec, integers(c)?).await?)
        }
        "sdl.indexed_image" => picture(
            sdl::rv_indexed_image(
                bytes(a)?,
                number(b)?,
                number(c)?,
                index_spec(d)?,
                integers(&args[5])?,
            )
            .await?,
        ),
        "sdl.pixel_spec" => {
            let spec = sdl::rv_pixel_spec(text(a)?, text(b)?).await?;
            Ok(json!([spec.p_format, spec.p_space]))
        }
        "sdl.pixel_bytes" => Ok(json!(
            sdl::rv_pixel_bytes(number(a)?, number(b)?, pixel_spec(c)?).await?
        )),
        "sdl.pixel_pitch" => Ok(json!(
            sdl::rv_pixel_pitch(number(a)?, pixel_spec(b)?).await?
        )),
        "sdl.pack_rows" => {
            let (width, height) = (number(b)?, number(c)?);
            let spec = pixel_spec(&args[5])?;
            pixel_output(width, height, &spec).await?;
            byte_reply(sdl::rv_pack_rows(bytes(a)?, width, height, number(d)?, spec).await?)
        }
        "sdl.update_pixels" => {
            let (width, height) = (number(b)?, number(c)?);
            let spec = pixel_spec(d)?;
            pixel_output(width, height, &spec).await?;
            byte_reply(
                sdl::rv_update_pixels(
                    bytes(a)?,
                    width,
                    height,
                    spec,
                    rect(&args[5])?,
                    bytes(&args[6])?,
                    number(&args[7])?,
                )
                .await?,
            )
        }
        "sdl.encode_pixels" => {
            let source = handle!(a, Picture);
            let to = pixel_spec(b)?;
            let width = crate::rv_image_width(source.clone()).await;
            let height = crate::rv_image_height(source.clone()).await;
            pixel_output(width, height, &to).await?;
            byte_reply(sdl::rv_encode_pixels(source, to).await?)
        }
        "sdl.decode_pixels" => {
            picture(sdl::rv_decode_pixels(bytes(a)?, number(b)?, number(c)?, pixel_spec(d)?).await?)
        }
        "sdl.convert_pixels" => {
            let (width, height) = (number(b)?, number(c)?);
            let to = pixel_spec(&args[5])?;
            pixel_output(width, height, &to).await?;
            byte_reply(sdl::rv_convert_pixels(bytes(a)?, width, height, pixel_spec(d)?, to).await?)
        }
        "sdl.mix" => byte_reply(sdl::rv_mix(bytes(a)?, bytes(b)?, text(c)?, float(d)?).await?),
        "sdl.load_wav" => {
            let wave = sdl::rv_load_wav(bytes(a)?).await?;
            let spec = wave.p_spec;
            let size = byte_reply(wave.p_samples)?;
            Ok(json!([
                [spec.p_format, spec.p_channels, spec.p_rate],
                wave.p_frames, wave.p_encoding, wave.p_bits, size
            ]))
        }
        "sdl.save_wav" => byte_reply(sdl::rv_save_wav(bytes(a)?, audio_spec(b)?).await?),
        "sdl.audio_spec" => {
            let spec = sdl::rv_audio_spec(text(a)?, number(b)?, number(c)?).await?;
            Ok(json!([spec.p_format, spec.p_channels, spec.p_rate]))
        }
        "sdl.audio_frames" => Ok(json!(
            sdl::rv_audio_frames(bytes(a)?, audio_spec(b)?).await?
        )),
        "sdl.audio_stream" => save(Object::AudioStream(sdl::AudioStream::open(
            audio_spec(a)?, audio_spec(b)?, MAX_TEXT as u64,
        )?)),
        "sdl.push_audio" => byte_reply(sdl::rv_push_audio(handle!(a, AudioStream), bytes(b)?).await?),
        "sdl.finish_audio" => byte_reply(sdl::rv_finish_audio(handle!(a, AudioStream)).await?),
        "sdl.remap_audio" => byte_reply(
            sdl::rv_remap_audio(bytes(a)?, audio_spec(b)?, channel_map(c)?).await?,
        ),
        "sdl.convert_audio" => {
            byte_reply(sdl::rv_convert_audio(bytes(a)?, audio_spec(b)?, audio_spec(c)?).await?)
        }
        "sdl.srgb_to_linear" => Ok(json!(sdl::rv_srgb_to_linear(float(a)?).await.to_string())),
        "sdl.srgb_from_linear" => Ok(json!(sdl::rv_srgb_from_linear(float(a)?).await.to_string())),
        "sdl.pq_to_nits" => Ok(json!(sdl::rv_pq_to_nits(float(a)?).await.to_string())),
        "sdl.pq_from_nits" => Ok(json!(sdl::rv_pq_from_nits(float(a)?).await.to_string())),
        _ => Err(format!("unknown SDL operation {op}")),
    }
}
