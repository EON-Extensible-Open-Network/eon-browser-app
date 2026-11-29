/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! EON patch: <https://w3c.github.io/media-source/#sourcebuffer>
//!
//! The coded frame processing is the media back end's (GStreamer's GstMse); this object
//! checks what the page may do, hands the bytes over and turns the back end's signals
//! into the spec's events.

use std::sync::{Arc, Mutex};

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::reflect_dom_object;
use servo_media::player::mse::{
    AppendMode as BackendAppendMode, MseError, SourceBuffer as BackendSourceBuffer,
    SourceBufferEvent,
};
use stylo_atoms::Atom;

use crate::dom::bindings::buffer_source::get_buffer_source_copy;
use crate::dom::bindings::codegen::Bindings::SourceBufferBinding::{
    AppendMode, SourceBufferMethods,
};
use crate::dom::bindings::codegen::UnionTypes::ArrayBufferViewOrArrayBuffer;
use crate::dom::bindings::error::{Error, ErrorResult};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::media::mediasource::MediaSource;
use crate::dom::timeranges::{TimeRanges, TimeRangesContainer};

pub(crate) fn dom_error(error: MseError) -> Error {
    match error {
        MseError::NotSupported => Error::NotSupported(None),
        MseError::InvalidState => Error::InvalidState(None),
        MseError::QuotaExceeded => Error::QuotaExceeded {
            quota: None,
            requested: None,
        },
        MseError::InvalidAccess => Error::InvalidAccess(None),
        MseError::Type(message) => Error::Type(script_bindings::cformat!("{message}")),
        MseError::Backend(message) => Error::InvalidState(Some(message)),
    }
}

/// Where the back end's signals (on GStreamer's threads) find this object once it exists.
pub(crate) type EventSlot<T> = Arc<Mutex<Option<Trusted<T>>>>;

#[dom_struct]
pub(crate) struct SourceBuffer {
    eventtarget: EventTarget,
    #[ignore_malloc_size_of = "servo_media"]
    #[no_trace]
    backend: Arc<dyn BackendSourceBuffer>,
    /// The media source this buffer belongs to; empty once it has been removed from it.
    parent: MutNullableDom<MediaSource>,
    #[ignore_malloc_size_of = "a reference to this object"]
    #[no_trace]
    slot: EventSlot<SourceBuffer>,
}

impl SourceBuffer {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        parent: &MediaSource,
        backend: Arc<dyn BackendSourceBuffer>,
        slot: EventSlot<SourceBuffer>,
    ) -> DomRoot<SourceBuffer> {
        let this = reflect_dom_object(
            cx,
            Box::new(SourceBuffer {
                eventtarget: EventTarget::new_inherited(),
                backend,
                parent: MutNullableDom::new(Some(parent)),
                slot: slot.clone(),
            }),
            global,
        );
        *slot.lock().unwrap() = Some(Trusted::new(&*this));
        this
    }

    /// The closure the back end calls with this buffer's events, from any thread.
    pub(crate) fn event_sink(
        global: &GlobalScope,
        slot: EventSlot<SourceBuffer>,
    ) -> Box<dyn Fn(SourceBufferEvent) + Send + Sync> {
        let task_source = Mutex::new(global.task_manager().media_element_task_source().to_sendable());
        Box::new(move |event| {
            let Some(this) = slot.lock().unwrap().clone() else {
                return;
            };
            task_source.lock().unwrap().queue(task!(source_buffer_event: move |cx| {
                let this = this.root();
                let name = match event {
                    SourceBufferEvent::UpdateStart => "updatestart",
                    SourceBufferEvent::Update => "update",
                    SourceBufferEvent::UpdateEnd => "updateend",
                    SourceBufferEvent::Error => "error",
                    SourceBufferEvent::Abort => "abort",
                };
                log::debug!("mse: SourceBuffer event {name}");
                this.upcast::<EventTarget>().fire_event(cx, Atom::from(name));
            }));
        })
    }

    pub(crate) fn backend(&self) -> Arc<dyn BackendSourceBuffer> {
        self.backend.clone()
    }

    /// Removed from its media source: no more events, and the page's calls fail.
    pub(crate) fn detach(&self) {
        self.parent.set(None);
        self.slot.lock().unwrap().take();
    }

    fn check_attached(&self) -> ErrorResult {
        match self.parent.get() {
            Some(parent) if parent.is_open_or_ended() => Ok(()),
            _ => Err(Error::InvalidState(None)),
        }
    }

    fn check_not_updating(&self) -> ErrorResult {
        self.check_attached()?;
        if self.backend.updating() {
            return Err(Error::InvalidState(None));
        }
        Ok(())
    }

    /// An `ended` media source opens again when the page changes a buffer.
    fn reopen_if_ended(&self) {
        if let Some(parent) = self.parent.get() {
            parent.reopen_if_ended();
        }
    }
}

