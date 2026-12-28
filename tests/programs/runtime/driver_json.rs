// SPDX-License-Identifier: GPL-3.0-only
//! Compare the self-hosted wire reader and writer with the independent seed.
#[allow(unused, nonstandard_style)]
#[path = "../../../build/scanner.rs"]
mod scanner;
#[path = "../../../bootstrap/json_document.rs"]
mod document;
include!("../../../bootstrap/json.rs");

fn equal(left: &json::Value, right: &document::Value) {
    use document::Value as B;
    use json::Value as A;
    match (left, right) {
        (A::Text(x), B::v_Text(y)) | (A::Number(x), B::v_Number(y)) => assert_eq!(x, y),
        (A::Bool(x), B::v_Bool(y)) => assert_eq!(x, y),
        (A::Null, B::v_Null) => {}
        (A::Object(a), B::v_Object(b)) => {
            let b = b.as_map();
            assert_eq!(a.len(), b.len());
            for (key, value) in a {
                equal(value, b.get(key).expect("missing object member"));
            }
        }
        (A::Array(a), B::v_Array(b)) => {
            let b = b.as_slice();
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(b) { equal(x, y); }
        }
        _ => panic!("different JSON types"),
    }
}

fn compare(input: &[u8]) {
    match (json::parse(input), document::parse(input)) {
        (Ok(a), Ok(b)) => equal(&a, &b),
        (Err(a), Err(b)) => assert_eq!(a, b, "{input:?}"),
        _ => panic!("different result for {:?}", &input[..input.len().min(256)]),
    }
}

#[test]
fn quotes_and_corruptions() {
    let controls: String = (0..=127).map(char::from).collect();
    for value in ["", &controls, "雪 🚲\n\t\u{85}\u{2028}\u{2029}", &"🦀".repeat(32768)] {
        let wire = json::quote(value);
        assert_eq!(wire, document::quote(value));
        let decoded = document::parse(wire.as_bytes()).unwrap();
        assert_eq!(decoded.text().unwrap(), value);
    }
    let request = br#"{"id":-0.020E+003,"method":"a\uD834\uDD1E","params":[true,false,null,"\/\f\b",{},[]]}"#;
    for i in 0..request.len() {
        compare(&request[..i]);
        for b in 0..=255 {
            let mut changed = *request;
            changed[i] = b;
            compare(&changed);
        }
    }
    compare(request);
    for input in [r#"{"a":1,"\u0061":2}"#, r#"{"a":1,"a":[,]}"#, r#"{"x":null,"x":2!}"#,
                  r#""\udfff""#, r#""\ud800\u0000""#, r#""\é""#, r#""\u12é""#] {
        compare(input.as_bytes());
    }
}

#[test]
fn shape_and_accessors() {
    let data = br#"{"n": [0,1,-1,1E9,18446744073709551615,18446744073709551616]}"#;
    let a = json::parse(data).unwrap();
    let b = document::parse(data).unwrap();
    assert_eq!(a.text().err(), b.text().err());
    assert_eq!(a.field("missing").err(), b.field("missing").err());
    assert_eq!(a.list().err(), b.list().err());
    let left = a.field("n").unwrap().list().unwrap();
    let right = b.field("n").unwrap().list().unwrap();
    for (x, y) in left.iter().zip(right) {
        assert_eq!(x.uint(), y.uint());
        assert_eq!(x.optional("a").err(), y.optional("a").err());
    }
    for n in 126..132 {
        for middle in ["true", "{}", "[]", ""] {
            compare(format!("{}{middle}{}", "[".repeat(n), "]".repeat(n)).as_bytes());
        }
    }
}

#[test]
fn wide_containers() {
    let values = (0..16384).map(|i| i.to_string()).collect::<Vec<_>>();
    compare(format!("[{}]", values.join(",")).as_bytes());
    let names = values.iter().map(|s| format!("\"{s}\":[{s}]")).collect::<Vec<_>>();
    compare(format!("{{{}}}", names.join(",")).as_bytes());
}
