//! What the bubbles on a page and the toolbar dropdown share: a bubble per tab, and the
//! search bar.

pub mod bar;
pub mod bubbles;
mod icons;

/// The looks of the search bar and of search results.
pub const SEARCH_CSS: &str = include_str!("search.css");
