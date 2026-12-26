//! The ••• button on every page. Press it, and the dots turn into an × while your tabs grow out
//! of it as glassy bubbles. Drag it to put it anywhere.

use glass_tabs_core::place::{self, Spot, View};
use glass_tabs_core::Tab;
use glass_tabs_ui::bubbles::{Action, Bubbles, Owner};
use glass_tabs_ui::SEARCH_CSS;
use glass_tabs_web::chrome::{self, Port};
use glass_tabs_web::events::{key, Alarm, Listener};
use glass_tabs_web::object::{flag, get, list, make, number, text};
use glass_tabs_web::parts::{class, element, part, settle, style};
use glass_tabs_web::{document, ignore, wait, window};
use js_sys::Array;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, Event, FocusOptions, HtmlElement, MessageEvent, Node, PointerEvent, ShadowRoot, ShadowRootInit, ShadowRootMode,
    Window,
};

const ROOT: &str = "glass-tabs-root";
/// How wide the open search bar is.
const SEARCH_WIDTH: f64 = 300.0;
/// How often a website may pull the cursor out of the search before it gets to keep it.
const MOST_STEALS: u32 = 5;
/// The bubbles pop in with the search already at its full size: nothing widens.
const QUICK: &str = "opacity .1s ease, transform .32s cubic-bezier(.34, 1.3, .64, 1), visibility 0s";

#[derive(Clone, Copy)]
struct Drag {
    pointer: i32,
    /// Where the pointer went down, and where the button was.
    from: (f64, f64),
    button: (f64, f64),
    moved: bool,
}

pub struct Dock {
    host: HtmlElement,
    root: ShadowRoot,
    wrap: HtmlElement,
    tray: HtmlElement,
    dots: HtmlElement,
    bubbles: Rc<Bubbles>,
    site: String,
    spot: Cell<Spot>,
    at: Cell<(f64, f64)>,
    drag: Cell<Option<Drag>>,
    open: Cell<bool>,
    /// Open, but the tab list is still on its way.
    waiting: Cell<bool>,
    /// The search opened before the tab list was there: the tray gets its size later.
    size_later: Cell<bool>,
    /// The tray's width while searching, so it doesn't jump around as results change.
    held_width: Cell<Option<f64>>,
    /// Live news about the tabs, only while open.
    line: RefCell<Option<Port>>,
    /// The website's own text box that had the cursor. It gets it back on closing.
    page_box: RefCell<Option<HtmlElement>>,
    last_press: Cell<f64>,
    steals: Cell<u32>,
    drop_line: Alarm,
    call_again: Alarm,
    stop_waiting: Alarm,
    reset_search: Alarm,
    let_go: Alarm,
    take_back: Alarm,
    outside: RefCell<Option<Listener>>,
    _listeners: Vec<Listener>,
}

thread_local! {
    static DOCK: RefCell<Option<Rc<Dock>>> = const { RefCell::new(None) };
}

pub fn with<T>(f: impl FnOnce(&Dock) -> T) -> Option<T> {
    let dock = DOCK.with_borrow(Clone::clone)?;
    Some(f(&dock))
}
fn alarm(f: fn(&Dock)) -> Alarm {
    Alarm::new(move || {
        with(f);
    })
}
fn on(target: &web_sys::EventTarget, name: &'static str, f: impl Fn(&Dock, Event) + 'static) -> Listener {
    Listener::new(target, name, move |e| {
        with(|d| f(d, e));
    })
}

pub fn stop() {
    if let Some(d) = DOCK.take() {
        d.hang_up();
        d.host.remove();
    }
}

pub async fn start() {
    let Ok(saved) = wait(chrome::stored(&Array::of2(&"gtPos".into(), &"gtHidden".into()))).await else { return };
    if DOCK.with_borrow(Option::is_some) {
        return;
    }
    let Ok(dock) = build() else { return };
    dock.spot.set(read_spot(&get(&saved, "gtPos")).unwrap_or_default());
    dock.hide_on(&get(&saved, "gtHidden"));
    // it stands at its spot right away, without flying in from the corner
    class(&dock.dots, "instant", true);
    dock.layout();
    settle(&dock.dots);
    class(&dock.dots, "instant", false);
    DOCK.set(Some(Rc::new(dock)));

    chrome::event("storage.onChanged").listen(Closure::<dyn FnMut(JsValue, JsValue)>::new(|changes, area: JsValue| {
        if area == "local" {
            with(|d| d.settings_changed(&changes));
        }
    }));
}

