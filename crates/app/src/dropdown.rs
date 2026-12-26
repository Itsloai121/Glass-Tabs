//! The same bubbles under the toolbar button, for pages where the ••• button can't appear.

use glass_tabs_core::Tab;
use glass_tabs_ui::bubbles::{Action, Bubbles, Owner};
use glass_tabs_ui::SEARCH_CSS;
use glass_tabs_web::chrome;
use glass_tabs_web::events::{key, Alarm, Listener};
use glass_tabs_web::object::{id, make, text};
use glass_tabs_web::parts::{class, element, part, style};
use glass_tabs_web::{document, wait, window};
use js_sys::Function;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlElement, ScrollIntoViewOptions, ScrollLogicalPosition, UrlSearchParams};

struct Dropdown {
    body: HtmlElement,
    header: HtmlElement,
    count: HtmlElement,
    bubbles: Rc<Bubbles>,
    /// The browser window it is for.
    window: i32,
    /// Opened as a small window of its own, in older browsers.
    separate: bool,
    first: Cell<bool>,
    refresh: Alarm,
    pop_in: Alarm,
}

thread_local! {
    static DROPDOWN: RefCell<Option<Rc<Dropdown>>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&Dropdown)) {
    if let Some(d) = DROPDOWN.with_borrow(Clone::clone) {
        f(&d);
    }
}
fn close() {
    let _ = window().close();
}

pub async fn start() {
    let asked = window().location().search().ok().and_then(|s| UrlSearchParams::new_with_str(&s).ok()?.get("win")?.parse().ok());
    let here = match asked {
        Some(window) => Some(window),
        None => wait(chrome::this_window()).await.ok().and_then(|w| id(&w, "id")),
    };
    let Ok(dropdown) = build(here.unwrap_or(-2), asked.is_some()) else { return };
    DROPDOWN.set(Some(Rc::new(dropdown)));

    chrome::event("runtime.onMessage").listen(Closure::<dyn FnMut(JsValue, JsValue, Function)>::new(|m: JsValue, _, answer: Function| {
        with(|d| {
            if text(&m, "type") == "gt-popup" && id(&m, "windowId") == Some(d.window) {
                let _ = answer.call1(&JsValue::NULL, &make(&[("ok", true.into())])); // Alt+Q again
                close();
            }
        });
    }));
    for name in ["Created", "Removed", "Activated", "Moved", "Attached", "Detached", "Updated"] {
        chrome::event(&format!("tabs.on{name}")).listen(Closure::<dyn FnMut()>::new(|| with(|d| d.refresh.set(60))));
    }
    std::mem::forget(Listener::new(&document(), "keydown", |e| {
        let key = key(&e);
        with(|d| {
            let bar = &d.bubbles.bar;
            if key.opens_search() {
                e.prevent_default();
                if bar.is_open() && bar.has_focus() { bar.close() } else { bar.open(true, true) }
            } else if e.target().is_some_and(|t| t == *AsRef::<web_sys::EventTarget>::as_ref(&bar.input)) {
                // the bar handles its own keys
            } else if key.key == "Escape" {
                close();
            } else if key.types() {
                bar.open(true, false); // just start typing to search
            }
        });
    }));
    load().await;
}

fn build(window: i32, separate: bool) -> Result<Dropdown, JsValue> {
    let body = document().body().ok_or("no page")?;
    class(&body, "window", separate);
    let looks = element("style", "", "")?;
    looks.set_text_content(Some(SEARCH_CSS));
    body.append_child(&looks)?;
    let bubbles = Bubbles::new(part(&body, "#list")?, ForDropdown)?;
    bubbles.bar.set_width("calc(100% - 50px)");
    let header: HtmlElement = part(&body, "header")?;
    header.append_child(&bubbles.bar.el)?;
    Ok(Dropdown {
        count: part(&body, "#count")?,
        header,
        body,
        bubbles,
        window,
        separate,
        first: Cell::new(true),
        refresh: Alarm::new(|| spawn_local(load())),
        pop_in: Alarm::on_frame(|_| with(|d| class(&d.body, "ready", true))),
    })
}

async fn load() {
    let Some(d) = DROPDOWN.with_borrow(Clone::clone) else { return };
    d.show(chrome::tabs_in(d.window).await.unwrap_or_default());
}

impl Dropdown {
    fn show(&self, tabs: Vec<Tab>) {
        self.count.set_text_content(Some(&format!("{} {}", tabs.len(), if tabs.len() == 1 { "tab" } else { "tabs" })));
        self.bubbles.show(tabs);
        if self.first.replace(false) {
            // popup.js opens the next one at this size, so it doesn't jump while the tabs load
            style(&self.body, "min-height", "");
            if let Ok(Some(memory)) = window().local_storage() {
                let _ = memory.set_item("gt-h", &self.body.offset_height().to_string());
            }
            if self.bubbles.bar.is_open() {
                self.hold_size();
            }
            self.pop_in.next_frame(); // now that it has its final size
        }
    }
    fn hold_size(&self) {
        style(&self.body, "min-height", &format!("{}px", self.body.offset_height()));
    }
}

/// Back to the browser.
async fn done() {
    let small_window = DROPDOWN.with_borrow(|d| d.as_ref().filter(|d| d.separate).map(|d| d.window));
    if let Some(window) = small_window {
        let _ = wait(chrome::update_window(window, &make(&[("focused", true.into())]))).await;
    }
    close();
}

/// What the bubbles ask of the dropdown.
struct ForDropdown;

impl Owner for ForDropdown {
    fn act(&self, action: Action) {
        with(|d| {
            let window = d.window;
            spawn_local(async move {
                match action {
                    Action::Close(tab) => {
                        if wait(chrome::close_tab(tab)).await.is_err() {
                            with(|d| d.bubbles.keep(tab));
                        }
                        return;
                    }
                    Action::Activate(tab) => drop(wait(chrome::update_tab(tab, &make(&[("active", true.into())]))).await),
                    Action::NewTab => drop(wait(chrome::open_tab(&make(&[("windowId", window.into())]))).await),
                    Action::Web(target) => {
                        let message = make(&[("type", "gt-web".into()), ("target", chrome::write_target(&target)), ("windowId", window.into())]);
                        let _ = wait(chrome::send(&message)).await;
                    }
                }
                done().await;
            });
        });
    }
    /// Keeps its size while you search, so it doesn't jump as results change.
    fn search_opened(&self, _: bool) {
        with(|d| {
            d.hold_size();
            class(&d.header, "searching", true);
        });
    }
    fn search_closed(&self) {
        with(|d| {
            style(&d.body, "min-height", "");
            class(&d.header, "searching", false);
        });
    }
    fn to_top(&self) {
        with(|d| {
            d.body.set_scroll_top(0);
            if let Some(page) = document().document_element() {
                page.set_scroll_top(0);
            }
        });
    }
    fn reveal(&self, bubble: &HtmlElement) {
        let nearest = ScrollIntoViewOptions::new();
        nearest.set_block(ScrollLogicalPosition::Nearest);
        bubble.scroll_into_view_with_scroll_into_view_options(&nearest);
    }
}
