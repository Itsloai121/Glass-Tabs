//! Reading and making plain JavaScript objects.

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

/// `from.key`, or undefined when there is no such thing (also when `from` is no object).
pub fn get(from: &JsValue, key: &str) -> JsValue {
    if from.is_null() || from.is_undefined() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(from, &key.into()).unwrap_or(JsValue::UNDEFINED)
}
/// `from.a.b.c`
pub fn dig(from: &JsValue, path: &str) -> JsValue {
    path.split('.').fold(from.clone(), |v, key| get(&v, key))
}
pub fn text(from: &JsValue, key: &str) -> String {
    get(from, key).as_string().unwrap_or_default()
}
pub fn number(from: &JsValue, key: &str) -> Option<f64> {
    get(from, key).as_f64()
}
pub fn id(from: &JsValue, key: &str) -> Option<i32> {
    number(from, key).map(|n| n as i32)
}
pub fn flag(from: &JsValue, key: &str) -> bool {
    get(from, key).is_truthy()
}
/// What is in a list. Nothing when it is no list.
pub fn list(from: &JsValue) -> Vec<JsValue> {
    if Array::is_array(from) { Array::from(from).to_vec() } else { Vec::new() }
}
pub fn set(on: &JsValue, key: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(on, &key.into(), &value.into());
}

/// A new object: `make(&[("type", "new".into())])`.
pub fn make(fields: &[(&str, JsValue)]) -> JsValue {
    let o = Object::new();
    for (key, value) in fields {
        set(&o, key, value);
    }
    o.into()
}
