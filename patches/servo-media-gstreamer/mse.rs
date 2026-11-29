/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! EON patch: Media Source Extensions over GStreamer's GstMse (gst-plugins-bad 1.24+).
//!
//! GstMse implements the spec's MediaSource and SourceBuffer, including the coded frame
//! processing; this module maps them onto `servo_media_player::mse`. The player plays a
//! media source through playbin3's `mse://` source (`msesrc`), attached in `source-setup`.

use std::any::Any;
use std::ops::Range;
use std::sync::{Arc, Once};

use gstreamer::prelude::*;
use gstreamer_mse as gst_mse;
use servo_media_player::mse::{
    AppendMode, EndOfStreamError, MediaSource, MediaSourceEvent, MseError, ReadyState,
    SourceBuffer, SourceBufferEvent,
};

/// `msesrc` ships with rank "none", so playbin3 would not pick it for `mse://`; and Servo
/// loads a fixed list of plugins on Windows and macOS, which does not name it. Make both
/// right once.
pub(crate) fn ensure_msesrc() -> bool {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let registry = gstreamer::Registry::get();
        if registry.find_plugin("mse").is_none() {
            if let Ok(exe) = std::env::current_exe() {
                let name = if cfg!(windows) { "gstmse.dll" } else if cfg!(target_os = "macos") { "lib/libgstmse.dylib" } else { "libgstmse.so" };
                if let Some(dir) = exe.parent() {
                    if let Ok(plugin) = gstreamer::Plugin::load_file(dir.join(name)) {
                        let _ = registry.add_plugin(&plugin);
                    }
                }
            }
        }
        if let Some(feature) = registry.lookup_feature("msesrc") {
            feature.set_rank(gstreamer::Rank::PRIMARY);
        }
    });
    gstreamer::ElementFactory::find("msesrc").is_some()
}

fn error(e: glib::Error) -> MseError {
    match e.kind::<gst_mse::MediaSourceError>() {
        Some(gst_mse::MediaSourceError::InvalidState) => MseError::InvalidState,
        Some(gst_mse::MediaSourceError::Type) => MseError::Type(e.message().to_owned()),
        Some(gst_mse::MediaSourceError::NotSupported) => MseError::NotSupported,
        Some(gst_mse::MediaSourceError::QuotaExceeded) => MseError::QuotaExceeded,
        Some(gst_mse::MediaSourceError::NotFound) => MseError::InvalidState,
        _ => MseError::Backend(e.message().to_owned()),
    }
}

fn seconds(t: Option<gstreamer::ClockTime>) -> f64 {
    t.map_or(f64::NAN, |t| t.nseconds() as f64 / 1e9)
}

/// A time in seconds as GStreamer's unsigned clock time: negative is refused (GstMse
/// cannot hold it), infinity means "none".
fn clock(s: f64) -> Result<Option<gstreamer::ClockTime>, MseError> {
    if s.is_nan() || s < 0.0 {
        return Err(MseError::Type(format!("{s} is not a time GStreamer can hold")));
    }
    if s.is_infinite() {
        return Ok(None);
    }
    Ok(Some(gstreamer::ClockTime::from_nseconds((s * 1e9) as u64)))
}

pub struct GStreamerMediaSource {
    pub(crate) inner: gst_mse::MediaSource,
}

impl GStreamerMediaSource {
    pub fn new(events: Box<dyn Fn(MediaSourceEvent) + Send + Sync>) -> Self {
        ensure_msesrc();
        let inner = gst_mse::MediaSource::new();
        let events: Arc<dyn Fn(MediaSourceEvent) + Send + Sync> = Arc::from(events);
        let e = events.clone();
        inner.connect_on_source_open(move |_| e(MediaSourceEvent::SourceOpen));
        let e = events.clone();
        inner.connect_on_source_ended(move |_| e(MediaSourceEvent::SourceEnded));
        let e = events;
        inner.connect_on_source_close(move |_| e(MediaSourceEvent::SourceClose));
        GStreamerMediaSource { inner }
    }
}

impl MediaSource for GStreamerMediaSource {
    fn ready_state(&self) -> ReadyState {
        match self.inner.ready_state() {
            gst_mse::MediaSourceReadyState::Open => ReadyState::Open,
            gst_mse::MediaSourceReadyState::Ended => ReadyState::Ended,
            _ => ReadyState::Closed,
        }
    }

    fn duration(&self) -> f64 {
        match self.inner.duration() {
            Some(t) if t == gstreamer::ClockTime::MAX => f64::INFINITY,
            t => seconds(t),
        }
    }

    fn set_duration(&self, duration: f64) -> Result<(), MseError> {
        self.inner.set_duration(clock(duration)?).map_err(error)
    }

