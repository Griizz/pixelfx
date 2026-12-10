//! Line framing and `rpc_chunk` reassembly for the `omp --mode rpc` stdout stream.

use std::fmt;
use std::io::{self, BufRead};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::Deserialize;
use serde_json::Value;

/// `maxReassembledFrameBytes` of the spec, until the ready frame says otherwise.
pub const DEFAULT_MAX_REASSEMBLED: usize = 64 * 1024 * 1024;

/// Longest physical line the reader keeps. Servers cap physical frames at
/// 1 MiB; the slack above the reassembly limit only bounds a broken peer.
pub const MAX_LINE: usize = DEFAULT_MAX_REASSEMBLED + 1024 * 1024;

/// Why a line or a chunk sequence was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// The line (or the reassembled payload) is not valid JSON.
    Json(String),
    /// The JSON value is not an object.
    NotAnObject,
    /// An `rpc_chunk` frame lacks a field or has one of the wrong type.
    ChunkShape(String),
    /// The sequence declares more than the reassembly limit.
    TooLarge { byte_length: u64, limit: usize },
    /// A chunk of another sequence arrived while one was open.
    Interleaved { open: String, got: String },
    /// A regular frame arrived while a sequence was open.
    Interrupted { chunk_id: String },
    /// The chunk index is not the next expected one (also: a sequence that
    /// does not start at index 0).
    OutOfOrder { chunk_id: String, expected: u64, got: u64 },
    /// `count` or `byteLength` changed within a sequence, or `count` is 0.
    Inconsistent { chunk_id: String },
    /// The decoded bytes exceed the declared `byteLength`.
    Overrun { chunk_id: String },
    /// The sequence ended with fewer bytes than `byteLength`.
    Short { chunk_id: String, received: usize, declared: u64 },
    /// `data` is not valid base64.
    Base64(String),
    /// The reassembled bytes are not UTF-8.
    Utf8(String),
    /// A physical line exceeded [`MAX_LINE`]; it was skipped.
    LineTooLong,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid JSON frame: {e}"),
            Self::NotAnObject => f.write_str("frame is not a JSON object"),
            Self::ChunkShape(e) => write!(f, "malformed rpc_chunk: {e}"),
            Self::TooLarge { byte_length, limit } => {
                write!(f, "chunked frame of {byte_length} bytes exceeds the {limit} byte limit")
            }
            Self::Interleaved { open, got } => {
                write!(f, "chunk of sequence {got} interleaved into open sequence {open}")
            }
            Self::Interrupted { chunk_id } => {
                write!(f, "chunk sequence {chunk_id} interrupted by another frame")
            }
            Self::OutOfOrder { chunk_id, expected, got } => {
                write!(f, "chunk {got} of sequence {chunk_id} arrived, expected {expected}")
            }
            Self::Inconsistent { chunk_id } => {
                write!(f, "chunk sequence {chunk_id} changed its count or byteLength")
            }
            Self::Overrun { chunk_id } => {
                write!(f, "chunk sequence {chunk_id} carries more than its byteLength")
            }
            Self::Short { chunk_id, received, declared } => {
                write!(f, "chunk sequence {chunk_id} ended with {received} of {declared} bytes")
            }
            Self::Base64(e) => write!(f, "invalid base64 in rpc_chunk: {e}"),
            Self::Utf8(e) => write!(f, "reassembled frame is not UTF-8: {e}"),
            Self::LineTooLong => f.write_str("line exceeds the maximum frame size"),
        }
    }
}

impl std::error::Error for FrameError {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chunk {
    chunk_id: String,
    index: u64,
    count: u64,
    byte_length: u64,
    data: String,
}

struct Pending {
    chunk_id: String,
    count: u64,
    byte_length: usize,
    next: u64,
    buf: Vec<u8>,
}

/// Turns stdout lines into logical frames, reassembling `rpc_chunk` sequences.
///
/// A sequence must be uninterrupted. Any violation drops the open sequence and
/// is reported; the frame that violated it is dropped too (a conforming server
/// never causes this), and the next line starts clean.
pub struct FrameDecoder {
    max_reassembled: usize,
    pending: Option<Pending>,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_REASSEMBLED)
    }
}

impl FrameDecoder {
    pub fn new(max_reassembled: usize) -> Self {
        Self { max_reassembled, pending: None }
    }

    pub fn set_max_reassembled(&mut self, limit: usize) {
        self.max_reassembled = limit;
    }

