//! The SSE stream codec: line parsing (client side) + event emission
//! (server side).
//!
//! The line-parser semantics are extracted from tempura's own
//! consumers — `tools/bench/src/main.rs`'s hand-parser and the
//! `server/tests/streaming_boundaries.rs` SSE contract — so the crate
//! accepts exactly the streams tempura emits:
//!
//! - every event is a single `data: <payload>` line (`data: ` with the
//!   space — axum's `Event::default().data(..)` emission);
//! - the stream terminates with `data: [DONE]`;
//! - a failed request mid-stream emits an OpenAI-style error object
//!   (`{"error": {...}}`) instead of a chunk;
//! - keep-alive comment lines (`:`-prefixed) and any non-`data:` line
//!   (event/id/retry fields, blank separators) are ignored.
//!
//! Parsing is STRICT and fail-closed: a `data:` payload that is
//! neither a valid [`ChatCompletionChunk`] nor a valid
//! [`ErrorObject`] is an [`ParseError::MalformedData`], never a
//! silent skip. A payload tempura accepts that this parser rejects is
//! a defect in this crate.

use crate::chunk::ChatCompletionChunk;
use serde::{Deserialize, Serialize};

/// The OpenAI-style error body: tempura's 401 auth rejection and the
/// mid-stream engine-failure payload share this shape.
///
/// ```json
/// {"error": {"message": "...", "type": "...", "code": "..."}}
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ErrorObject {
    pub error: ErrorDetail,
}

/// The `error` member of [`ErrorObject`]. `message` and `type` are
/// required (tempura always emits both); `code` is optional because
/// some OpenAI-compatible backends omit it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ErrorDetail {
    pub message: String,
    #[serde(rename = "type")]
    pub error_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// One parsed SSE event from a `chat.completion.chunk` stream.
#[derive(Debug, Clone, PartialEq)]
pub enum SseItem {
    Chunk(ChatCompletionChunk),
    Error(ErrorObject),
    Done,
}

