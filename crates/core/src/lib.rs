//! The rules of Glass Tabs, with no browser in them, so `cargo test` can check them.

pub mod find;
pub mod go;
pub mod keys;
pub mod place;

/// Between `low` and `high`. When there is no room (`high` below `low`), `low` wins.
pub fn clamp(v: f64, low: f64, high: f64) -> f64 {
    v.max(low).min(high.max(low))
}

/// A tab of the browser.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub id: i32,
    pub title: String,
    pub url: String,
    pub icon: String,
    pub active: bool,
    pub pinned: bool,
    pub audible: bool,
    pub muted: bool,
    pub loading: bool,
}
