//! The browser's extension functions (`chrome.*`).

use crate::object::{self, dig, flag, get, id, make, text};
use glass_tabs_core::go::{self, Target};
use glass_tabs_core::Tab;
use js_sys::{Array, Function, Promise};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = getURL)]
    pub fn url(path: &str) -> String;
    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = sendMessage, catch)]
    pub fn send(message: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = connect, catch)]
    pub fn connect(info: &JsValue) -> Result<Port, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = query, catch)]
    pub fn query_tabs(filter: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = create, catch)]
    pub fn open_tab(options: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = remove, catch)]
    pub fn close_tab(id: i32) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = update, catch)]
    pub fn update_tab(id: i32, change: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = sendMessage, catch)]
    pub fn send_to_tab(id: i32, message: &JsValue, options: &JsValue) -> Result<Promise, JsValue>;

    /// Searches with the search engine chosen in the browser's settings.
    #[wasm_bindgen(js_namespace = ["chrome", "search"], js_name = query, catch)]
    pub fn search_web(what: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "windows"], js_name = getCurrent, catch)]
    pub fn this_window() -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "windows"], js_name = update, catch)]
    pub fn update_window(id: i32, change: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "windows"], js_name = create, catch)]
    pub fn open_window(options: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "scripting"], js_name = executeScript, catch)]
    fn execute_script(what: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "local"], js_name = get, catch)]
    pub fn stored(keys: &Array) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "storage", "local"], js_name = set, catch)]
    pub fn store(values: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "action"], js_name = setPopup, catch)]
    pub fn set_popup(details: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "action"], js_name = openPopup, catch)]
    pub fn open_popup(options: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["chrome", "contextMenus"], js_name = removeAll, catch)]
    pub fn clear_menu(done: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ["chrome", "contextMenus"], js_name = create, catch)]
    pub fn add_to_menu(item: &JsValue) -> Result<JsValue, JsValue>;

    /// The line between a page with open bubbles and the background.
    #[derive(Clone, PartialEq)]
    pub type Port;
    #[wasm_bindgen(method, js_name = postMessage, catch)]
    pub fn post(this: &Port, message: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn disconnect(this: &Port) -> Result<(), JsValue>;
    #[wasm_bindgen(method, getter, js_name = onMessage)]
    pub fn on_message(this: &Port) -> ChromeEvent;
    #[wasm_bindgen(method, getter, js_name = onDisconnect)]
    pub fn on_disconnect(this: &Port) -> ChromeEvent;

    /// Something the browser tells about, like `chrome.tabs.onRemoved`.
    pub type ChromeEvent;
    #[wasm_bindgen(method, js_name = addListener)]
    fn add_listener(this: &ChromeEvent, f: &Function);
}

impl ChromeEvent {
    /// Calls `f` every time, for as long as this page lives.
    pub fn listen<T: ?Sized + wasm_bindgen::closure::WasmClosure>(&self, f: Closure<T>) {
        self.add_listener(f.as_ref().unchecked_ref());
        f.forget();
    }
}

/// `chrome.<path>`, like `event("tabs.onRemoved")`.
pub fn event(path: &str) -> ChromeEvent {
    dig(&get(&js_sys::global(), "chrome"), path).unchecked_into()
}

/// False once the extension was reloaded or removed: this copy can't reach it any more.
pub fn connected() -> bool {
    dig(&js_sys::global(), "chrome.runtime.id").is_truthy()
}

/// Runs one of the extension's own script files in a tab, in every frame of it.
pub fn run_file(tab: i32, file: &str) -> Result<Promise, JsValue> {
    let target = make(&[("tabId", tab.into()), ("allFrames", true.into())]);
    execute_script(&make(&[("target", target), ("files", Array::of1(&file.into()).into())]))
}

/// The browser's own picture for a site.
pub fn favicon(site: &str) -> String {
    let site = if site.is_empty() { "about:blank" } else { site };
    format!("{}?pageUrl={}&size=32", url("/_favicon/"), String::from(js_sys::encode_uri_component(site)))
}

/// Reads a tab, as the browser or [`write_tab`] describes it.
pub fn read_tab(tab: &JsValue) -> Option<Tab> {
    let first = |keys: &[&str]| keys.iter().map(|k| text(tab, k)).find(|t| !t.is_empty());
    Some(Tab {
        id: id(tab, "id")?,
        title: first(&["title", "url"]).unwrap_or_else(|| "New tab".into()),
        url: first(&["url", "pendingUrl"]).unwrap_or_default(),
        icon: text(tab, "favIconUrl"),
        active: flag(tab, "active"),
        pinned: flag(tab, "pinned"),
        audible: flag(tab, "audible"),
        muted: dig(tab, "mutedInfo.muted").is_truthy(),
        loading: text(tab, "status") == "loading",
    })
}
/// Only what a bubble shows. Pages get nothing else about your tabs.
pub fn write_tab(tab: &Tab) -> JsValue {
    make(&[
        ("id", tab.id.into()),
        ("title", tab.title.as_str().into()),
        ("url", tab.url.as_str().into()),
        ("favIconUrl", tab.icon.as_str().into()),
        ("active", tab.active.into()),
        ("pinned", tab.pinned.into()),
        ("audible", tab.audible.into()),
        ("mutedInfo", make(&[("muted", tab.muted.into())])),
        ("status", if tab.loading { "loading" } else { "complete" }.into()),
    ])
}
pub fn read_tabs(list: &JsValue) -> Vec<Tab> {
    object::list(list).iter().filter_map(read_tab).collect()
}
/// The tabs of a window, in their order.
pub async fn tabs_in(window: i32) -> Result<Vec<Tab>, JsValue> {
    Ok(read_tabs(&crate::wait(query_tabs(&make(&[("windowId", window.into())]))).await?))
}

/// What to open travels to the background as `{url, label}` or `{text}`.
pub fn write_target(target: &Target) -> JsValue {
    match target {
        Target::Site { url, label } => make(&[("url", url.as_str().into()), ("label", label.as_str().into())]),
        Target::Words(text) => make(&[("text", text.as_str().into())]),
    }
}
pub fn read_target(target: &JsValue) -> Option<Target> {
    if let Some(url) = get(target, "url").as_string() {
        return go::may_open(&url).then(|| Target::Site { url, label: String::new() });
    }
    let words: String = text(target, "text").trim().chars().take(2000).collect();
    (!words.is_empty()).then_some(Target::Words(words))
}
