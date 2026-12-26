//! Events and timers that clean up after themselves.

use crate::object::{flag, text};
use glass_tabs_core::keys::Key;
use std::cell::Cell;
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use web_sys::{AddEventListenerOptions, Event, EventTarget};

/// Listens until it is dropped.
pub struct Listener {
    target: EventTarget,
    name: &'static str,
    capture: bool,
    call: Closure<dyn FnMut(Event)>,
}

impl Listener {
    pub fn new(target: &EventTarget, name: &'static str, f: impl FnMut(Event) + 'static) -> Listener {
        Self::with(target, name, false, f)
    }
    /// Hears the event before anything on the page does.
    pub fn first(target: &EventTarget, name: &'static str, f: impl FnMut(Event) + 'static) -> Listener {
        Self::with(target, name, true, f)
    }
    fn with(target: &EventTarget, name: &'static str, capture: bool, f: impl FnMut(Event) + 'static) -> Listener {
        let call = Closure::<dyn FnMut(Event)>::new(f);
        let options = AddEventListenerOptions::new();
        options.set_capture(capture);
        let _ = target.add_event_listener_with_callback_and_add_event_listener_options(name, call.as_ref().unchecked_ref(), &options);
        Listener { target: target.clone(), name, capture, call }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback_and_bool(self.name, self.call.as_ref().unchecked_ref(), self.capture);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Timeout,
    Frame,
}

/// Calls the same thing later, whenever it is set. Setting it while it waits changes nothing.
pub struct Alarm {
    kind: Kind,
    waiting: Rc<Cell<Option<i32>>>,
    call: Closure<dyn FnMut(f64)>,
}

impl Alarm {
    /// After some milliseconds: use [`Alarm::set`].
    pub fn new(mut f: impl FnMut() + 'static) -> Alarm {
        Self::with(Kind::Timeout, move |_| f())
    }
    /// Just before the next picture is drawn: use [`Alarm::next_frame`]. `f` gets the time.
    pub fn on_frame(f: impl FnMut(f64) + 'static) -> Alarm {
        Self::with(Kind::Frame, f)
    }
    fn with(kind: Kind, mut f: impl FnMut(f64) + 'static) -> Alarm {
        let waiting = Rc::new(Cell::new(None));
        let done = waiting.clone();
        let call = Closure::new(move |t| {
            done.set(None);
            f(t);
        });
        Alarm { kind, waiting, call }
    }

    pub fn set(&self, ms: i32) {
        if self.waiting.get().is_none() {
            let id = crate::window().set_timeout_with_callback_and_timeout_and_arguments_0(self.call.as_ref().unchecked_ref(), ms);
            self.waiting.set(id.ok());
        }
    }
    pub fn next_frame(&self) {
        if self.waiting.get().is_none() {
            self.waiting.set(crate::window().request_animation_frame(self.call.as_ref().unchecked_ref()).ok());
        }
    }
    pub fn clear(&self) {
        if let Some(id) = self.waiting.take() {
            match self.kind {
                Kind::Timeout => crate::window().clear_timeout_with_handle(id),
                Kind::Frame => drop(crate::window().cancel_animation_frame(id)),
            }
        }
    }
}

impl Drop for Alarm {
    fn drop(&mut self) {
        self.clear();
    }
}

/// For listeners inside a thing that listens: calls `f` with it, as long as it is still there.
pub fn hear<T: 'static>(me: &Weak<T>, f: impl Fn(&T, Event) + 'static) -> impl FnMut(Event) + 'static {
    let me = me.clone();
    move |e| {
        if let Some(me) = me.upgrade() {
            f(&me, e);
        }
    }
}
/// The same for alarms.
pub fn later<T: 'static>(me: &Weak<T>, f: impl Fn(&T) + 'static) -> impl FnMut() + 'static {
    let me = me.clone();
    move || {
        if let Some(me) = me.upgrade() {
            f(&me);
        }
    }
}

/// Which key an event is about. Pages and password fillers also send events without any key.
pub fn key(e: &Event) -> Key {
    Key {
        key: text(e, "key"),
        code: text(e, "code"),
        alt: flag(e, "altKey"),
        ctrl: flag(e, "ctrlKey"),
        meta: flag(e, "metaKey"),
        shift: flag(e, "shiftKey"),
        composing: flag(e, "isComposing"),
    }
}
