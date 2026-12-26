//! The background: gives every page with open bubbles a live list of the tabs in its window, and
//! switches, closes and opens tabs for it.

use glass_tabs_core::go::{self, Target};
use glass_tabs_web::chrome::{self, Port};
use glass_tabs_web::object::{get, id, list, make, set, text};
use glass_tabs_web::{ignore, sleep, wait};
use js_sys::Array;
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::Url;

const PAGE_SCRIPT: &str = "content.js";
const DROPDOWN: &str = "popup.html";

thread_local! {
    /// The pages with open bubbles, and the window each is in.
    static OPEN: RefCell<Vec<(Port, i32)>> = const { RefCell::new(Vec::new()) };
    static CHANGES: Cell<u32> = const { Cell::new(0) };
}

// ---------- pages with open bubbles ----------
pub fn page_opened(line: Port, window: i32) {
    OPEN.with_borrow_mut(|open| open.push((line.clone(), window)));
    spawn_local(send_tabs(line, window));
}
pub fn page_closed(line: &Port) {
    OPEN.with_borrow_mut(|open| open.retain(|(l, _)| l != line));
}
pub fn page_asks(message: &JsValue, window: i32) {
    match (text(message, "type").as_str(), id(message, "id")) {
        ("activate", Some(tab)) => ignore(chrome::update_tab(tab, &make(&[("active", true.into())]))),
        ("close", Some(tab)) => ignore(chrome::close_tab(tab)),
        ("new", _) => ignore(chrome::open_tab(&make(&[("windowId", window.into())]))),
        ("web", _) => {
            let target = get(message, "target");
            spawn_local(async move { open_web(&target, window).await });
        }
        _ => {}
    }
}
async fn send_tabs(line: Port, window: i32) {
    if let Ok(tabs) = chrome::tabs_in(window).await {
        let tabs: Array = tabs.iter().map(chrome::write_tab).collect();
        let _ = line.post(&make(&[("type", "gt-tabs".into()), ("tabs", tabs.into())]));
    }
}

/// Tells the open bubbles, once things have been quiet for a moment.
pub fn tabs_changed() {
    if OPEN.with_borrow(Vec::is_empty) {
        return;
    }
    let mine = CHANGES.get().wrapping_add(1);
    CHANGES.set(mine);
    spawn_local(async move {
        sleep(80).await;
        if CHANGES.get() == mine {
            let open = OPEN.with_borrow(Clone::clone);
            open.into_iter().for_each(|(line, window)| spawn_local(send_tabs(line, window)));
        }
    });
}
pub fn tab_updated(tab: i32, change: &JsValue) {
    let seen = ["title", "favIconUrl", "audible", "mutedInfo", "status", "pinned", "url"];
    if seen.iter().any(|k| !get(change, k).is_undefined()) {
        tabs_changed();
    }
    // back on a normal site: the toolbar button opens the bubbles on the page again
    if go::may_show_on(&text(change, "url")) {
        ignore(chrome::set_popup(&make(&[("tabId", tab.into()), ("popup", "".into())])));
    }
}

// ---------- the web ----------
/// Opens a site, or searches the web, in a new tab right next to the current one.
pub async fn open_web(target: &JsValue, window: i32) {
    let Some(target) = chrome::read_target(target) else { return };
    let place = make(&[("windowId", window.into())]);
    let current = wait(chrome::query_tabs(&make(&[("active", true.into()), ("windowId", window.into())]))).await;
    if let Some(index) = current.ok().and_then(|t| id(list(&t).first()?, "index")) {
        set(&place, "index", index + 1);
    }
    match target {
        Target::Site { url, .. } => {
            set(&place, "url", url);
            ignore(chrome::open_tab(&place));
        }
        Target::Words(words) => {
            set(&place, "active", false);
            let tab = wait(chrome::open_tab(&place)).await.ok().and_then(|t| id(&t, "id"));
            if let Some(tab) = tab {
                let search = make(&[("text", words.as_str().into()), ("tabId", tab.into())]);
                let front = make(&[("active", true.into())]);
                if wait(chrome::search_web(&search)).await.is_ok() && wait(chrome::update_tab(tab, &front)).await.is_ok() {
                    return;
                }
            }
            // your search engine can't be reached this way: Brave Search instead
            set(&place, "active", true);
            set(&place, "url", format!("https://search.brave.com/search?q={}", String::from(js_sys::encode_uri_component(&words))));
            ignore(match tab {
                Some(tab) => chrome::update_tab(tab, &make(&[("active", true.into()), ("url", get(&place, "url"))])),
                None => chrome::open_tab(&place),
            });
        }
    }
}

