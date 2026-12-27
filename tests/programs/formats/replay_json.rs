// SPDX-License-Identifier: GPL-3.0-only
//! Exercise the real desktop and browser schema without starting an engine.
use rustv_modules::json::{read_message, write_message};

#[allow(dead_code)]
#[path = "../../../build/visual/replay_format.rs"]
mod replay;

#[path = "replay_reference.rs"]
mod reference;

// Compare the generated records to the frozen version 1 schema. Exercise
// both numeric readers and the exact sparse field order of each frame.
fn compare(tape: &replay::Tape, expected: &reference::Tape) {
    assert_eq!((tape.p_version, tape.p_width, tape.p_height),
               (u64::from(expected.version), expected.width, expected.height));
    let rows = tape.p_frames.as_slice();
    assert_eq!(rows.len(), expected.frames.len());
    for (step, old) in rows.iter().zip(&expected.frames) {
        let actual = replay::encode(step.clone()).unwrap();
        let mut encoded = Vec::new();
        write_message(&mut encoded, old).unwrap();
        assert_eq!(actual.as_bytes(), encoded);
        assert_eq!(actual.as_bytes(), serde_json::to_vec(old).unwrap());
    }
}


pub fn check() {
    for source in [
        r#"{"a":true,"b":[null,18446744073709551615,-9223372036854775808,3.75,"雪\n😀"]}"#,
        r#"[{},[],false,0,1e24,1e-27,-0.0]"#,
    ] {
        let previous: serde_json::Value = serde_json::from_str(source).unwrap();
        let current: rustv_modules::json::Value = read_message(source.as_bytes()).unwrap();
        assert_eq!(format!("{current:?}"), format!("{previous:?}"));
        assert_eq!(format!("{current:#?}"), format!("{previous:#?}"));
        assert_eq!(serde_json::Value::from(current), previous);
        assert_eq!(serde_json::Value::from(rustv_modules::json::Value::from(previous.clone())), previous);
    }

    let mut encoded = Vec::new();
    let sample = r#"{"version":1,"width":10,"height":5,"frames":[{},{"ticks":2,"text":"é 🌿\n\u0000","dt":0.016,"pressed":["F6"],"contacts":[{"id":1,"kind":"pen","x":1.25,"y":-0.5,"pressure":0.3,"tiltY":12}],"pad":{"axes":[0.5,-1,1,0,0,0.125]}}]}"#;
    let (tape, ticks) = replay::read(sample.as_bytes(), 10, 5).unwrap();
    assert_eq!(ticks, 3);
    let previous: reference::Tape = serde_json::from_str(sample).unwrap();
    compare(&tape, &previous);
    let mut invalid = rustv_modules::json::replay::empty();
    invalid.p_ticks = Some(0);
    assert!(replay::encode(invalid).is_err());
    write_message(&mut encoded, &previous).unwrap();
    assert_eq!(encoded, serde_json::to_vec(&previous).unwrap());
    let restored: reference::Tape = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(restored.frames[1].text, "é 🌿\n\0");
    assert_eq!(restored.frames[1].contacts[0].tilt_y, 12.);
    for record in [
        r#"{"version":1,"version":1,"frames":[{}]}"#,
        r#"{"version":1,"frames":[{"x":1,"x":2}]}"#,
        r#"{"version":1,"frames":[{"text":"\uD800"}]}"#,
        r#"{"version":1,"frames":[{"pad":{"axes":[true]}}]}"#,
        r#"{"version":1,"frames":[{"buttons":[]}]}"#,
        r#"{"version":1,"frames":[{"contacts":[{"kind":"pencil"}]}]}"#,
        r#"{"version":1,"frames":[{}]} null"#,
    ] {
        assert!(serde_json::from_str::<reference::Tape>(record).is_err());
        assert!(replay::read(record.as_bytes(), 10, 5).is_err(), "{record}");
    }
    assert!(replay::read(&[b' '; replay::BYTE_LIMIT+1], 10, 5).is_err());
    assert!(replay::read(sample.as_bytes(), 5, 5).is_err());
    let row = br#"{"version":1,"frames":[{"ticks":0}]}"#;
    assert!(replay::read(row, 10, 5).err().unwrap().contains("ticks must be positive"));
    // A malformed number must retain its path through both arrays.
    let row = br#"{"version":1,"frames":[{},{"pad":{"axes":[0,"wrong"]}}]}"#;
    let why = replay::read(row, 10, 5).err().unwrap();
    assert!(why.contains("$.frames[1].pad.axes[1]"), "{why}");

    // Named and positional records have the same defaults. The typed
    // scanner must keep the original digits until it knows the field width.
    for record in [
        r#"[1,10,5,[[1,0.125,["A"]],[]]]"#,
        r#"{"version":1,"frames":[{"dx":1,"dy":2,"wheel":-1,"left":true,"right":true,"leftPressed":true,"leftReleased":true,"rightPressed":true,"rightReleased":true,"focused":false,"focusLost":true,"focusGained":true,"keys":["A"],"pressed":["A"],"released":["B"],"repeated":["B"],"pad":{"pressed":["South"],"released":["North"]},"contacts":[{"id":1,"pressed":true,"x":-0.0,"dx":1,"dy":-1}]}]}"#,
        r#"{"version":1,"frames":[{"ticks":null,"dt":null,"clickedAt":null,"pad":null}]}"#,
        r#"{"version":1,"frames":[{"ticks":36000,"x":1.000000059604644775390626}]}"#,
        r#"{"version":1,"frames":[{"clicked":true,"clickedAt":[-0.5,1],"pad":{"buttons":["South"]},"contacts":[{"id":4294967295,"kind":{"pen":null},"pressure":1,"tiltX":-90,"barrel":true,"canceled":true,"released":true}]}]}"#,
    ] {
        let (parsed, ticks) = replay::read(record.as_bytes(), 10, 5).unwrap();
        let expected: reference::Tape = read_message(record.as_bytes()).unwrap();
        compare(&parsed, &expected);
        assert_eq!(ticks, expected.frames.iter().map(|s| s.ticks.unwrap_or(1)).sum::<u64>());
        if ticks == 36000 {
            assert_eq!(parsed.p_frames.as_slice()[0].p_x.to_bits(), 1.0f32.to_bits() + 1);
        }
    }
    for (record, part) in [
        (r#"{"version":1,"\u0076ersion":1,"frames":[{}]}"#, "$.version: duplicate field"),
        (r#"{"version":1,"frames":[{"pressed":["A", "A"]}]}"#, "duplicate key"),
        (r#"{"version":1,"frames":[{"contacts":[{"id":1},{"id":1}]}]}"#, "positive and unique"),
        (r#"{"version":1,"frames":[{"contacts":[{"id":4294967296}]}]}"#, "$.frames[0].contacts[0].id"),
        (r#"{"version":1,"frames":[{"pad":{"axes":[0,0,0,0,-0.01]}}]}"#, "triggers"),
        (r#"{"version":1,"frames":[{},{"ticks":18446744073709551615}]}"#, "36000 ticks"),
        (r#"{"version":1,"frames":[{"contacts":[{"id":1,"canceled":true}]}]}"#, "must be released"),
        (r#"{"version":1,"frames":[{"contacts":[{"id":1,"eraser":true}]}]}"#, "require a pen"),
        (r#"{"version":1,"frames":[{"clickedAt":[1,2]}]}"#, "needs a click"),
    ] {
        let reason = replay::read(record.as_bytes(), 10, 5).err().unwrap();
        assert!(reason.contains(part), "{reason}");
    }
    let too_many = format!(r#"{{"version":1,"frames":[{}{{}}]}}"#, "{},".repeat(36000));
    assert!(replay::read(too_many.as_bytes(), 10, 5).err().unwrap().contains("too many replay entries"));

    let mut seed = 42107_u32;
    for _ in 0..4096 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let x = f32::from_bits(seed);
        if !x.is_finite() || x == 0. { continue; }
        let value = reference::Step { x, ..reference::Step::default() };
        let mut frame = rustv_modules::json::replay::empty();
        frame.p_x = x;
        encoded.clear();
        write_message(&mut encoded, &value).unwrap();
        assert_eq!(replay::encode(frame).unwrap().as_bytes(), encoded);
        let native: reference::Step = serde_json::from_slice(&encoded).unwrap();
        let parsed: reference::Step = read_message(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(native.x.to_bits(), seed);
        assert_eq!(parsed.x.to_bits(), seed);
    }
}