    /// Feeds one line (without its newline). `Ok(None)` means a chunk was
    /// accepted and the sequence is still open.
    pub fn push_line(&mut self, line: &[u8]) -> Result<Option<Value>, FrameError> {
        let value: Value = serde_json::from_slice(line).map_err(|e| FrameError::Json(e.to_string()))?;
        let is_chunk = value.get("type").and_then(Value::as_str) == Some("rpc_chunk");
        if !is_chunk {
            if let Some(p) = self.pending.take() {
                return Err(FrameError::Interrupted { chunk_id: p.chunk_id });
            }
            return if value.is_object() { Ok(Some(value)) } else { Err(FrameError::NotAnObject) };
        }
        let chunk: Chunk = serde_json::from_value(value).map_err(|e| {
            self.pending = None;
            FrameError::ChunkShape(e.to_string())
        })?;
        self.chunk(chunk).inspect_err(|_| self.pending = None)
    }

    fn chunk(&mut self, c: Chunk) -> Result<Option<Value>, FrameError> {
        let p = match &mut self.pending {
            Some(p) => {
                if p.chunk_id != c.chunk_id {
                    return Err(FrameError::Interleaved { open: p.chunk_id.clone(), got: c.chunk_id });
                }
                if p.count != c.count || p.byte_length as u64 != c.byte_length {
                    return Err(FrameError::Inconsistent { chunk_id: c.chunk_id });
                }
                if p.next != c.index {
                    return Err(FrameError::OutOfOrder { chunk_id: c.chunk_id, expected: p.next, got: c.index });
                }
                p
            }
            None => {
                if c.index != 0 {
                    return Err(FrameError::OutOfOrder { chunk_id: c.chunk_id, expected: 0, got: c.index });
                }
                if c.count == 0 {
                    return Err(FrameError::Inconsistent { chunk_id: c.chunk_id });
                }
                let byte_length = usize::try_from(c.byte_length)
                    .ok()
                    .filter(|&n| n <= self.max_reassembled)
                    .ok_or(FrameError::TooLarge { byte_length: c.byte_length, limit: self.max_reassembled })?;
                self.pending.insert(Pending {
                    chunk_id: c.chunk_id.clone(),
                    count: c.count,
                    byte_length,
                    next: 0,
                    // Grow with the data: the declared length is not trusted for allocation.
                    buf: Vec::with_capacity(byte_length.min(1 << 20)),
                })
            }
        };
        let bytes = STANDARD.decode(&c.data).map_err(|e| FrameError::Base64(e.to_string()))?;
        if p.buf.len() + bytes.len() > p.byte_length {
            return Err(FrameError::Overrun { chunk_id: c.chunk_id });
        }
        p.buf.extend_from_slice(&bytes);
        p.next += 1;
        if p.next < p.count {
            return Ok(None);
        }
        let p = self.pending.take().expect("pending sequence");
        if p.buf.len() != p.byte_length {
            return Err(FrameError::Short {
                chunk_id: p.chunk_id,
                received: p.buf.len(),
                declared: p.byte_length as u64,
            });
        }
        let text = String::from_utf8(p.buf).map_err(|e| FrameError::Utf8(e.to_string()))?;
        match serde_json::from_str::<Value>(&text) {
            Ok(v) if v.is_object() => Ok(Some(v)),
            Ok(_) => Err(FrameError::NotAnObject),
            Err(e) => Err(FrameError::Json(e.to_string())),
        }
    }
}

/// What [`LineReader::next_line`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStatus {
    /// A line is available from [`LineReader::line`].
    Line,
    /// A line longer than the limit was skipped through its newline.
    TooLong,
    Eof,
}