fn build() -> Result<Dock, JsValue> {
    let doc = document();
    let leftovers = doc.query_selector_all(ROOT)?; // from before the extension was reloaded
    for old in (0..leftovers.length()).filter_map(|i| leftovers.get(i)) {
        old.unchecked_into::<Element>().remove();
    }
    let host = element(ROOT, "", "")?;
    host.style().set_css_text("all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647;");
    let root = host.attach_shadow(&ShadowRootInit::new(ShadowRootMode::Closed))?;
    root.set_inner_html(&[concat!("<style>", include_str!("dock.css")), SEARCH_CSS, concat!("</style>", include_str!("dock.html"))].concat());
    doc.document_element().ok_or("no page")?.append_child(&host)?;
    let wrap: HtmlElement = root.query_selector(".wrap")?.ok_or("part missing")?.unchecked_into();
    let (tray, dots): (HtmlElement, HtmlElement) = (part(&wrap, ".tray")?, part(&wrap, ".dots")?);

    let bubbles = Bubbles::new(tray.clone(), ForDock)?;
    bubbles.bar.set_width(&format!("{SEARCH_WIDTH}px"));
    let top = element("div", "top", "")?;
    top.append_child(&bubbles.bar.el)?;
    bubbles.add.after_with_node_1(&top)?;

    Ok(Dock {
        _listeners: listen(&root, &dots, &bubbles.bar.input),
        host,
        root,
        wrap,
        tray,
        dots,
        bubbles,
        site: window().location().hostname().unwrap_or_default(),
        spot: Cell::default(),
        at: Cell::default(),
        drag: Cell::new(None),
        open: Cell::new(false),
        waiting: Cell::new(false),
        size_later: Cell::new(false),
        held_width: Cell::new(None),
        line: RefCell::new(None),
        page_box: RefCell::new(None),
        last_press: Cell::new(0.0),
        steals: Cell::new(0),
        drop_line: alarm(|d| {
            if !d.open.get() {
                d.hang_up();
            }
        }),
        call_again: alarm(|d| {
            if d.open.get() {
                d.call();
            }
        }),
        stop_waiting: alarm(|d| {
            if d.open.get() {
                d.tabs_are_here();
            }
        }),
        reset_search: alarm(|d| {
            if !d.open.get() {
                d.bubbles.bar.close();
            }
        }),
        let_go: alarm(|d| {
            if !d.bubbles.bar.is_open() {
                d.hold_width(None);
                d.place_tray();
            }
        }),
        take_back: alarm(Dock::take_cursor_back),
        outside: RefCell::new(None),
    })
}

fn listen(root: &ShadowRoot, dots: &HtmlElement, input: &HtmlElement) -> Vec<Listener> {
    let (window, document) = (window(), document());
    // keys typed in here never reach the website, so its shortcuts don't fire while you search
    let mut all: Vec<Listener> = ["keydown", "keyup", "keypress"].map(|name| Listener::new(root, name, |e| e.stop_propagation())).into();
    all.extend([
        Listener::first(root, "pointerdown", |_| {
            with(|d| d.last_press.set(js_sys::Date::now()));
        }),
        on(input, "blur", |d, _| d.take_back.set(0)),
        on(dots, "pointerdown", |d, e| d.start_drag(e.unchecked_ref())),
        on(dots, "pointermove", |d, e| d.move_drag(e.unchecked_ref())),
        on(dots, "pointerup", |d, e| d.end_drag(e.unchecked_ref(), true)),
        on(dots, "pointercancel", |d, e| d.end_drag(e.unchecked_ref(), false)),
        on(dots, "keydown", |d, e| {
            if ["Enter", " "].contains(&text(&e, "key").as_str()) {
                e.prevent_default();
                d.toggle(None);
            }
        }),
        on(dots, "animationend", |d, e| {
            if text(&e, "animationName") == "ripple" {
                class(&d.dots, "ripple", false);
            }
        }),
        on(&window, "resize", |d, _| d.layout()),
        on(&window, "message", |d, e| d.frame_says(e.unchecked_ref())),
        on(&document, "visibilitychange", |d, _| {
            if document_hidden() {
                d.hide(false);
            }
        }),
        Listener::first(&document, "focusin", |e| {
            with(|d| d.remember_box(e.composed_path().get(0)));
        }),
    ]);
    all.extend(["fullscreenchange", "webkitfullscreenchange"].map(|name| {
        on(&document, name, |d, _| {
            class(&d.wrap, "fs", fullscreen());
            d.hide(false);
        })
    }));
    all
}

