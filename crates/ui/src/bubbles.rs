//! One glassy bubble per tab, plus the ones to open a new tab and to go to the web, and which
//! of them show while you search.

use crate::bar::{Bar, Said};
use crate::icons;
use glass_tabs_core::find::{self, Pick};
use glass_tabs_core::go::{self, Target};
use glass_tabs_core::Tab;
use glass_tabs_web::chrome::favicon;
use glass_tabs_web::events::{hear, Listener};
use glass_tabs_web::parts::{class, closest, element, has, part, style};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use web_sys::{Event, HtmlElement, HtmlImageElement, MouseEvent};

/// The right end of a bubble closes its tab, so the small × is easy to hit.
const CLOSE_ZONE: f64 = 44.0;

pub enum Action {
    Activate(i32),
    Close(i32),
    NewTab,
    Web(Target),
}

/// The place that shows the bubbles: a page or the dropdown.
pub trait Owner {
    fn act(&self, action: Action);
    fn search_opened(&self, at_once: bool);
    fn search_closed(&self);
    /// The results changed: back to the top.
    fn to_top(&self);
    /// Scrolls this bubble into view.
    fn reveal(&self, bubble: &HtmlElement);
}

pub struct Bubbles {
    pub list: HtmlElement,
    pub add: HtmlElement,
    pub bar: Rc<Bar>,
    empty: HtmlElement,
    web: WebBubble,
    owner: Box<dyn Owner>,
    tabs: RefCell<Vec<Tab>>,
    shown: RefCell<BTreeMap<i32, Bubble>>,
    typed: RefCell<String>,
    words: RefCell<Vec<String>>,
    target: RefCell<Option<Target>>,
    results: RefCell<Vec<Pick>>,
    /// Which result Enter opens.
    at: Cell<usize>,
    _listeners: [Listener; 5],
}

impl Bubbles {
    pub fn new(list: HtmlElement, owner: impl Owner + 'static) -> Result<Rc<Bubbles>, JsValue> {
        let add = element("button", "bubble add", icons::PLUS)?;
        add.set_title("New tab");
        style(&add, "--d", "4.4s");
        let empty = element("p", "sb-empty", "No open tabs match")?;
        empty.set_hidden(true);
        let web = WebBubble::new()?;
        for el in [&add, &empty, &web.el] {
            list.append_child(el)?;
        }
        let ears: Rc<OnceCell<Weak<Bubbles>>> = Rc::default();
        let listening = ears.clone();
        let bar = Bar::new(move |said| {
            if let Some(bubbles) = listening.get().and_then(Weak::upgrade) {
                bubbles.hear(said);
            }
        })?;
        Ok(Rc::new_cyclic(|me| {
            let _ = ears.set(me.clone());
            Bubbles {
                _listeners: [
                    Listener::new(&list, "click", hear(me, Bubbles::clicked)),
                    // on a long page the middle button would start scrolling, and swallow the click
                    Listener::new(&list, "mousedown", |e| {
                        if is_middle(&e) {
                            e.prevent_default();
                        }
                    }),
                    Listener::new(&list, "auxclick", hear(me, Bubbles::middle_clicked)),
                    Listener::new(&list, "mousemove", hear(me, |b: &Bubbles, e| b.light_up_close(tab_bubble(&e).filter(|at| in_close_zone(at, &e))))),
                    Listener::new(&list, "mouseleave", hear(me, |b: &Bubbles, _| b.light_up_close(None))),
                ],
                list,
                add,
                bar,
                empty,
                web,
                owner: Box::new(owner),
                tabs: RefCell::default(),
                shown: RefCell::default(),
                typed: RefCell::default(),
                words: RefCell::default(),
                target: RefCell::default(),
                results: RefCell::default(),
                at: Cell::new(0),
            }
        }))
    }

    pub fn count(&self) -> usize {
        self.shown.borrow().len()
    }

    /// Shows these tabs. Bubbles that were there stay, so their floating never restarts.
    pub fn show(&self, tabs: Vec<Tab>) {
        let searching = !self.words.borrow().is_empty();
        let mut shown = self.shown.borrow_mut();
        for (i, tab) in tabs.iter().enumerate() {
            let fresh = !shown.contains_key(&tab.id);
            if fresh {
                let Ok(bubble) = Bubble::new(tab.id) else { continue };
                let _ = self.list.insert_before(&bubble.el, Some(&self.add));
                shown.insert(tab.id, bubble);
            }
            let bubble = &shown[&tab.id];
            style(&bubble.el, "order", &i.to_string());
            if fresh || !searching {
                style(&bubble.el, "--i", &i.to_string());
            }
            bubble.show(tab);
        }
        for (el, order) in [(&self.add, tabs.len()), (&self.empty, tabs.len() + 1)] {
            style(el, "order", &order.to_string());
        }
        style(&self.add, "--i", &tabs.len().to_string());
        let here: BTreeSet<i32> = tabs.iter().map(|t| t.id).collect();
        shown.retain(|id, bubble| here.contains(id) || {
            bubble.el.remove();
            false
        });
        drop(shown);
        self.tabs.replace(tabs);
        self.filter();
    }
    /// The tab did not close after all.
    pub fn keep(&self, tab: i32) {
        if let Some(b) = self.shown.borrow().get(&tab) {
            class(&b.el, "closing", false);
        }
    }

