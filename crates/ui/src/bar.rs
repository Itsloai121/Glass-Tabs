//! The search bar: a round glass magnifier that stretches into a text box. The hint types itself
//! in letter by letter, and every letter you type pops in glowing.

use crate::icons;
use glass_tabs_core::find::changed;
use glass_tabs_web::events::{hear, key, later, Alarm, Listener};
use glass_tabs_web::object::text;
use glass_tabs_web::parts::{class, closest, element, part, settle, style};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use web_sys::{DocumentFragment, Element, Event, FocusOptions, HtmlElement, HtmlInputElement, ShadowRoot};

const HINTS: [&str; 3] = ["Search tabs or the web…", "Type a site like nothing.com", "Enter opens the first result"];
const HINT_TIME: i32 = 3800;

/// What the bar tells the bubbles.
pub enum Said {
    Typed(String),
    Enter,
    /// Up or down in the results.
    Move(i32),
    /// `at_once`: at its full size in one go, instead of stretching open.
    Opened { at_once: bool },
    Closed,
}

pub struct Bar {
    pub el: HtmlElement,
    pub input: HtmlInputElement,
    x: HtmlElement,
    hint: HtmlElement,
    track: HtmlElement,
    open: Cell<bool>,
    /// The letters drawn now, one `<span>` each.
    letters: RefCell<Vec<char>>,
    hint_at: Cell<usize>,
    next_hint: Alarm,
    swap_hint: Alarm,
    follow: Alarm,
    grown: Alarm,
    say: Box<dyn Fn(Said)>,
    _listeners: Vec<Listener>,
}

impl Bar {
    pub fn new(say: impl Fn(Said) + 'static) -> Result<Rc<Bar>, JsValue> {
        let html = format!(
            r#"<button class="sb-ico" type="button" title="Search tabs or the web (or just start typing)" aria-label="Search tabs">{}</button>
<span class="sb-field"><input class="sb-in" type="text" spellcheck="false" autocomplete="off" tabindex="-1" aria-label="Search tabs">
<span class="sb-ph" aria-hidden="true"></span><span class="sb-echo" aria-hidden="true"><span class="sb-track"></span></span></span>
<button class="sb-x" type="button" tabindex="-1" title="Close search (Esc)" aria-label="Close search">{}</button>"#,
            icons::MAGNIFIER, icons::SMALL_CLOSE
        );
        let el = element("div", "sb", &html)?;
        let (input, x, hint, track) = (part(&el, ".sb-in")?, part(&el, ".sb-x")?, part(&el, ".sb-ph")?, part(&el, ".sb-track")?);
        Ok(Rc::new_cyclic(|me| Bar {
            _listeners: Bar::listen(me, &el, &input),
            el,
            input,
            x,
            hint,
            track,
            open: Cell::new(false),
            letters: RefCell::default(),
            hint_at: Cell::new(0),
            next_hint: Alarm::new(later(me, |b: &Bar| {
                if b.input.value().is_empty() {
                    class(&b.hint, "out", true);
                    b.swap_hint.clear();
                    b.swap_hint.set(300);
                }
                b.next_hint.set(HINT_TIME);
            })),
            swap_hint: Alarm::new(later(me, |b: &Bar| b.show_hint((b.hint_at.get() + 1) % HINTS.len()))),
            follow: {
                let mut follow = later(me, Bar::scroll);
                Alarm::on_frame(move |_| follow())
            },
            grown: Alarm::new(later(me, |b: &Bar| class(&b.el, "instant", false))),
            say: Box::new(say),
        }))
    }

    fn listen(me: &Weak<Bar>, el: &HtmlElement, input: &HtmlInputElement) -> Vec<Listener> {
        let mut all = vec![
            Listener::new(el, "click", hear(me, |b, e| if closest(&e, ".sb-x").is_some() { b.close() } else { b.open(true, false) })),
            Listener::new(el, "animationend", hear(me, |b, e| {
                if text(&e, "animationName") == "sb-shake" {
                    class(&b.el, "shake", false);
                }
            })),
            Listener::new(input, "input", hear(me, |b, _| {
                b.open(false, false);
                b.draw();
                (b.say)(Said::Typed(b.input.value().trim().into()));
            })),
            // never a hidden bar with the cursor in it
            Listener::new(input, "focus", hear(me, |b, _| b.open(false, false))),
            Listener::new(input, "keydown", hear(me, |b, e| {
                b.key(&e);
            })),
        ];
        all.extend(["keyup", "click", "select", "focus"].map(|name| Listener::new(input, name, hear(me, |b, _| b.follow.next_frame()))));
        all
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }
    pub fn has_focus(&self) -> bool {
        let root = self.input.get_root_node();
        let active = match root.dyn_ref::<ShadowRoot>() {
            Some(root) => root.active_element(),
            None => glass_tabs_web::document().active_element(),
        };
        active.is_some_and(|a| a == *AsRef::<Element>::as_ref(&self.input))
    }
    /// How wide the open bar is, in CSS.
    pub fn set_width(&self, width: &str) {
        style(&self.el, "--sb-w", width);
    }