fn document_hidden() -> bool {
    flag(&document(), "hidden")
}
fn fullscreen() -> bool {
    flag(&document(), "fullscreenElement") || flag(&document(), "webkitFullscreenElement")
}
fn view() -> View {
    let page = document().document_element().map_or(0, |e| e.client_width());
    let size = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    View { w: if page > 0 { f64::from(page) } else { size(window().inner_width()) }, h: size(window().inner_height()) }
}
fn read_spot(saved: &JsValue) -> Option<Spot> {
    Some(Spot { x: number(saved, "x")?, y: number(saved, "y")? })
}
/// Something you can type in.
fn is_box(el: &HtmlElement) -> bool {
    el.is_content_editable() || ["INPUT", "TEXTAREA", "SELECT"].contains(&el.tag_name().as_str())
}
fn focus(el: &HtmlElement) {
    let quiet = FocusOptions::new();
    quiet.set_prevent_scroll(true);
    let _ = el.focus_with_options(&quiet);
}

/// What the bubbles ask of the page.
struct ForDock;

impl Owner for ForDock {
    fn act(&self, action: Action) {
        let (message, done) = match action {
            Action::Activate(id) => (make(&[("type", "activate".into()), ("id", id.into())]), true),
            Action::Close(id) => (make(&[("type", "close".into()), ("id", id.into())]), false),
            Action::NewTab => (make(&[("type", "new".into())]), false),
            Action::Web(target) => (make(&[("type", "web".into()), ("target", chrome::write_target(&target))]), true),
        };
        with(|d| {
            d.call(); // in case the background just went to sleep
            if let Some(line) = &*d.line.borrow() {
                let _ = line.post(&message);
            }
            if done {
                d.hide(false);
            }
        });
    }
    fn search_opened(&self, at_once: bool) {
        with(|d| d.hold_tray(at_once));
    }
    fn search_closed(&self) {
        with(Dock::release_tray);
    }
    fn to_top(&self) {
        with(|d| d.tray.set_scroll_top(0));
    }
    fn reveal(&self, bubble: &HtmlElement) {
        with(|d| {
            let (top, end) = (bubble.offset_top(), bubble.offset_top() + bubble.offset_height());
            if top < d.tray.scroll_top() + 8 {
                d.tray.set_scroll_top(top - 8);
            } else if end > d.tray.scroll_top() + d.tray.client_height() - 8 {
                d.tray.set_scroll_top(end - d.tray.client_height() + 8);
            }
        });
    }
}