/// A `data:` payload that is neither a chunk nor an error object.
#[derive(Debug)]
pub enum ParseError {
    MalformedData {
        payload: String,
        chunk_error: serde_json::Error,
        error_object_error: serde_json::Error,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::MalformedData {
                payload,
                chunk_error,
                error_object_error,
            } => write!(
                f,
                "malformed SSE data payload {payload:?}: not a chunk ({chunk_error}) \
                 and not an error object ({error_object_error})"
            ),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse a single `data:` payload (the text after `data: `).
///
/// Chunks are tried first (the overwhelmingly common case); the
/// OpenAI error object second. The two shapes are disjoint: a chunk
/// requires `id`/`object`/`created`/`model`/`choices`, the error
/// object requires `error`.
pub fn parse_data_payload(payload: &str) -> Result<SseItem, ParseError> {
    match serde_json::from_str::<ChatCompletionChunk>(payload) {
        Ok(chunk) => Ok(SseItem::Chunk(chunk)),
        Err(chunk_error) => match serde_json::from_str::<ErrorObject>(payload) {
            Ok(err) => Ok(SseItem::Error(err)),
            Err(error_object_error) => Err(ParseError::MalformedData {
                payload: payload.to_string(),
                chunk_error,
                error_object_error,
            }),
        },
    }
}

/// The buffered SSE line parser: feed it raw stream text fragments in
/// arrival order, collect complete events.
///
/// Semantics extracted from tempura's hand-parsers (`tools/bench`):
/// lines are split on `\n`, trimmed (CRLF streams parse identically),
/// and only `data: `-prefixed lines carry events; a partial trailing
/// line stays buffered until the next feed (chunk-boundary
/// invariance: a JSON payload split across TCP chunks reassembles).
#[derive(Debug, Default)]
pub struct SseParser {
    buf: String,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed a fragment of stream text; returns the events from every
    /// line it completed. Partial trailing data stays buffered.
    pub fn feed(&mut self, text: &str) -> Result<Vec<SseItem>, ParseError> {
        self.buf.push_str(text);
        let mut items = Vec::new();
        while let Some(nl) = self.buf.find('\n') {
            let line: String = self.buf[..nl].trim().to_string();
            self.buf.drain(..=nl);
            process_line(&line, &mut items)?;
        }
        Ok(items)
    }

    /// End of stream: process any buffered final line (an event that
    /// arrived without a trailing newline). A stream that ended
    /// without `data: [DONE]` simply yields no [`SseItem::Done`].
    pub fn finish(&mut self) -> Result<Vec<SseItem>, ParseError> {
        let mut items = Vec::new();
        if self.buf.is_empty() {
            return Ok(items);
        }
        let line: String = self.buf.trim().to_string();
        self.buf.clear();
        process_line(&line, &mut items)?;
        Ok(items)
    }
}

fn process_line(line: &str, items: &mut Vec<SseItem>) -> Result<(), ParseError> {
    if let Some(data) = line.strip_prefix("data: ") {
        if data == "[DONE]" {
            items.push(SseItem::Done);
        } else {
            items.push(parse_data_payload(data)?);
        }
    }
    // Everything else — keep-alive comments, event/id/retry fields,
    // blank separators — is ignored, matching the hand-parsers.
    Ok(())
}

// --- server-side event emission (axum feature) -------------------------------

#[cfg(feature = "axum")]
pub use emit::{chunk_to_event, done_event, keep_alive};

#[cfg(feature = "axum")]
mod emit {
    use super::ChatCompletionChunk;
    use axum::response::sse::{Event, KeepAlive};

    /// Serialize a chunk into an axum SSE `Event` — the exact emitter
    /// tempura's relay uses (`Event::default().data(json)`).
    pub fn chunk_to_event(chunk: &ChatCompletionChunk) -> Result<Event, serde_json::Error> {
        let data = serde_json::to_string(chunk)?;
        Ok(Event::default().data(data))
    }

    /// The stream terminator event (`data: [DONE]`).
    pub fn done_event() -> Event {
        Event::default().data("[DONE]")
    }

    /// The default axum SSE keep-alive (tempura's relay setting).
    pub fn keep_alive() -> KeepAlive {
        KeepAlive::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_chunk() {
        let item = parse_data_payload(
            r#"{"id":"chatcmpl-test","object":"chat.completion.chunk","created":1700000000,"model":"test-model","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":null}]}"#,
        )
        .unwrap();
        match item {
            SseItem::Chunk(c) => {
                assert_eq!(c.id, "chatcmpl-test");
                assert_eq!(c.object, "chat.completion.chunk");
                assert_eq!(c.choices[0].delta.content.as_deref(), Some("Hello"));
                assert_eq!(c.choices[0].finish_reason, None);
                assert_eq!(c.usage, None);
            }
            other => panic!("expected chunk, got {other:?}"),
        }
    }

    #[test]
    fn parses_error_object() {
        let item = parse_data_payload(
            r#"{"error":{"message":"kv pool pressure","type":"server_error","code":"kv_pool_pressure"}}"#,
        )
        .unwrap();
        match item {
            SseItem::Error(e) => {
                assert_eq!(e.error.message, "kv pool pressure");
                assert_eq!(e.error.error_type, "server_error");
                assert_eq!(e.error.code.as_deref(), Some("kv_pool_pressure"));
            }
            other => panic!("expected error, got {other:?}"),
        }
    }

    #[test]
    fn parses_done_marker() {
        let mut p = SseParser::new();
        let items = p.feed("data: [DONE]\n\n").unwrap();
        assert_eq!(items, vec![SseItem::Done]);
    }

    #[test]
    fn rejects_malformed_payload_fail_closed() {
        let err = parse_data_payload("not json at all").unwrap_err();
        assert!(matches!(err, ParseError::MalformedData { .. }));
        // a JSON object that is neither chunk nor error object
        let err = parse_data_payload(r#"{"foo": 1}"#).unwrap_err();
        assert!(matches!(err, ParseError::MalformedData { .. }));
    }

    #[test]
    fn feed_buffers_partial_lines() {
        let mut p = SseParser::new();
        assert!(p.feed("data: {\"id\":\"a\"").unwrap().is_empty());
        let items = p
            .feed(
                ",\"object\":\"chat.completion.chunk\",\"created\":0,\"model\":\"m\",\
                 \"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":null}]}\n",
            )
            .unwrap();
        assert_eq!(items.len(), 1);
        assert!(matches!(items[0], SseItem::Chunk(_)));
    }

    #[test]
    fn ignores_keepalive_and_non_data_lines() {
        let mut p = SseParser::new();
        let items = p
            .feed(": keep-alive\n\nevent: message\ndata: [DONE]\n\n")
            .unwrap();
        assert_eq!(items, vec![SseItem::Done]);
    }

    #[test]
    fn finish_flushes_unterminated_tail() {
        let mut p = SseParser::new();
        assert!(p.feed("data: [DONE]").unwrap().is_empty());
        let items = p.finish().unwrap();
        assert_eq!(items, vec![SseItem::Done]);
        // finish is idempotent on an empty buffer
        assert!(p.finish().unwrap().is_empty());
    }

    #[test]
    fn crlf_lines_parse_identically() {
        let mut p = SseParser::new();
        let items = p.feed("data: [DONE]\r\n\r\n").unwrap();
        assert_eq!(items, vec![SseItem::Done]);
    }
}
