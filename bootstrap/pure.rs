// SPDX-License-Identifier: GPL-3.0-only
// Value operations shared by task-based programs and synchronous modules.
// Keep the seed constant for the lifetime of a process. Hashes are only
// used to select buckets. Never persist them or expose a specific encoding.
pub async fn rv_hash_code<T: RvHash>(value: T) -> u64 {
    use std::hash::BuildHasher;
    static STATE: std::sync::LazyLock<std::collections::hash_map::RandomState> =
        std::sync::LazyLock::new(std::collections::hash_map::RandomState::new);
    STATE.hash_one(value)
}

pub async fn rv_box<T>(value: T) -> RvBox<T> {
    RvBox::new(value)
}

pub async fn rv_unbox<T: Clone>(value: RvBox<T>) -> T {
    Arc::unwrap_or_clone(value.0)
}

impl RvAdd for String {
    #[inline]
    fn rv_add_assign(&mut self, rhs: String) {
        self.push_str(&rhs);
    }
}

pub async fn rv_f32_text(value: f32) -> String {
    format!("{:?}", f64::from(value))
}

// Direct reads are also used by embedded and compiled web programs.
// Keep the owning functions for callbacks and computed arguments.
pub struct RvRead;

pub async fn rv_byte_at(data: Arc<[u8]>, index: u64) -> u64 {
    RvRead::rv_byte_at(&data, index)
}

pub async fn rv_text_byte_at(input: String, index: u64) -> u64 {
    RvRead::rv_text_byte_at(&input, index)
}

impl RvRead {
    #[inline]
    pub fn rv_byte_at(data: &Arc<[u8]>, index: u64) -> u64 {
        Self::byte_at(data, index)
    }

    #[inline]
    pub fn rv_text_byte_at(input: &str, index: u64) -> u64 {
        Self::byte_at(input.as_bytes(), index)
    }

    #[inline]
    pub fn rv_int_text(value: u64) -> String {
        value.to_string()
    }

    #[inline]
    pub fn rv_i64_text(value: i64) -> String {
        value.to_string()
    }

    #[inline]
    pub fn rv_parse_int(input: &str) -> Result<u64, String> {
        input.parse::<u64>().map_err(|e| e.to_string())
    }

    #[inline]
    pub fn rv_parse_i64(input: &str) -> Result<i64, String> {
        input.parse::<i64>().map_err(|e| e.to_string())
    }

    #[inline]
    fn byte_at(data: &[u8], index: u64) -> u64 {
        // Compare at the language's full width before narrowing for wasm32.
        if index >= data.len() as u64 { return 256; }
        u64::from(data[index as usize])
    }
}

pub async fn rv_int_text(value: u64) -> String {
    RvRead::rv_int_text(value)
}

pub async fn rv_i64_text(value: i64) -> String {
    RvRead::rv_i64_text(value)
}

pub async fn rv_parse_i64(value: String) -> Result<i64, String> {
    RvRead::rv_parse_i64(&value)
}
pub async fn rv_text_join(parts: RvList<String>, separator: String) -> String {
    parts.0.join(&separator)
}
pub async fn rv_text_split(text: String, separator: String) -> RvList<String> {
    RvList::new(text.split(&separator).map(str::to_owned).collect())
}
pub async fn rv_path(text: String) -> std::path::PathBuf {
    std::path::PathBuf::from(text)
}
pub async fn rv_path_text(path: std::path::PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "path contains non-UTF-8 bytes".into())
}

pub async fn rv_parse_int(text: String) -> Result<u64, String> {
    RvRead::rv_parse_int(&text)
}

pub async fn rv_csv_row(cells: RvList<String>) -> String {
    cells
        .elements()
        .map(|s| {
            if s.contains([',', '"', '\r', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}
pub async fn rv_json_string(text: String) -> String {
    use std::fmt::Write;
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                write!(out, "\\u{:04x}", u32::from(c)).unwrap();
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub async fn rv_text_words(text: String) -> RvList<String> {
    RvList::new(text.split_whitespace().map(str::to_owned).collect())
}

pub async fn rv_text_contains(text: String, part: String) -> bool {
    text.contains(&part)
}
pub async fn rv_text_replace(text: String, from: String, to: String) -> String {
    text.replace(&from, &to)
}

// Interpolated fields use the same text as the explicit conversion functions.
// In particular f32_text widens before formatting. No Debug dump of arbitrary
// records, paths or byte buffers is implied by placing a value inside braces.
#[diagnostic::on_unimplemented(
    message = "interpolation requires text, a number or a boolean",
    label = "choose a scalar value to display"
)]
pub trait RvTextPart: Sized {
    fn display(self) -> RvTextDisplay;
    fn append_to(self, output: &mut String) {
        use std::fmt::Write;
        write!(output, "{}", self.display()).unwrap();
    }
}

// A concrete type keeps the write! call well-typed even if the field
// doesn't implement RvTextPart. Report one error at the original expression.
pub enum RvTextDisplay {
    Text(String),
    Bool(bool),
    Int(u64),
    Signed(i64),
    Float(f64),
}
impl std::fmt::Display for RvTextDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(s) => std::fmt::Display::fmt(s, f),
            Self::Bool(b) => std::fmt::Display::fmt(b, f),
            Self::Int(n) => std::fmt::Display::fmt(n, f),
            Self::Signed(n) => std::fmt::Display::fmt(n, f),
            // Width alone keeps the default float spelling, including 3.0.
            Self::Float(n) => std::fmt::Debug::fmt(n, f),
        }
    }
}

impl RvTextPart for String {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Text(self) }
    fn append_to(self, output: &mut String) { output.push_str(&self); }
}
impl RvTextPart for u64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self) }
}
impl RvTextPart for i64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self) }
}
impl RvTextPart for u8 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i8 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for u16 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i16 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for u32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for bool {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Bool(self) }
}
impl RvTextPart for f32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Float(self.into()) }
}
impl RvTextPart for f64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Float(self) }
}

// UTF-8 whitespace width at a byte offset, or zero for other input.
pub async fn rv_whitespace_width(data: Arc<[u8]>, index: u64) -> u64 {
    RvRead::rv_whitespace_width(&data, index)
}

impl RvRead {
    #[inline]
    pub fn rv_whitespace_width(data: &Arc<[u8]>, index: u64) -> u64 {
        if index >= data.len() as u64 { return 0; }
        let rest = &data[index as usize..];
        let first = rest[0];
        if first < 128 {
            return u64::from(char::from(first).is_whitespace());
        }
        let width = match first {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return 0,
        };
        let scalar = rest
            .get(..width)
            .and_then(|s| std::str::from_utf8(s).ok())
            .and_then(|s| s.chars().next());
        if scalar.is_some_and(char::is_whitespace) {
            width as u64
        } else {
            0
        }
    }
}