// ---------- open and close the bubbles ----------
pub async fn toggle(tab: &JsValue) {
    let (Some(id), Some(window)) = (id(tab, "id"), id(tab, "windowId")) else { return };
    if go::may_show_on(&text(tab, "url")) {
        // the tab list rides along, so the bubbles appear at once
        let tabs: Array = chrome::tabs_in(window).await.unwrap_or_default().iter().map(chrome::write_tab).collect();
        let message = make(&[("type", "gt-dock-toggle".into()), ("tabs", tabs.into())]);
        let toggle = || async {
            let answer = wait(chrome::send_to_tab(id, &message, &make(&[("frameId", 0.into())]))).await;
            answer.is_ok_and(|a| a.is_truthy())
        };
        // a tab from before Glass Tabs was installed gets the button now
        if toggle().await || (wait(chrome::run_file(id, PAGE_SCRIPT)).await.is_ok() && toggle().await) {
            return;
        }
    }
    // the browser's own pages and the web store show the bubbles under the toolbar button instead
    if !close_dropdown(window).await {
        open_dropdown(id, window).await;
    }
}
/// An open dropdown answers, and closes.
async fn close_dropdown(window: i32) -> bool {
    let answer = wait(chrome::send(&make(&[("type", "gt-popup".into()), ("windowId", window.into())]))).await;
    answer.is_ok_and(|a| get(&a, "ok").is_truthy())
}
async fn open_dropdown(tab: i32, window: i32) {
    let popup = make(&[("tabId", tab.into()), ("popup", DROPDOWN.into())]);
    let here = make(&[("windowId", window.into())]);
    if wait(chrome::set_popup(&popup)).await.is_ok() && wait(chrome::open_popup(&here)).await.is_ok() {
        return;
    }
    // older Brave versions can't open the dropdown by themselves: a small window instead
    ignore(chrome::open_window(&make(&[
        ("url", format!("{}?win={window}", chrome::url(DROPDOWN)).into()),
        ("type", "popup".into()),
        ("width", 470.into()),
        ("height", 560.into()),
    ])));
}

// ---------- hide the button on a site ----------
pub fn add_to_menu() {
    let add = Closure::once_into_js(|| {
        let _ = chrome::add_to_menu(&make(&[
            ("id", "gt-hide-site".into()),
            ("title", "Hide / show the ••• button on this site".into()),
            ("contexts", Array::of1(&"action".into()).into()),
        ]));
    });
    let _ = chrome::clear_menu(&add);
}
pub async fn hide_or_show_on_site(tab: &JsValue) {
    let Some(site) = Url::new(&text(tab, "url")).ok().map(|u| u.hostname()).filter(|s| !s.is_empty()) else { return };
    let Ok(saved) = wait(chrome::stored(&Array::of1(&"gtHidden".into()))).await else { return };
    let mut sites: Vec<String> = list(&get(&saved, "gtHidden")).iter().filter_map(|s| s.as_string()).collect();
    match sites.iter().position(|s| *s == site) {
        Some(at) => drop(sites.remove(at)),
        None => sites.push(site),
    }
    let sites: Array = sites.into_iter().map(JsValue::from).collect();
    ignore(chrome::store(&make(&[("gtHidden", sites.into())])));
}

/// Right after installing, the tabs that were open already get the button too.
pub async fn add_to_open_tabs() {
    let Ok(tabs) = wait(chrome::query_tabs(&make(&[]))).await else { return };
    for tab in list(&tabs) {
        if let Some(id) = id(&tab, "id").filter(|_| go::may_show_on(&text(&tab, "url")) && !get(&tab, "discarded").is_truthy()) {
            ignore(chrome::run_file(id, PAGE_SCRIPT));
        }
    }
}
