/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! EON patch: Media Source Extensions (https://w3c.github.io/media-source/).
//!
//! The script side (`MediaSource`, `SourceBuffer` in `servo-script`) talks to these
//! traits; a back end that can do MSE (GStreamer 1.24+, through GstMse) implements them.
//! A back end that cannot keeps the default of `Backend::create_media_source`: `None`.

use std::any::Any;
use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// `SourceBuffer.mode`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum AppendMode {
    Segments,
    Sequence,
}

/// `MediaSource.readyState`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum ReadyState {
    Closed,
    Open,
    Ended,
}

/// The argument of `MediaSource.endOfStream()`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum EndOfStreamError {
    None,
    Network,
    Decode,
}

/// What a media source tells the page, in the spec's event names.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum MediaSourceEvent {
    SourceOpen,
    SourceEnded,
    SourceClose,
}

/// What a source buffer tells the page, in the spec's event names.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum SourceBufferEvent {
    UpdateStart,
    Update,
    UpdateEnd,
    Error,
    Abort,
}

/// Why an MSE call failed, mapped to the DOM exception the spec names.
#[derive(Clone, Debug, PartialEq)]
pub enum MseError {
    /// `NotSupportedError`.
    NotSupported,
    /// `InvalidStateError`.
    InvalidState,
    /// `QuotaExceededError`.
    QuotaExceeded,
    /// `TypeError`.
    Type(String),
    /// `InvalidAccessError`.
    InvalidAccess,
    /// Anything else the back end reports.
    Backend(String),
}

pub trait SourceBuffer: Send + Sync {
    fn append_buffer(&self, data: Vec<u8>) -> Result<(), MseError>;
    fn abort(&self) -> Result<(), MseError>;
    fn remove(&self, start: f64, end: f64) -> Result<(), MseError>;
    fn change_type(&self, mime: &str) -> Result<(), MseError>;
    fn updating(&self) -> bool;
    fn buffered(&self) -> Vec<Range<f64>>;
    fn mode(&self) -> AppendMode;
    fn set_mode(&self, mode: AppendMode) -> Result<(), MseError>;
    fn timestamp_offset(&self) -> f64;
    fn set_timestamp_offset(&self, offset: f64) -> Result<(), MseError>;
    fn append_window_start(&self) -> f64;
    fn set_append_window_start(&self, start: f64) -> Result<(), MseError>;
    fn append_window_end(&self) -> f64;
    fn set_append_window_end(&self, end: f64) -> Result<(), MseError>;
    fn as_any(&self) -> &dyn Any;
}

pub trait MediaSource: Send + Sync {
    fn ready_state(&self) -> ReadyState;
    /// Seconds; NaN while unknown, infinity for a live stream.
    fn duration(&self) -> f64;
    fn set_duration(&self, duration: f64) -> Result<(), MseError>;
    /// A new source buffer for `mime`; `events` receives its events.
    fn add_source_buffer(
        &self,
        mime: &str,
        events: Box<dyn Fn(SourceBufferEvent) + Send + Sync>,
    ) -> Result<Arc<dyn SourceBuffer>, MseError>;
    fn remove_source_buffer(&self, buffer: &Arc<dyn SourceBuffer>) -> Result<(), MseError>;
    fn end_of_stream(&self, error: EndOfStreamError) -> Result<(), MseError>;
    fn set_live_seekable_range(&self, start: f64, end: f64) -> Result<(), MseError>;
    fn clear_live_seekable_range(&self) -> Result<(), MseError>;
    fn as_any(&self) -> &dyn Any;
}
