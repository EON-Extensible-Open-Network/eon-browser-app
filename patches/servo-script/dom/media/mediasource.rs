/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! EON patch: <https://w3c.github.io/media-source/#mediasource>
//!
//! A page builds the media itself (YouTube, Instagram, Twitch do) and hands it to a
//! `<video>` through `URL.createObjectURL(mediaSource)`. The back end (GStreamer's GstMse)
//! does the work; this object holds the spec's checks and events.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_media::ServoMedia;
use servo_media::player::mse::{
    EndOfStreamError, MediaSource as BackendMediaSource, MediaSourceEvent, ReadyState,
};
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::MediaSourceBinding::{
    MediaSourceEndOfStreamError, MediaSourceMethods, MediaSourceReadyState,
};
use crate::dom::bindings::error::{Error, ErrorResult, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::eventtarget::EventTarget;
use crate::dom::bindings::num::Finite;
use crate::dom::globalscope::GlobalScope;
use crate::dom::window::Window;
use crate::dom::media::sourcebuffer::{EventSlot, SourceBuffer, dom_error};
use crate::dom::media::sourcebufferlist::SourceBufferList;

thread_local! {
    /// `blob:` URLs made by `URL.createObjectURL(mediaSource)` on this script thread. A media
    /// source never leaves its thread, so the URL only has to resolve here.
    static OBJECT_URLS: RefCell<HashMap<String, Trusted<MediaSource>>> = RefCell::new(HashMap::new());
}

#[dom_struct]
pub(crate) struct MediaSource {
    eventtarget: EventTarget,
    #[ignore_malloc_size_of = "servo_media"]
    #[no_trace]
    backend: Arc<dyn BackendMediaSource>,
    source_buffers: Dom<SourceBufferList>,
    active_source_buffers: Dom<SourceBufferList>,
    #[ignore_malloc_size_of = "a reference to this object"]
    #[no_trace]
    slot: EventSlot<MediaSource>,
}

impl MediaSource {
    pub(crate) fn backend(&self) -> Arc<dyn BackendMediaSource> {
        self.backend.clone()
    }

    pub(crate) fn is_open_or_ended(&self) -> bool {
        self.backend.ready_state() != ReadyState::Closed
    }

    /// Changing a buffer of an `ended` source opens it again
    /// (<https://w3c.github.io/media-source/#dom-sourcebuffer-appendbuffer>, step 3).
    pub(crate) fn reopen_if_ended(&self) {
        // GstMse moves `ended` back to `open` itself when data arrives; nothing to add here
        // beyond what it signals.
    }

    /// Register the `blob:` URL that names this source.
    pub(crate) fn register_object_url(&self, url: String) {
        OBJECT_URLS.with(|urls| {
            urls.borrow_mut().insert(url, Trusted::new(self));
        });
    }

    /// The media source a `blob:` URL names, if it is one.
    pub(crate) fn from_object_url(url: &str) -> Option<DomRoot<MediaSource>> {
        OBJECT_URLS.with(|urls| urls.borrow().get(url).map(|t| t.root()))
    }

    /// `URL.revokeObjectURL()`.
    pub(crate) fn revoke_object_url(url: &str) -> bool {
        OBJECT_URLS.with(|urls| urls.borrow_mut().remove(url).is_some())
    }

    fn handle_event(&self, cx: &mut JSContext, event: MediaSourceEvent) {
        let name = match event {
            MediaSourceEvent::SourceOpen => "sourceopen",
            MediaSourceEvent::SourceEnded => "sourceended",
            MediaSourceEvent::SourceClose => {
                // Detached: its buffers go, and nothing holds this object alive any more.
                for buffer in self.source_buffers.all() {
                    buffer.detach();
                }
                self.slot.lock().unwrap().take();
                "sourceclose"
            },
        };
        log::debug!("mse: MediaSource event {name}");
        self.upcast::<EventTarget>().fire_event(cx, Atom::from(name));
    }
}

impl MediaSourceMethods<crate::DomTypeHolder> for MediaSource {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> Fallible<DomRoot<MediaSource>> {
        let global = window.upcast::<GlobalScope>();
        let slot: EventSlot<MediaSource> = Arc::new(Mutex::new(None));
        let task_source = Mutex::new(global.task_manager().media_element_task_source().to_sendable());
        let events_slot = slot.clone();
        let backend = ServoMedia::get()
            .create_media_source(Box::new(move |event| {
                let Some(this) = events_slot.lock().unwrap().clone() else {
                    return;
                };
                task_source.lock().unwrap().queue(task!(media_source_event: move |cx| {
                    this.root().handle_event(cx, event);
                }));
            }))
            .ok_or(Error::NotSupported(None))?;
        let source_buffers = SourceBufferList::new(cx, global);
        let active_source_buffers = SourceBufferList::new(cx, global);
        let this = reflect_dom_object_with_proto(
            cx,
            Box::new(MediaSource {
                eventtarget: EventTarget::new_inherited(),
                backend,
                source_buffers: Dom::from_ref(&*source_buffers),
                active_source_buffers: Dom::from_ref(&*active_source_buffers),
                slot: slot.clone(),
            }),
            global,
            proto,
        );
        *slot.lock().unwrap() = Some(Trusted::new(&*this));
        Ok(this)
    }

    fn SourceBuffers(&self) -> DomRoot<SourceBufferList> {
        self.source_buffers.as_rooted()
    }

    fn ActiveSourceBuffers(&self) -> DomRoot<SourceBufferList> {
        self.active_source_buffers.as_rooted()
    }

    fn ReadyState(&self) -> MediaSourceReadyState {
        match self.backend.ready_state() {
            ReadyState::Closed => MediaSourceReadyState::Closed,
            ReadyState::Open => MediaSourceReadyState::Open,
            ReadyState::Ended => MediaSourceReadyState::Ended,
        }
    }

    fn Duration(&self) -> f64 {
        if self.backend.ready_state() == ReadyState::Closed {
            return f64::NAN;
        }
        self.backend.duration()
    }

    fn SetDuration(&self, _cx: &mut JSContext, duration: f64) -> ErrorResult {
        if duration.is_nan() || duration < 0.0 {
            return Err(Error::Type(script_bindings::cformat!("bad duration")));
        }
        if self.backend.ready_state() != ReadyState::Open ||
            self.source_buffers.all().iter().any(|b| b.backend().updating())
        {
            return Err(Error::InvalidState(None));
        }
        self.backend.set_duration(duration).map_err(dom_error)
    }

    event_handler!(sourceopen, GetOnsourceopen, SetOnsourceopen);
    event_handler!(sourceended, GetOnsourceended, SetOnsourceended);
    event_handler!(sourceclose, GetOnsourceclose, SetOnsourceclose);

    fn CanConstructInDedicatedWorker(_window: &Window) -> bool {
        false
    }

    fn AddSourceBuffer(&self, cx: &mut JSContext, mime: DOMString) -> Fallible<DomRoot<SourceBuffer>> {
        let mime = mime.str().to_string();
        log::debug!("mse: addSourceBuffer {mime}");
        if mime.is_empty() {
            return Err(Error::Type(script_bindings::cformat!("empty type")));
        }
        if !ServoMedia::get().is_media_source_type_supported(&mime) {
            return Err(Error::NotSupported(None));
        }
        if self.backend.ready_state() != ReadyState::Open {
            return Err(Error::InvalidState(None));
        }
        let global = self.global();
        let slot: EventSlot<SourceBuffer> = Arc::new(Mutex::new(None));
        let backend = self
            .backend
            .add_source_buffer(&mime, SourceBuffer::event_sink(&global, slot.clone()))
            .map_err(dom_error)?;
        let buffer = SourceBuffer::new(cx, &global, self, backend, slot);
        self.source_buffers.push(&buffer);
        self.active_source_buffers.push(&buffer);
        Ok(buffer)
    }

    fn RemoveSourceBuffer(&self, _cx: &mut JSContext, buffer: &SourceBuffer) -> ErrorResult {
        if !self.source_buffers.contains(buffer) {
            return Err(Error::NotFound(None));
        }
        let backend = buffer.backend();
        if backend.updating() {
            let _ = backend.abort();
        }
        self.backend.remove_source_buffer(&backend).map_err(dom_error)?;
        self.active_source_buffers.remove(buffer);
        self.source_buffers.remove(buffer);
        buffer.detach();
        Ok(())
    }

    fn EndOfStream(
        &self,
        _cx: &mut JSContext,
        error: Option<MediaSourceEndOfStreamError>,
    ) -> ErrorResult {
        if self.backend.ready_state() != ReadyState::Open ||
            self.source_buffers.all().iter().any(|b| b.backend().updating())
        {
            return Err(Error::InvalidState(None));
        }
        log::debug!("mse: endOfStream (error given: {})", error.is_some());
        let error = match error {
            None => EndOfStreamError::None,
            Some(MediaSourceEndOfStreamError::Network) => EndOfStreamError::Network,
            Some(MediaSourceEndOfStreamError::Decode) => EndOfStreamError::Decode,
        };
        self.backend.end_of_stream(error).map_err(dom_error)
    }

    fn SetLiveSeekableRange(&self, start: Finite<f64>, end: Finite<f64>) -> ErrorResult {
        let (start, end) = (*start, *end);
        if self.backend.ready_state() != ReadyState::Open {
            return Err(Error::InvalidState(None));
        }
        if start < 0.0 || start > end {
            return Err(Error::Type(script_bindings::cformat!("bad range")));
        }
        self.backend.set_live_seekable_range(start, end).map_err(dom_error)
    }

    fn ClearLiveSeekableRange(&self) -> ErrorResult {
        if self.backend.ready_state() != ReadyState::Open {
            return Err(Error::InvalidState(None));
        }
        self.backend.clear_live_seekable_range().map_err(dom_error)
    }

    fn IsTypeSupported(_window: &Window, mime: DOMString) -> bool {
        let mime = mime.str().to_string();
        let supported = !mime.is_empty() && ServoMedia::get().is_media_source_type_supported(&mime);
        log::debug!("mse: isTypeSupported {mime} -> {supported}");
        supported
    }
}
