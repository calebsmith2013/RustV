mod json {
    use std::collections::BTreeMap;
    #[allow(unused_imports)]
    pub use self::Value::{Bool, Null, Number, Text};

    // Runs terminate at ASCII delimiters, hence always at UTF-8
    // boundaries. Large editor snapshots are mostly unescaped source.
    fn plain(s: &str) -> usize {
        s.bytes().position(|b| b < b' ' || b == b'"' || b == b'\\').unwrap_or(s.len())
    }

    // Reader-only builds include this module for parsing.
    #[allow(dead_code)]
    pub fn quote(s: &str) -> String {
        use std::fmt::Write;
        let mut text = String::with_capacity(s.len() + 2);
        text.push('"');
        let mut rest = s;
        while !rest.is_empty() {
            let n = plain(rest);
            text.push_str(&rest[..n]);
            let Some(&ch) = rest.as_bytes().get(n) else { break };
            rest = &rest[n + 1..];
            let c = char::from(ch);
            match c {
                '"' => text.push_str("\\\""),
                '\\' => text.push_str("\\\\"),
                '\n' => text.push_str("\\n"),
                '\r' => text.push_str("\\r"),
                '\t' => text.push_str("\\t"),
                '\0'..='\u{1f}' => write!(text, "\\u{:04x}", c as u32).unwrap(),
                _ => unreachable!(),
            }
        }
        text.push('"');
        text
    }

    pub enum Value {
        Object(BTreeMap<String, Value>),
        Array(Vec<Value>),
        Text(String),
        Number(String),
        Bool(bool),
        Null,
    }
    impl Value {
        pub fn field(&self, key: &str) -> Result<&Value, String> {
            self.optional(key)?.ok_or_else(|| format!("missing {key}"))
        }
        pub fn optional(&self, key: &str) -> Result<Option<&Value>, String> {
            match self {
                Value::Object(obj) => Ok(obj.get(key)),
                _ => Err("expected JSON object".into()),
            }
        }
        pub fn list(&self) -> Result<&[Value], String> {
            match self {
                Value::Array(v) => Ok(v),
                _ => Err("expected JSON array".into()),
            }
        }
        pub fn text(&self) -> Result<&str, String> {
            match self {
                Value::Text(v) => Ok(v),
                _ => Err("expected JSON string".into()),
            }
        }
        pub fn uint(&self) -> Result<usize, String> {
            match self {
                Value::Number(v) => v.parse().map_err(|_| "expected unsigned integer".into()),
                _ => Err("expected JSON number".into()),
            }
        }
    }

    struct Parser<'a> {
        rest: &'a str,
    }
    impl Parser<'_> {
        fn take(&mut self, prefix: &str) -> bool {
            if let Some(tail) = self.rest.strip_prefix(prefix) {
                self.rest = tail;
                true
            } else {
                false
            }
        }
        fn space(&mut self) {
            self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
        }
        fn hex(&mut self) -> Result<u16, String> {
            let raw = self
                .rest
                .get(..4)
                .filter(|s| s.bytes().all(|c| c.is_ascii_hexdigit()))
                .ok_or("invalid unicode escape")?;
            self.rest = &self.rest[4..];
            Ok(u16::from_str_radix(raw, 16).unwrap())
        }
        fn string(&mut self) -> Result<String, String> {
            if !self.take("\"") {
                return Err("expected JSON string".into());
            }
            let mut out = String::new();
            loop {
                let n = plain(self.rest);
                let &ch = self.rest.as_bytes().get(n).ok_or("unterminated string")?;
                out.push_str(&self.rest[..n]);
                self.rest = &self.rest[n + 1..];
                match char::from(ch) {
                    '"' => return Ok(out),
                    '\\' => {
                        let c = *self.rest.as_bytes().first().ok_or("truncated escape")?;
                        if !c.is_ascii() {
                            return Err("invalid escape".into());
                        }
                        self.rest = &self.rest[1..];
                        out.push(match c {
                            b'"' | b'\\' | b'/' => char::from(c),
                            b'b' => '\x08',
                            b'f' => '\x0c',
                            b'n' => '\n',
                            b'r' => '\r',
                            b't' => '\t',
                            b'u' => {
                                let a = self.hex()?;
                                let code = if (0xd800..=0xdbff).contains(&a) {
                                    if !self.take("\\u") {
                                        return Err("missing low surrogate".into());
                                    }
                                    let b = self.hex()?;
                                    if !(0xdc00..=0xdfff).contains(&b) {
                                        return Err("invalid surrogate".into());
                                    }
                                    0x10000 + (u32::from(a - 0xd800) << 10) + u32::from(b - 0xdc00)
                                } else {
                                    u32::from(a)
                                };
                                char::from_u32(code).ok_or("invalid scalar")?
                            }
                            _ => return Err("invalid escape".into()),
                        });
                    }
                    _ => return Err("control character in string".into()),
                }
            }
        }
        fn digits(&mut self) -> Result<(), String> {
            let len = self.rest.bytes().take_while(u8::is_ascii_digit).count();
            if len == 0 {
                return Err("missing digit".into());
            }
            self.rest = &self.rest[len..];
            Ok(())
        }
        fn value(&mut self, depth: usize) -> Result<Value, String> {
            if depth > 128 {
                return Err("JSON nesting limit exceeded".into());
            }
            self.space();
            if self.take("{") {
                let mut obj = BTreeMap::new();
                self.space();
                if !self.take("}") {
                    loop {
                        let key = self.string()?;
                        self.space();
                        if !self.take(":") {
                            return Err("expected colon".into());
                        }
                        let val = self.value(depth + 1)?;
                        if obj.insert(key, val).is_some() {
                            return Err("duplicate object key".into());
                        }
                        self.space();
                        if self.take("}") {
                            break;
                        }
                        if !self.take(",") {
                            return Err("expected comma".into());
                        }
                        self.space();
                    }
                }
                Ok(Value::Object(obj))
            } else if self.take("[") {
                let mut arr = Vec::new();
                self.space();
                if !self.take("]") {
                    loop {
                        arr.push(self.value(depth + 1)?);
                        self.space();
                        if self.take("]") {
                            break;
                        }
                        if !self.take(",") {
                            return Err("expected comma".into());
                        }
                    }
                }
                Ok(Value::Array(arr))
            } else if self.rest.starts_with('"') {
                Ok(Value::Text(self.string()?))
            } else if self.take("true") {
                Ok(Value::Bool(true))
            } else if self.take("false") {
                Ok(Value::Bool(false))
            } else if self.take("null") {
                Ok(Value::Null)
            } else {
                let original = self.rest;
                self.take("-");
                if !self.take("0") {
                    self.digits()?;
                }
                if self.take(".") {
                    self.digits()?;
                }
                if self.take("e") || self.take("E") {
                    if !self.take("-") {
                        self.take("+");
                    }
                    self.digits()?;
                }
                Ok(Value::Number(
                    original[..original.len() - self.rest.len()].to_owned(),
                ))
            }
        }
    }
    pub fn parse(data: &[u8]) -> Result<Value, String> {
        let mut p = Parser {
            rest: std::str::from_utf8(data).map_err(|_| "invalid JSON UTF-8")?,
        };
        let v = p.value(0)?;
        p.space();
        if !p.rest.is_empty() {
            return Err("trailing JSON".into());
        }
        Ok(v)
    }
}
