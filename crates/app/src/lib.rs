//! The part of Glass Tabs that belongs to the browser: the toolbar dropdown, and the background
//! that tells open bubbles about your tabs.

mod background;
mod dropdown;

use glass_tabs_web::chrome::Port;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub async fn start_dropdown() {
    dropdown::start().await;
}

// `background.js` hears the browser's events and calls these.

#[wasm_bindgen]
pub async fn installed() {
    background::add_to_menu();
    background::add_to_open_tabs().await;
}
/// The toolbar button, or Alt+Q.
#[wasm_bindgen]
pub async fn toggle(tab: JsValue) {
    background::toggle(&tab).await;
}
#[wasm_bindgen]
pub fn page_opened(line: Port, window: i32) {
    background::page_opened(line, window);
}
#[wasm_bindgen]
pub fn page_asks(message: &JsValue, window: i32) {
    background::page_asks(message, window);
}
#[wasm_bindgen]
pub fn page_closed(line: &Port) {
    background::page_closed(line);
}
#[wasm_bindgen]
pub fn tabs_changed() {
    background::tabs_changed();
}
#[wasm_bindgen]
pub fn tab_updated(id: i32, change: &JsValue) {
    background::tab_updated(id, change);
}
#[wasm_bindgen]
pub async fn menu_clicked(tab: JsValue) {
    background::hide_or_show_on_site(&tab).await;
}
/// The dropdown asks for a site or a web search.
#[wasm_bindgen]
pub async fn open_web(target: JsValue, window: i32) {
    background::open_web(&target, window).await;
}