    pub fn open(&self, focus: bool, at_once: bool) {
        if !self.open.replace(true) {
            if at_once {
                class(&self.el, "instant", true);
            }
            class(&self.el, "open", true);
            self.input.set_tab_index(0);
            self.x.set_tab_index(0);
            self.show_hint(0);
            self.next_hint.set(HINT_TIME);
            (self.say)(Said::Opened { at_once });
            if at_once {
                settle(&self.el);
                self.grown.set(0);
            }
        }
        if focus {
            self.focus();
        }
    }
    pub fn close(&self) {
        if !self.open.replace(false) {
            return;
        }
        class(&self.el, "open", false);
        self.clear();
        let _ = self.input.blur();
        self.input.set_tab_index(-1);
        self.x.set_tab_index(-1);
        self.next_hint.clear();
        self.swap_hint.clear();
        (self.say)(Said::Closed);
    }
    fn clear(&self) {
        if !self.input.value().is_empty() {
            self.input.set_value("");
            self.draw();
            (self.say)(Said::Typed(String::new()));
        }
    }
    pub fn focus(&self) {
        let quiet = FocusOptions::new();
        quiet.set_prevent_scroll(true);
        let _ = self.input.focus_with_options(&quiet);
    }
    /// Nothing to open: the bar says no.
    pub fn shake(&self) {
        class(&self.el, "shake", false);
        settle(&self.el);
        class(&self.el, "shake", true);
    }

    /// A key pressed in the bar. It comes from the bar itself, or from the page's key guard, which
    /// then hides the key from the website.
    pub fn key(&self, e: &Event) {
        self.follow.next_frame();
        // a website grabbed the cursor during this key press: take it back, so the letter lands here
        if self.open.get() && !self.has_focus() {
            self.focus();
        }
        let key = key(e);
        if key.composing {
            return;
        }
        match key.key.as_str() {
            "Escape" if self.input.value().is_empty() => self.close(),
            "Escape" => self.clear(),
            "Enter" => (self.say)(Said::Enter),
            "ArrowDown" => (self.say)(Said::Move(1)),
            "ArrowUp" => (self.say)(Said::Move(-1)),
            _ => return,
        }
        e.prevent_default();
        e.stop_propagation();
    }

    // ---------- letters ----------
    /// The drawn letters follow the (invisible) text of the box when it scrolls.
    fn scroll(&self) {
        style(&self.track, "transform", &format!("translateX({}px)", -self.input.scroll_left()));
    }
    fn draw(&self) {
        let new: Vec<char> = self.input.value().chars().collect();
        let old = self.letters.replace(new.clone());
        let (start, old_end, new_end) = changed(&old, &new);
        let drawn = self.track.children();
        for i in (start..old_end).rev() {
            if let Some(letter) = drawn.item(i as u32) {
                letter.remove();
            }
        }
        if let Some(fresh) = letters(new[start..new_end].iter().copied(), "new", 14) {
            let _ = self.track.insert_before(&fresh, drawn.item(start as u32).as_deref());
        }
        class(&self.el, "has", !new.is_empty());
        self.scroll();
        self.follow.next_frame();
    }
    fn show_hint(&self, which: usize) {
        self.hint_at.set(which);
        class(&self.hint, "out", false);
        self.hint.set_text_content(None);
        if let Some(all) = letters(HINTS[which].chars(), "", usize::MAX) {
            let _ = self.hint.append_child(&all);
        }
    }
}

/// A `<span>` per letter. `--k` lets them move one after another.
fn letters(text: impl Iterator<Item = char>, name: &str, most: usize) -> Option<DocumentFragment> {
    let all = glass_tabs_web::document().create_document_fragment();
    for (k, letter) in text.enumerate() {
        let span = element("span", name, "").ok()?;
        span.set_text_content(Some(letter.encode_utf8(&mut [0; 4])));
        style(&span, "--k", &k.min(most).to_string());
        all.append_child(&span).ok()?;
    }
    Some(all)
}
