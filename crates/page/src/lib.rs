//! The part of Glass Tabs that runs inside web pages. `content.js` loads it, and passes the
//! browser's messages and every key press on.

mod dock;

use wasm_bindgen::prelude::*;
use web_sys::Event;

/// Shows the ••• button.
#[wasm_bindgen]
pub async fn start() {
    dock::start().await;
}
/// Alt+Q or the toolbar button. The tabs ride along, so the bubbles appear at once.
#[wasm_bindgen]
pub fn toggle(tabs: &JsValue) {
    dock::with(|d| d.toggle(tabs.is_object().then(|| glass_tabs_web::chrome::read_tabs(tabs))));
}
/// Alt+S: opens with the cursor in the search. While it is there already: closes.
#[wasm_bindgen]
pub fn open_search() {
    dock::with(dock::Dock::open_search);
}
/// A key, before the website hears it. True: it is for Glass Tabs, and the website must not.
#[wasm_bindgen]
pub fn take_key(e: &Event) -> bool {
    dock::with(|d| d.take_key(e)).unwrap_or(false)
}
/// Takes everything away again: a newer copy of the extension is taking over.
#[wasm_bindgen]
pub fn stop() {
    dock::stop();
}