    // ---------- search ----------
    fn hear(&self, said: Said) {
        match said {
            Said::Typed(typed) => {
                self.words.replace(find::words(&typed));
                self.typed.replace(typed);
                self.at.set(0);
                self.filter();
                self.owner.to_top();
            }
            Said::Enter => self.open_result(),
            Said::Move(by) => {
                let count = self.results.borrow().len();
                if count > 0 && !self.words.borrow().is_empty() {
                    self.at.set(find::step(self.at.get(), by, count));
                    if let Some(picked) = self.mark() {
                        self.owner.reveal(&picked);
                    }
                }
            }
            Said::Opened { at_once } => self.owner.search_opened(at_once),
            Said::Closed => self.owner.search_closed(),
        }
    }
    fn open_result(&self) {
        let picked = self.results.borrow().get(self.at.get()).copied();
        match picked {
            Some(Pick::Web) => self.go_web(),
            Some(Pick::Tab(id)) => self.owner.act(Action::Activate(id)),
            None if !self.words.borrow().is_empty() => self.bar.shake(),
            None => {}
        }
    }
    fn go_web(&self) {
        let target = self.target.borrow().clone();
        if let Some(target) = target {
            self.owner.act(Action::Web(target));
        }
    }
    fn filter(&self) {
        let (tabs, words, shown) = (self.tabs.borrow(), self.words.borrow(), self.shown.borrow());
        let searching = !words.is_empty();
        let mut hits = 0;
        for tab in tabs.iter() {
            let Some(bubble) = shown.get(&tab.id) else { continue };
            let hit = find::matches(tab, &words);
            if hit && has(&bubble.el, "miss") {
                style(&bubble.el, "--i", &hits.min(8).to_string()); // it pops back in, after the others
            }
            class(&bubble.el, "miss", !hit);
            bubble.write_title(&tab.title, &words);
            hits += usize::from(hit);
        }
        class(&self.add, "miss", searching);
        self.empty.set_hidden(!searching || hits > 0);
        let target = searching.then(|| go::target(&self.typed.borrow())).flatten();
        let order = if matches!(target, Some(Target::Site { .. })) { -1 } else { tabs.len() as i32 + 2 };
        style(&self.web.el, "order", &order.to_string());
        self.web.show(target.as_ref());
        let results = find::picks(&tabs, &words, target.as_ref());
        if self.at.get() >= results.len() {
            self.at.set(0);
        }
        self.results.replace(results);
        self.target.replace(target);
        drop((tabs, words, shown));
        self.mark();
    }
    /// Puts a ring around the result Enter opens.
    fn mark(&self) -> Option<HtmlElement> {
        let picked = match self.results.borrow().get(self.at.get()) {
            Some(Pick::Web) => Some(self.web.el.clone()),
            Some(Pick::Tab(id)) => self.shown.borrow().get(id).map(|b| b.el.clone()),
            None => None,
        }
        .filter(|_| !self.words.borrow().is_empty());
        self.only("sel", picked.as_ref());
        picked
    }
    /// Gives a class to one bubble, and takes it from the others.
    fn only(&self, name: &str, chosen: Option<&HtmlElement>) {
        for el in js_sys::Array::from(&self.list.get_elements_by_class_name(name)).iter() {
            if chosen.is_none_or(|c| &el != AsRef::<JsValue>::as_ref(c)) {
                class(el.unchecked_ref(), name, false);
            }
        }
        if let Some(el) = chosen {
            class(el, name, true);
        }
    }

    // ---------- the mouse ----------
    fn clicked(&self, e: Event) {
        if closest(&e, ".add").is_some() {
            return self.owner.act(Action::NewTab);
        }
        if closest(&e, ".web").is_some() {
            return self.go_web();
        }
        let Some((bubble, id)) = tab_bubble(&e).filter(|b| !has(b, "closing")).and_then(|b| Some((b.clone(), id_of(&b)?))) else { return };
        if in_close_zone(&bubble, &e) {
            self.close(&bubble, id);
        } else {
            self.owner.act(Action::Activate(id));
        }
    }
    /// The middle button closes, like in the real tab bar.
    fn middle_clicked(&self, e: Event) {
        if let Some((bubble, id)) = tab_bubble(&e).filter(|_| is_middle(&e)).and_then(|b| Some((b.clone(), id_of(&b)?))) {
            e.prevent_default();
            self.close(&bubble, id);
        }
    }
    /// It shrinks away at once, and the tab closes behind it.
    fn close(&self, bubble: &HtmlElement, id: i32) {
        class(bubble, "closing", true);
        self.owner.act(Action::Close(id));
    }
    /// Lights up the × whenever the mouse is where a click closes.
    fn light_up_close(&self, bubble: Option<HtmlElement>) {
        self.only("close-hover", bubble.as_ref());
    }
}