    fn add_source_buffer(
        &self,
        mime: &str,
        events: Box<dyn Fn(SourceBufferEvent) + Send + Sync>,
    ) -> Result<Arc<dyn SourceBuffer>, MseError> {
        let inner = self.inner.add_source_buffer(mime).map_err(error)?;
        let events: Arc<dyn Fn(SourceBufferEvent) + Send + Sync> = Arc::from(events);
        let e = events.clone();
        inner.connect_on_update_start(move |_| e(SourceBufferEvent::UpdateStart));
        let e = events.clone();
        inner.connect_on_update(move |_| e(SourceBufferEvent::Update));
        let e = events.clone();
        inner.connect_on_update_end(move |_| e(SourceBufferEvent::UpdateEnd));
        let e = events.clone();
        inner.connect_on_error(move |_| e(SourceBufferEvent::Error));
        let e = events;
        inner.connect_on_abort(move |_| e(SourceBufferEvent::Abort));
        Ok(Arc::new(GStreamerSourceBuffer { inner }))
    }

    fn remove_source_buffer(&self, buffer: &Arc<dyn SourceBuffer>) -> Result<(), MseError> {
        let Some(buffer) = buffer.as_any().downcast_ref::<GStreamerSourceBuffer>() else {
            return Err(MseError::InvalidState);
        };
        self.inner.remove_source_buffer(&buffer.inner).map_err(error)
    }

    fn end_of_stream(&self, eos: EndOfStreamError) -> Result<(), MseError> {
        let eos = match eos {
            EndOfStreamError::None => gst_mse::MediaSourceEOSError::None,
            EndOfStreamError::Network => gst_mse::MediaSourceEOSError::Network,
            EndOfStreamError::Decode => gst_mse::MediaSourceEOSError::Decode,
        };
        self.inner.end_of_stream(eos).map_err(error)
    }

    fn set_live_seekable_range(&self, start: f64, end: f64) -> Result<(), MseError> {
        self.inner
            .set_live_seekable_range(clock(start)?, clock(end)?)
            .map_err(error)
    }

    fn clear_live_seekable_range(&self) -> Result<(), MseError> {
        self.inner.clear_live_seekable_range().map_err(error)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub struct GStreamerSourceBuffer {
    inner: gst_mse::SourceBuffer,
}

impl SourceBuffer for GStreamerSourceBuffer {
    fn append_buffer(&self, data: Vec<u8>) -> Result<(), MseError> {
        self.inner
            .append_buffer(gstreamer::Buffer::from_slice(data))
            .map_err(error)
    }

    fn abort(&self) -> Result<(), MseError> {
        self.inner.abort().map_err(error)
    }

    fn remove(&self, start: f64, end: f64) -> Result<(), MseError> {
        self.inner.remove(clock(start)?, clock(end)?).map_err(error)
    }

    fn change_type(&self, mime: &str) -> Result<(), MseError> {
        self.inner.change_content_type(mime).map_err(error)
    }

    fn updating(&self) -> bool {
        self.inner.is_updating()
    }

    fn buffered(&self) -> Vec<Range<f64>> {
        // The binding cannot convert this GArray of intervals; read it directly.
        let mut ranges = Vec::new();
        unsafe {
            let mut err = std::ptr::null_mut();
            let array = gst_mse::ffi::gst_source_buffer_get_buffered(
                glib::translate::ToGlibPtr::to_glib_none(&self.inner).0,
                &mut err,
            );
            if !err.is_null() {
                glib::ffi::g_error_free(err);
            }
            if array.is_null() {
                return ranges;
            }
            let len = (*array).len as usize;
            let data = (*array).data as *const gst_mse::ffi::GstSourceBufferInterval;
            for i in 0..len {
                let interval = &*data.add(i);
                ranges.push(interval.start as f64 / 1e9..interval.end as f64 / 1e9);
            }
            glib::ffi::g_array_unref(array);
        }
        ranges
    }

    fn mode(&self) -> AppendMode {
        match self.inner.append_mode() {
            gst_mse::SourceBufferAppendMode::Sequence => AppendMode::Sequence,
            _ => AppendMode::Segments,
        }
    }

    fn set_mode(&self, mode: AppendMode) -> Result<(), MseError> {
        let mode = match mode {
            AppendMode::Segments => gst_mse::SourceBufferAppendMode::Segments,
            AppendMode::Sequence => gst_mse::SourceBufferAppendMode::Sequence,
        };
        self.inner.set_append_mode(mode).map_err(error)
    }

    fn timestamp_offset(&self) -> f64 {
        self.inner
            .timestamp_offset()
            .map_or(0.0, |t| t.nseconds() as f64 / 1e9)
    }

    fn set_timestamp_offset(&self, offset: f64) -> Result<(), MseError> {
        self.inner.set_timestamp_offset(clock(offset)?).map_err(error)
    }

    fn append_window_start(&self) -> f64 {
        self.inner
            .append_window_start()
            .map_or(0.0, |t| t.nseconds() as f64 / 1e9)
    }

    fn set_append_window_start(&self, start: f64) -> Result<(), MseError> {
        self.inner.set_append_window_start(clock(start)?).map_err(error)
    }

    fn append_window_end(&self) -> f64 {
        match self.inner.append_window_end() {
            None => f64::INFINITY,
            Some(t) if t == gstreamer::ClockTime::MAX => f64::INFINITY,
            Some(t) => t.nseconds() as f64 / 1e9,
        }
    }

    fn set_append_window_end(&self, end: f64) -> Result<(), MseError> {
        self.inner.set_append_window_end(clock(end)?).map_err(error)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