impl Dock {
    // ---------- open and close ----------
    pub fn toggle(&self, tabs: Option<Vec<Tab>>) {
        if self.open.get() { self.hide(true) } else { self.show(false, tabs) }
    }
    pub fn open_search(&self) {
        let bar = &self.bubbles.bar;
        if !self.open.get() {
            self.show(true, None);
        } else if bar.is_open() && bar.has_focus() {
            self.hide(true);
        } else {
            bar.open(true, true);
        }
    }
    /// `search`: with the search bar ready. `tabs`: the tab list, when it came along.
    fn show(&self, search: bool, tabs: Option<Vec<Tab>>) {
        if !chrome::connected() {
            return stop(); // the extension was reloaded or removed
        }
        if self.open.get() || fullscreen() {
            return;
        }
        self.drop_line.clear();
        self.reset_search.clear();
        self.bubbles.bar.close(); // it always opens with a fresh search
        if let Some(tabs) = tabs {
            self.show_tabs(tabs);
        }
        self.remember_box(deep_active().into());
        self.steals.set(0);
        self.open.set(true);
        class(&self.wrap, "quick", search);
        if search {
            self.bubbles.bar.open(false, true); // at full size before it appears; it gets the cursor in reveal()
        }
        class(&self.wrap, "open", true);
        self.describe("true", "Hide tabs");
        self.ripple();
        self.call();
        let empty = self.bubbles.count() == 0;
        self.size_later.set(search && empty);
        if search || !empty {
            self.reveal();
        } else {
            self.waiting.set(true);
            self.stop_waiting.clear();
            self.stop_waiting.set(350);
        }
        self.outside.replace(Some(Listener::first(&document(), "pointerdown", |e| {
            with(|d| {
                if !d.is_ours(&e) {
                    d.hide(false);
                }
            });
        })));
    }
    /// `give_back`: closed on purpose, so the cursor goes back to the website's text box it was in
    /// (an AI chat, say), and you can keep typing there.
    fn hide(&self, give_back: bool) {
        if !self.open.get() {
            return;
        }
        let on_page = document().active_element();
        let ours = self.root.active_element().is_some() || on_page.is_none_or(|a| a.tag_name() == "BODY");
        self.open.set(false);
        self.waiting.set(false);
        self.size_later.set(false);
        ["show", "open", "quick"].iter().for_each(|name| class(&self.wrap, name, false));
        self.describe("false", "Show tabs");
        self.outside.take();
        let bar = &self.bubbles.bar;
        if bar.is_open() {
            let _ = bar.input.blur();
            self.reset_search.clear();
            self.reset_search.set(450); // once the tray has shrunk away
        }
        let page_box = self.page_box.borrow().clone();
        if let Some(b) = page_box.filter(|b| give_back && ours && b.is_connected()) {
            focus(&b);
        }
        self.drop_line.clear();
        self.drop_line.set(800);
    }
    fn reveal(&self) {
        self.place_tray();
        settle(&self.tray);
        class(&self.wrap, "show", true);
        if self.bubbles.bar.is_open() {
            self.bubbles.bar.focus();
        }
    }
    fn describe(&self, expanded: &str, label: &str) {
        let _ = self.dots.set_attribute("aria-expanded", expanded);
        let _ = self.dots.set_attribute("aria-label", label);
    }
    fn ripple(&self) {
        class(&self.dots, "ripple", false);
        settle(&self.dots); // starts the ring again
        class(&self.dots, "ripple", true);
    }

    // ---------- the tab list ----------
    fn call(&self) {
        if self.line.borrow().is_some() || !chrome::connected() {
            return;
        }
        let Ok(line) = chrome::connect(&make(&[("name", "gt-dock".into())])) else { return };
        line.on_message().listen(Closure::<dyn FnMut(JsValue)>::new(|m: JsValue| {
            if text(&m, "type") == "gt-tabs" {
                with(|d| d.show_tabs(chrome::read_tabs(&get(&m, "tabs"))));
            }
        }));
        line.on_disconnect().listen(Closure::<dyn FnMut()>::new(|| {
            with(|d| {
                d.line.take();
                d.call_again.set(300);
            });
        }));
        self.line.replace(Some(line));
    }
    fn hang_up(&self) {
        if let Some(line) = self.line.take() {
            let _ = line.disconnect();
        }
    }
    fn show_tabs(&self, tabs: Vec<Tab>) {
        let any = !tabs.is_empty();
        self.bubbles.show(tabs);
        if any && self.bubbles.bar.is_open() && self.size_later.replace(false) {
            self.hold_width(None);
            style(&self.tray, "min-height", "");
            self.hold_tray(true);
        }
        self.place_tray();
        self.tabs_are_here();
    }
    fn tabs_are_here(&self) {
        if self.waiting.replace(false) {
            self.reveal();
        }
    }