/// Newline framing with a bounded line length. Reuses one buffer.
pub struct LineReader<R> {
    inner: R,
    limit: usize,
    buf: Vec<u8>,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self::with_limit(inner, MAX_LINE)
    }

    pub fn with_limit(inner: R, limit: usize) -> Self {
        Self { inner, limit, buf: Vec::new() }
    }

    /// The last line read, without its terminator.
    pub fn line(&self) -> &[u8] {
        &self.buf
    }

    /// Reads up to the next `\n`. A final line without a newline counts as a line.
    pub fn next_line(&mut self) -> io::Result<LineStatus> {
        self.buf.clear();
        let mut overflow = false;
        loop {
            let avail = match self.inner.fill_buf() {
                Ok(a) => a,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            if avail.is_empty() {
                return Ok(if overflow {
                    LineStatus::TooLong
                } else if self.buf.is_empty() {
                    LineStatus::Eof
                } else {
                    LineStatus::Line
                });
            }
            let newline = avail.iter().position(|&b| b == b'\n');
            let take = newline.unwrap_or(avail.len());
            if !overflow {
                if self.buf.len() + take > self.limit {
                    overflow = true;
                    self.buf.clear();
                } else {
                    self.buf.extend_from_slice(&avail[..take]);
                }
            }
            self.inner.consume(take + usize::from(newline.is_some()));
            if newline.is_some() {
                return Ok(if overflow { LineStatus::TooLong } else { LineStatus::Line });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chunk_lines(chunk_id: &str, payload: &[u8], size: usize) -> Vec<String> {
        let parts: Vec<&[u8]> = payload.chunks(size).collect();
        parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                json!({
                    "type": "rpc_chunk", "chunkId": chunk_id, "index": i, "count": parts.len(),
                    "byteLength": payload.len(), "data": STANDARD.encode(part),
                })
                .to_string()
            })
            .collect()
    }

    fn feed(d: &mut FrameDecoder, lines: &[String]) -> Vec<Result<Option<Value>, FrameError>> {
        lines.iter().map(|l| d.push_line(l.as_bytes())).collect()
    }

    #[test]
    fn plain_frame_passes_through() {
        let mut d = FrameDecoder::default();
        let v = d.push_line(br#"{"type":"agent_start"}"#).unwrap().unwrap();
        assert_eq!(v["type"], "agent_start");
    }

    #[test]
    fn non_object_and_garbage_are_rejected() {
        let mut d = FrameDecoder::default();
        assert_eq!(d.push_line(b"[1]"), Err(FrameError::NotAnObject));
        assert!(matches!(d.push_line(b"{nope"), Err(FrameError::Json(_))));
        assert!(matches!(d.push_line(&[b'{', 0xff, b'}']), Err(FrameError::Json(_))));
    }

    #[test]
    fn reassembles_chunks_in_order() {
        let payload = serde_json::to_vec(&json!({"type":"response","data":{"text":"héllo wörld ✓"}})).unwrap();
        let mut d = FrameDecoder::default();
        // A size that splits inside multi-byte characters: bytes are joined before decoding.
        let out = feed(&mut d, &chunk_lines("rpc-1", &payload, 7));
        let n = out.len();
        assert!(n > 3);
        for r in &out[..n - 1] {
            assert_eq!(r, &Ok(None));
        }
        assert_eq!(out[n - 1].clone().unwrap().unwrap()["data"]["text"], "héllo wörld ✓");
        // The decoder is reusable.
        assert!(d.push_line(br#"{"type":"x"}"#).unwrap().is_some());
    }

    #[test]
    fn interleaved_sequence_is_rejected_and_state_resets() {
        let a = chunk_lines("a", br#"{"type":"aaaaaaaaaa"}"#, 6);
        let b = chunk_lines("b", br#"{"type":"bbbbbbbbbb"}"#, 6);
        let mut d = FrameDecoder::default();
        assert_eq!(d.push_line(a[0].as_bytes()), Ok(None));
        assert_eq!(
            d.push_line(b[0].as_bytes()),
            Err(FrameError::Interleaved { open: "a".into(), got: "b".into() })
        );
        // The rest of A no longer has an open sequence.
        assert!(matches!(d.push_line(a[1].as_bytes()), Err(FrameError::OutOfOrder { expected: 0, got: 1, .. })));
        assert!(d.push_line(br#"{"type":"ok"}"#).unwrap().is_some());
    }

    #[test]
    fn regular_frame_interrupts_a_sequence() {
        let a = chunk_lines("a", br#"{"type":"aaaaaaaaaa"}"#, 6);
        let mut d = FrameDecoder::default();
        assert_eq!(d.push_line(a[0].as_bytes()), Ok(None));
        assert_eq!(
            d.push_line(br#"{"type":"agent_start"}"#),
            Err(FrameError::Interrupted { chunk_id: "a".into() })
        );
        assert!(matches!(d.push_line(a[1].as_bytes()), Err(FrameError::OutOfOrder { .. })));
    }

    #[test]
    fn out_of_order_and_repeated_chunks_are_rejected() {
        let a = chunk_lines("a", br#"{"type":"aaaaaaaaaaaaaaaa"}"#, 6);
        assert!(a.len() >= 4);
        let mut d = FrameDecoder::default();
        d.push_line(a[0].as_bytes()).unwrap();
        assert!(matches!(d.push_line(a[2].as_bytes()), Err(FrameError::OutOfOrder { expected: 1, got: 2, .. })));
        d.push_line(a[0].as_bytes()).unwrap();
        d.push_line(a[1].as_bytes()).unwrap();
        assert!(matches!(d.push_line(a[1].as_bytes()), Err(FrameError::OutOfOrder { expected: 2, got: 1, .. })));
    }

    #[test]
    fn changed_count_or_length_is_rejected() {
        let mut d = FrameDecoder::default();
        let first = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":2,"byteLength":4,"data":STANDARD.encode("{\"a")});
        let bad_count = json!({"type":"rpc_chunk","chunkId":"a","index":1,"count":3,"byteLength":4,"data":STANDARD.encode("\"}")});
        let bad_len = json!({"type":"rpc_chunk","chunkId":"a","index":1,"count":2,"byteLength":5,"data":STANDARD.encode("\"}")});
        for bad in [bad_count, bad_len] {
            d.push_line(first.to_string().as_bytes()).unwrap();
            assert!(matches!(d.push_line(bad.to_string().as_bytes()), Err(FrameError::Inconsistent { .. })));
        }
    }

    #[test]
    fn byte_length_overrun_and_shortfall_are_rejected() {
        let payload = br#"{"type":"response","k":"vvvvvvvv"}"#;
        let mut lines = chunk_lines("a", payload, 10);
        // Declared length one short: the last chunk overruns.
        let shorter: Vec<String> = lines
            .iter()
            .map(|l| {
                let mut v: Value = serde_json::from_str(l).unwrap();
                v["byteLength"] = json!(payload.len() - 1);
                v.to_string()
            })
            .collect();
        let mut d = FrameDecoder::default();
        let out = feed(&mut d, &shorter);
        assert!(matches!(out.last().unwrap(), Err(FrameError::Overrun { .. })));

        // Declared length one long: the sequence ends short.
        for l in &mut lines {
            let mut v: Value = serde_json::from_str(l).unwrap();
            v["byteLength"] = json!(payload.len() + 1);
            *l = v.to_string();
        }
        let out = feed(&mut d, &lines);
        assert!(matches!(out.last().unwrap(), Err(FrameError::Short { received, declared, .. })
            if *received == payload.len() && *declared == payload.len() as u64 + 1));
    }

    #[test]
    fn sequence_over_the_limit_is_rejected_at_its_first_chunk() {
        let mut d = FrameDecoder::new(100);
        let line = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":2,"byteLength":101,"data":"e30="});
        assert_eq!(
            d.push_line(line.to_string().as_bytes()),
            Err(FrameError::TooLarge { byte_length: 101, limit: 100 })
        );
        // The default limit is 64 MiB; a declared 64 MiB + 1 is refused without allocating it.
        let mut d = FrameDecoder::default();
        let line = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":65,"byteLength":DEFAULT_MAX_REASSEMBLED + 1,"data":"e30="});
        assert!(matches!(d.push_line(line.to_string().as_bytes()), Err(FrameError::TooLarge { .. })));
    }

    #[test]
    fn bad_base64_utf8_and_payload_shape_are_rejected() {
        let mut d = FrameDecoder::default();
        let bad_b64 = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":1,"byteLength":2,"data":"!!"});
        assert!(matches!(d.push_line(bad_b64.to_string().as_bytes()), Err(FrameError::Base64(_))));

        let bytes = [b'{', 0xff, b'}'];
        let bad_utf8 = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":1,"byteLength":3,"data":STANDARD.encode(bytes)});
        assert!(matches!(d.push_line(bad_utf8.to_string().as_bytes()), Err(FrameError::Utf8(_))));

        let array = json!({"type":"rpc_chunk","chunkId":"a","index":0,"count":1,"byteLength":2,"data":STANDARD.encode("[]")});
        assert_eq!(d.push_line(array.to_string().as_bytes()), Err(FrameError::NotAnObject));

        let missing = json!({"type":"rpc_chunk","chunkId":"a","index":0});
        assert!(matches!(d.push_line(missing.to_string().as_bytes()), Err(FrameError::ChunkShape(_))));
    }

    #[test]
    fn line_reader_splits_and_bounds_lines() {
        let data = b"{\"a\":1}\n\nsecond\nTHIS LINE IS FAR TOO LONG\nlast-no-newline";
        let mut r = LineReader::with_limit(io::BufReader::with_capacity(4, &data[..]), 16);
        let mut seen = Vec::new();
        loop {
            match r.next_line().unwrap() {
                LineStatus::Line => seen.push(String::from_utf8(r.line().to_vec()).unwrap()),
                LineStatus::TooLong => seen.push("<too long>".into()),
                LineStatus::Eof => break,
            }
        }
        assert_eq!(seen, ["{\"a\":1}", "", "second", "<too long>", "last-no-newline"]);
    }
}
