//! Making and changing the elements of a page.

use crate::document;
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event, HtmlElement};

/// A new element with a class and (our own, fixed) HTML inside.
pub fn element(tag: &str, class: &str, html: &str) -> Result<HtmlElement, JsValue> {
    let el: HtmlElement = document().create_element(tag)?.unchecked_into();
    el.set_class_name(class);
    if !html.is_empty() {
        el.set_inner_html(html);
    }
    Ok(el)
}
/// The part of `el` that fits `name`.
pub fn part<T: JsCast>(el: &Element, name: &str) -> Result<T, JsValue> {
    Ok(el.query_selector(name)?.ok_or("part missing")?.unchecked_into())
}

pub fn class(el: &Element, name: &str, on: bool) {
    let _ = el.class_list().toggle_with_force(name, on);
}
pub fn has(el: &Element, name: &str) -> bool {
    el.class_list().contains(name)
}
pub fn style(el: &HtmlElement, name: &str, value: &str) {
    let _ = el.style().set_property(name, value);
}
/// Makes the page work out its sizes now, so the next change is animated (or an ended one restarts).
pub fn settle(el: &Element) {
    el.get_bounding_client_rect();
}

/// The nearest element around the clicked spot that fits `name`.
pub fn closest(e: &Event, name: &str) -> Option<HtmlElement> {
    e.target()?.dyn_into::<Element>().ok()?.closest(name).ok()?.map(JsCast::unchecked_into)
}