    // ---------- where things go ----------
    fn move_button(&self, (x, y): (f64, f64)) {
        self.at.set((x, y));
        style(&self.dots, "transform", &format!("translate({x}px, {y}px)"));
    }
    fn layout(&self) {
        self.move_button(self.spot.get().corner(view()));
        if self.open.get() {
            self.place_tray();
        }
    }
    fn place_tray(&self) {
        let width = self.held_width.get().unwrap_or_else(|| f64::from(self.tray.offset_width()));
        let tray = place::tray(view(), self.at.get(), (width, f64::from(self.tray.offset_height())));
        style(&self.tray, "left", &format!("{}px", tray.left));
        style(&self.tray, "top", &format!("{}px", tray.top));
        style(&self.tray, "transform-origin", &format!("{}px {}px", tray.origin.0, tray.origin.1));
    }
    fn hold_width(&self, width: Option<f64>) {
        self.held_width.set(width);
        style(&self.tray, "width", &width.map_or(String::new(), |w| format!("{w}px")));
    }
    /// Holds the tray's size while searching, so it doesn't jump around as results change.
    fn hold_tray(&self, at_once: bool) {
        self.let_go.clear();
        let now = f64::from(self.tray.offset_width());
        style(&self.tray, "min-height", &format!("{}px", self.tray.offset_height()));
        let wide = now.max((SEARCH_WIDTH + 30.0).min(view().w - 32.0));
        if at_once {
            style(&self.tray, "transition", QUICK);
            self.hold_width(Some(wide));
            self.place_tray();
            settle(&self.tray);
            style(&self.tray, "transition", "");
            return;
        }
        self.glide(now, wide);
        self.place_tray();
    }
    /// Back to the size of the bubbles.
    fn release_tray(&self) {
        self.let_go.clear();
        let now = self.held_width.get().unwrap_or_else(|| f64::from(self.tray.offset_width()));
        style(&self.tray, "min-height", "");
        self.hold_width(None);
        let natural = f64::from(self.tray.offset_width());
        if self.open.get() && (natural - now).abs() > 1.0 {
            self.glide(now, natural);
            self.let_go.set(500);
        }
        self.place_tray();
    }
    /// The tray's width moves smoothly from one to the other.
    fn glide(&self, from: f64, to: f64) {
        self.hold_width(Some(from));
        if from != to {
            settle(&self.tray);
            self.hold_width(Some(to));
        }
    }

    // ---------- keys and the cursor ----------
    pub fn take_key(&self, e: &Event) -> bool {
        let (down, key) = (e.type_() == "keydown", key(e));
        if down && key.opens_search() {
            // right here, inside this key press: the next letter you type already lands in it
            e.prevent_default();
            if !flag(e, "repeat") {
                self.open_search();
            }
            return true;
        }
        if !self.open.get() {
            if down && key.key == "Alt" {
                self.get_ready();
            }
            return false;
        }
        let bar = &self.bubbles.bar;
        if !down && bar.is_open() {
            return true; // a key let go: its press was for the search, wherever the cursor is by now
        }
        if self.is_ours(e) && bar.has_focus() {
            if down {
                bar.key(e);
            }
            return true;
        }
        if down && key.key == "Escape" {
            self.hide(true);
            return true;
        }
        // typing opens the search and the letter lands there, even when a text box of the website
        // has the cursor: with the bubbles open, typing is for the search
        let types = down && key.types();
        if types {
            bar.open(true, false);
        }
        types
    }
    /// Alt went down: the tab list starts loading now, so it's there if Alt+S follows.
    fn get_ready(&self) {
        if self.line.borrow().is_none() {
            self.call();
            self.drop_line.clear();
            self.drop_line.set(4000);
        }
    }
    /// Alt+S pressed in a frame on the page: `content.js` there passes it up. Only frames inside
    /// this page count.
    fn frame_says(&self, e: &MessageEvent) {
        if text(&e.data(), "glassTabs") != "open-search" {
            return;
        }
        let page = window();
        let mut frame: Option<Window> = e.source().map(JsCast::unchecked_into).filter(|w| *w != page);
        for _ in 0..12 {
            let Some(parent) = frame.and_then(|w| w.parent().ok().flatten()) else { return };
            if parent == page {
                return self.open_search();
            }
            frame = Some(parent);
        }
    }
    fn is_ours(&self, e: &Event) -> bool {
        e.composed_path().includes(&self.host, 0)
    }
    fn remember_box(&self, el: JsValue) {
        if let Ok(el) = el.dyn_into::<HtmlElement>() {
            let inside: &Node = self.host.as_ref();
            if el != self.host && !inside.contains(Some(&el)) && is_box(&el) {
                self.page_box.replace(Some(el));
            }
        }
    }
    /// Some websites (AI chats) pull the cursor back into their own box while you search. Takes it
    /// back, unless you clicked somewhere yourself. Gives up after a few tries.
    fn take_cursor_back(&self) {
        let bar = &self.bubbles.bar;
        let lost = self.open.get() && bar.is_open() && self.root.active_element().is_none() && document().has_focus().unwrap_or(false);
        let clicked = js_sys::Date::now() - self.last_press.get() < 400.0;
        if lost && !clicked && self.steals.get() < MOST_STEALS {
            self.steals.set(self.steals.get() + 1);
            bar.focus();
        }
    }

