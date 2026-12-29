//! Small things done to text and JSON.
use crate::Result;
use chrono::DateTime;
use regex::Regex;
use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
use ruzstd::decoding::StreamingDecoder;
use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter, Serializer};
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use unicode_normalization::UnicodeNormalization;

/// A pattern that is compiled once, however often it is used.
#[macro_export]
macro_rules! pattern {
    ($words:expr) => {{
        static MADE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($words).unwrap());
        &*MADE
    }};
}

pub fn strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c))
}
pub fn first(text: &str, count: usize) -> &str {
    text.char_indices().nth(count).map_or(text, |(at, _)| &text[..at])
}
pub fn last(text: &str, count: usize) -> &str {
    if count == 0 {
        return "";
    }
    text.char_indices().rev().nth(count - 1).map_or(text, |(at, _)| &text[at..])
}

/// The end of a text that is too long.
pub fn clip(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        text.to_string()
    } else {
        format!("……{}", last(text, limit))
    }
}
/// The words alone, without spaces, quotes and marks, to tell whether two texts say the same.
pub fn plain(text: &str) -> String {
    pattern!(r#"[\s\x1c-\x1f*`_#>|“”"'‘’]+"#).replace_all(&text.nfkc().collect::<String>(), "").into_owned()
}

/// Whatever looks like a key is covered before anything is kept or sent.
pub fn hide(text: &str) -> String {
    let keys = pattern!(r"(sk-|gh[pousr]_|github_pat_|cfut_|AKIA|xox[abp]-|eyJ|msl_|AIza)[A-Za-z0-9_\-.]{8,}|\b[A-Fa-f0-9]{32,}\b");
    keys.replace_all(text, "[密钥]").into_owned()
}

/// Milliseconds since 1970 as a moment, or nothing where there are none.
pub fn clock(milliseconds: f64) -> String {
    if milliseconds == 0.0 {
        return String::new();
    }
    DateTime::from_timestamp((milliseconds / 1000.0).floor() as i64, 0).map(|at| at.format("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()
}

pub trait Json {
    /// The text under this name, or nothing.
    fn text(&self, name: &str) -> &str;
    /// The first of these names that has a text under it.
    fn either(&self, names: [&str; 2]) -> &str;
    fn number(&self, name: &str) -> f64;
    /// Whether anything but nothing, zero, false or an empty text stands here.
    fn is_set(&self) -> bool;
}
impl Json for Value {
    fn text(&self, name: &str) -> &str {
        self[name].as_str().unwrap_or_default()
    }
    fn either(&self, names: [&str; 2]) -> &str {
        names.into_iter().map(|name| self.text(name)).find(|text| !text.is_empty()).unwrap_or_default()
    }
    fn number(&self, name: &str) -> f64 {
        self[name].as_f64().unwrap_or_default()
    }
    fn is_set(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(is) => *is,
            Value::Number(number) => number.as_f64() != Some(0.0),
            Value::String(text) => !text.is_empty(),
            Value::Array(list) => !list.is_empty(),
            Value::Object(map) => !map.is_empty(),
        }
    }
}

struct Spaced;
impl Formatter for Spaced {
    fn begin_array_value<W: ?Sized + Write>(&mut self, out: &mut W, is_first: bool) -> io::Result<()> {
        if is_first {
            Ok(())
        } else {
            out.write_all(b", ")
        }
    }
    fn begin_object_key<W: ?Sized + Write>(&mut self, out: &mut W, is_first: bool) -> io::Result<()> {
        if is_first {
            Ok(())
        } else {
            out.write_all(b", ")
        }
    }
    fn begin_object_value<W: ?Sized + Write>(&mut self, out: &mut W) -> io::Result<()> {
        out.write_all(b": ")
    }
}
/// JSON on one line, with a space after every comma and colon.
pub fn json(value: &impl Serialize) -> String {
    let mut out = Vec::new();
    value.serialize(&mut Serializer::with_formatter(&mut out, Spaced)).unwrap();
    String::from_utf8(out).unwrap()
}
pub fn json_indented(value: &impl Serialize, spaces: usize) -> String {
    let (mut out, indent) = (Vec::new(), " ".repeat(spaces));
    value.serialize(&mut Serializer::with_formatter(&mut out, PrettyFormatter::with_indent(indent.as_bytes()))).unwrap();
    String::from_utf8(out).unwrap()
}

/// What a JSON file holds, or nothing where there is no file.
pub fn read(path: &str) -> Result<Value> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).map_err(|error| format!("{path}: {error}"))?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Value::Null),
        Err(error) => Err(error.into()),
    }
}

fn decoded(bytes: &[u8]) -> String {
    bytes.utf8_chunks().map(|chunk| chunk.valid()).collect()
}
/// One line of JSON. Half of a character pair, as some agents cut their texts, does not cost the whole line.
pub fn parsed(bytes: &[u8]) -> Option<Value> {
    if let Ok(value) = serde_json::from_slice(bytes) {
        return Some(value);
    }
    let text = decoded(bytes);
    let halves: &Regex = pattern!(r"\\u[dD][89abAB][0-9a-fA-F]{2}\\u[dD][c-fC-F][0-9a-fA-F]{2}|\\u[dD][89a-fA-F][0-9a-fA-F]{2}|\\.");
    let whole = halves.replace_all(&text, |found: &regex::Captures| if found[0].len() == 6 { "\\ufffd".to_string() } else { found[0].to_string() });
    serde_json::from_str(&whole).ok()
}

/// One packed batch follows another. The last may still be being written; what came before it counts.
fn unpacked(mut packed: &[u8]) -> Vec<u8> {
    let mut whole = vec![];
    while !packed.is_empty() {
        let before = packed.len();
        match StreamingDecoder::new(&mut packed) {
            Ok(mut batch) => {
                if batch.read_to_end(&mut whole).is_err() {
                    break;
                }
            }
            Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => {
                packed = packed.get(length as usize..).unwrap_or_default();
            }
            Err(_) => break,
        }
        if packed.len() == before {
            break;
        }
    }
    whole
}

/// The lines of a file that lie between two positions; one that is still being written is left for later.
pub struct Lines {
    file: Box<dyn BufRead>,
    at: u64,
    end: u64,
}
pub fn lines(path: &str) -> Result<Lines> {
    lines_between(path, 0, u64::MAX)
}
pub fn lines_between(path: &str, start: u64, end: u64) -> Result<Lines> {
    if is_packed(path) {
        return Ok(Lines { file: Box::new(Cursor::new(unpacked(&std::fs::read(path)?))), at: 0, end: u64::MAX });
    }
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(start))?;
    Ok(Lines { file: Box::new(BufReader::with_capacity(1 << 16, file)), at: start, end })
}
fn is_packed(path: &str) -> bool {
    path.ends_with(".zst") || path.ends_with(".zstd")
}
impl Iterator for Lines {
    type Item = Value;
    fn next(&mut self) -> Option<Value> {
        let mut line = Vec::new();
        loop {
            line.clear();
            self.at += self.file.read_until(b'\n', &mut line).ok().filter(|count| *count > 0)? as u64;
            if self.at > self.end {
                return None;
            }
            if let Some(value) = parsed(&line) {
                return Some(value);
            }
        }
    }
}
pub fn read_text(path: &str, limit: u64) -> Result<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    Ok(decoded(&bytes))
}
