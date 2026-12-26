//! The browser's extension functions, and small helpers for JavaScript objects, page elements,
//! events and timers.

pub mod chrome;
pub mod events;
pub mod object;
pub mod parts;

use js_sys::{Function, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};

pub fn window() -> web_sys::Window {
    web_sys::window().expect("runs in a page")
}
pub fn document() -> web_sys::Document {
    window().document().expect("a page has a document")
}

/// Lets something run that may fail without harm (the tab was closed, the page went away).
pub fn ignore(promise: Result<Promise, JsValue>) {
    if let Ok(p) = promise {
        spawn_local(async move {
            let _ = JsFuture::from(p).await;
        });
    }
}
/// Waits for a promise that may not even start.
pub async fn wait(promise: Result<Promise, JsValue>) -> Result<JsValue, JsValue> {
    JsFuture::from(promise?).await
}
/// Waits some milliseconds, also in the background, where there is no window.
pub async fn sleep(ms: i32) {
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = setTimeout)]
        fn set_timeout(f: &Function, ms: i32);
    }
    let _ = JsFuture::from(Promise::new(&mut |done, _| set_timeout(&done, ms))).await;
}