    // ---------- drag the button ----------
    fn start_drag(&self, e: &PointerEvent) {
        if e.button() != 0 {
            return;
        }
        let from = (f64::from(e.client_x()), f64::from(e.client_y()));
        self.drag.set(Some(Drag { pointer: e.pointer_id(), from, button: self.at.get(), moved: false }));
        let _ = self.dots.set_pointer_capture(e.pointer_id());
    }
    fn move_drag(&self, e: &PointerEvent) {
        let Some(mut d) = self.drag.get().filter(|d| d.pointer == e.pointer_id()) else { return };
        let (dx, dy) = (f64::from(e.client_x()) - d.from.0, f64::from(e.client_y()) - d.from.1);
        if !d.moved {
            if dx.hypot(dy) < 5.0 {
                return;
            }
            d.moved = true;
            self.drag.set(Some(d));
            class(&self.dots, "dragging", true);
            self.hide(false);
        }
        self.move_button(place::hold_inside(d.button.0 + dx, d.button.1 + dy, view()));
    }
    fn end_drag(&self, e: &PointerEvent, released: bool) {
        let Some(d) = self.drag.get().filter(|d| d.pointer == e.pointer_id()) else { return };
        self.drag.set(None);
        class(&self.dots, "dragging", false);
        if !d.moved {
            if released {
                self.toggle(None);
            }
            return;
        }
        let spot = Spot::at(self.at.get(), view());
        self.spot.set(spot);
        self.layout(); // springs into place
        if chrome::connected() {
            let saved = make(&[("x", spot.x.into()), ("y", spot.y.into())]);
            ignore(chrome::store(&make(&[("gtPos", saved)])));
        }
    }

    // ---------- settings ----------
    fn hide_on(&self, sites: &JsValue) {
        let hidden = list(sites).contains(&self.site.as_str().into());
        class(&self.wrap, "site-hidden", hidden);
    }
    fn settings_changed(&self, changes: &JsValue) {
        let new = |name: &str| Some(get(changes, name)).filter(JsValue::is_object).map(|c| get(&c, "newValue"));
        if let Some(sites) = new("gtHidden") {
            self.hide_on(&sites);
        }
        if let Some(spot) = new("gtPos").as_ref().and_then(read_spot).filter(|_| self.drag.get().is_none()) {
            self.spot.set(spot);
            self.layout();
        }
    }
}

/// The element with the cursor, also inside a website's own components.
fn deep_active() -> Option<Element> {
    let mut active = document().active_element()?;
    while let Some(inner) = active.shadow_root().and_then(|r| r.active_element()) {
        active = inner;
    }
    Some(active)
}