impl SourceBufferMethods<crate::DomTypeHolder> for SourceBuffer {
    fn Mode(&self) -> AppendMode {
        match self.backend.mode() {
            BackendAppendMode::Segments => AppendMode::Segments,
            BackendAppendMode::Sequence => AppendMode::Sequence,
        }
    }

    fn SetMode(&self, mode: AppendMode) -> ErrorResult {
        self.check_not_updating()?;
        self.reopen_if_ended();
        let mode = match mode {
            AppendMode::Segments => BackendAppendMode::Segments,
            AppendMode::Sequence => BackendAppendMode::Sequence,
        };
        self.backend.set_mode(mode).map_err(dom_error)
    }

    fn Updating(&self) -> bool {
        self.backend.updating()
    }

    fn Buffered(&self, cx: &mut JSContext) -> DomRoot<TimeRanges> {
        // Removed from its source: nothing buffered (the spec throws; pages do not rely on it).
        let mut ranges = TimeRangesContainer::default();
        if self.parent.get().is_some() {
            for range in self.backend.buffered() {
                let _ = ranges.add(range.start, range.end);
            }
        }
        TimeRanges::new(cx, self.global().as_window(), ranges)
    }

    fn TimestampOffset(&self) -> Finite<f64> {
        Finite::wrap(self.backend.timestamp_offset())
    }

    fn SetTimestampOffset(&self, offset: Finite<f64>) -> ErrorResult {
        self.check_not_updating()?;
        self.reopen_if_ended();
        self.backend.set_timestamp_offset(*offset).map_err(dom_error)
    }

    fn AppendWindowStart(&self) -> Finite<f64> {
        Finite::wrap(self.backend.append_window_start())
    }

    fn SetAppendWindowStart(&self, start: Finite<f64>) -> ErrorResult {
        self.check_not_updating()?;
        if *start < 0.0 || *start >= self.backend.append_window_end() {
            return Err(Error::Type(script_bindings::cformat!("appendWindowStart out of range")));
        }
        self.backend.set_append_window_start(*start).map_err(dom_error)
    }

    fn AppendWindowEnd(&self) -> f64 {
        self.backend.append_window_end()
    }

    fn SetAppendWindowEnd(&self, end: f64) -> ErrorResult {
        self.check_not_updating()?;
        if end.is_nan() || end <= self.backend.append_window_start() {
            return Err(Error::Type(script_bindings::cformat!("appendWindowEnd out of range")));
        }
        self.backend.set_append_window_end(end).map_err(dom_error)
    }

    event_handler!(updatestart, GetOnupdatestart, SetOnupdatestart);
    event_handler!(update, GetOnupdate, SetOnupdate);
    event_handler!(updateend, GetOnupdateend, SetOnupdateend);
    event_handler!(error, GetOnerror, SetOnerror);
    event_handler!(abort, GetOnabort, SetOnabort);

    fn AppendBuffer(&self, _cx: &mut JSContext, data: ArrayBufferViewOrArrayBuffer) -> ErrorResult {
        self.check_not_updating()?;
        self.reopen_if_ended();
        let bytes = get_buffer_source_copy((&data).into());
        log::debug!("mse: appendBuffer {} bytes", bytes.len());
        let result = self.backend.append_buffer(bytes).map_err(dom_error);
        log::debug!("mse: appendBuffer -> {result:?}, updating {}", self.backend.updating());
        result
    }

    fn Abort(&self, _cx: &mut JSContext) -> ErrorResult {
        self.check_attached()?;
        self.backend.abort().map_err(dom_error)
    }

    fn ChangeType(&self, mime: DOMString) -> ErrorResult {
        if mime.is_empty() {
            return Err(Error::Type(script_bindings::cformat!("empty type")));
        }
        self.check_not_updating()?;
        if !servo_media::ServoMedia::get().is_media_source_type_supported(&mime.str()) {
            return Err(Error::NotSupported(None));
        }
        self.reopen_if_ended();
        self.backend.change_type(&mime.str()).map_err(dom_error)
    }

    fn Remove(&self, _cx: &mut JSContext, start: Finite<f64>, end: f64) -> ErrorResult {
        self.check_not_updating()?;
        if *start < 0.0 || end.is_nan() || end <= *start {
            return Err(Error::Type(script_bindings::cformat!("bad range")));
        }
        self.reopen_if_ended();
        log::debug!("mse: remove {} {end}", *start);
        self.backend.remove(*start, end).map_err(dom_error)
    }
}