fn is_middle(e: &Event) -> bool {
    e.unchecked_ref::<MouseEvent>().button() == 1
}
fn tab_bubble(e: &Event) -> Option<HtmlElement> {
    closest(e, ".bubble[data-id]")
}
fn id_of(bubble: &HtmlElement) -> Option<i32> {
    bubble.get_attribute("data-id")?.parse().ok()
}
fn in_close_zone(bubble: &HtmlElement, e: &Event) -> bool {
    let x = f64::from(e.unchecked_ref::<MouseEvent>().client_x());
    !has(bubble, "pinned") && (closest(e, ".x").is_some() || x >= bubble.get_bounding_client_rect().right() - CLOSE_ZONE)
}

/// The bubble of one tab.
struct Bubble {
    el: HtmlElement,
    icon: HtmlImageElement,
    title: HtmlElement,
    /// The site its picture is for.
    site: RefCell<Option<String>>,
    /// The page's own picture, for when the browser has none.
    spare_icon: Rc<RefCell<String>>,
    /// The title and searched words written now.
    written: RefCell<(String, Vec<String>)>,
    _no_icon: Listener,
}

impl Bubble {
    fn new(id: i32) -> Result<Bubble, JsValue> {
        let html = format!(
            r#"<img class="fav" alt=""><span class="eq"><i></i><i></i><i></i></span><span class="title"></span><span class="x" title="Close tab">{}</span>"#,
            icons::CLOSE
        );
        let el = element("button", "bubble", &html)?;
        el.set_attribute("data-id", &id.to_string())?;
        // every bubble floats at its own speed and timing, so they never move in step
        style(&el, "--d", &format!("{:.2}s", 3.2 + js_sys::Math::random() * 1.8));
        style(&el, "--delay", &format!("{:.2}s", js_sys::Math::random() * -5.0));
        let icon: HtmlImageElement = part(&el, ".fav")?;
        let spare_icon = Rc::new(RefCell::new(String::new()));
        let (img, spare) = (icon.clone(), spare_icon.clone());
        let no_icon = Listener::new(&icon, "error", move |_| {
            let spare = spare.borrow();
            let usable = ["http:", "https:", "data:"].iter().any(|s| spare.starts_with(s));
            if usable && img.src() != *spare {
                img.set_src(&spare);
            } else {
                class(&img, "none", true);
            }
        });
        Ok(Bubble { title: part(&el, ".title")?, el, icon, site: RefCell::default(), spare_icon, written: RefCell::default(), _no_icon: no_icon })
    }
    fn show(&self, tab: &Tab) {
        let on = [("active", tab.active), ("pinned", tab.pinned), ("audible", tab.audible), ("muted", tab.muted), ("loading", tab.loading)];
        on.iter().for_each(|(name, on)| class(&self.el, name, *on));
        self.el.set_title(&tab.title);
        self.spare_icon.replace(tab.icon.clone());
        if self.site.borrow().as_ref() != Some(&tab.url) {
            self.site.replace(Some(tab.url.clone()));
            class(&self.icon, "none", false);
            self.icon.set_src(&favicon(&tab.url));
        }
    }
    /// The searched words glow in the title.
    fn write_title(&self, title: &str, words: &[String]) {
        let now = (title.to_string(), words.to_vec());
        if *self.written.borrow() == now {
            return;
        }
        self.title.set_text_content(None);
        for (piece, hit) in find::pieces(title, words) {
            let mark = if hit { element("mark", "sb-hit", "").ok() } else { None };
            let _ = match mark {
                Some(mark) => {
                    mark.set_text_content(Some(piece));
                    self.title.append_with_node_1(&mark)
                }
                None => self.title.append_with_str_1(piece),
            };
        }
        self.written.replace(now);
    }
}

/// "Open nothing.com" or "Search the web for …".
struct WebBubble {
    el: HtmlElement,
    icon: HtmlElement,
    title: HtmlElement,
}

impl WebBubble {
    fn new() -> Result<WebBubble, JsValue> {
        let html = format!(r#"<span class="wico"></span><span class="title"></span><span class="go">{}</span>"#, icons::GO);
        let el = element("button", "bubble web miss", &html)?;
        style(&el, "--d", "4.6s");
        Ok(WebBubble { icon: part(&el, ".wico")?, title: part(&el, ".title")?, el })
    }
    fn show(&self, target: Option<&Target>) {
        class(&self.el, "miss", target.is_none());
        let (kind, icon, does, what, long) = match target {
            None => return,
            Some(Target::Site { url, label }) => ("url", icons::GLOBE, "Open ", label.clone(), format!("Open {url} in a new tab")),
            Some(Target::Words(words)) => {
                ("search", icons::MAGNIFIER, "Search the web for ", format!("“{words}”"), format!("Search the web for “{words}” in a new tab"))
            }
        };
        if self.el.get_attribute("data-kind").as_deref() != Some(kind) {
            let _ = self.el.set_attribute("data-kind", kind);
            self.icon.set_inner_html(icon);
        }
        if let Ok(bold) = element("b", "", "") {
            bold.set_text_content(Some(&what));
            self.title.set_text_content(Some(does));
            let _ = self.title.append_child(&bold);
        }
        self.el.set_title(&long);
    }
}
