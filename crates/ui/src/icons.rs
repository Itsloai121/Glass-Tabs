//! Small drawings.

macro_rules! icon {
    ($width:literal, $shape:literal) => {
        concat!(
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width=""#,
            $width, r#"">"#, $shape, "</svg>"
        )
    };
}

pub const CLOSE: &str = icon!("3", r#"<path d="M6 6l12 12M18 6L6 18"/>"#);
pub const PLUS: &str = icon!("2.6", r#"<path d="M12 5v14M5 12h14"/>"#);
pub const MAGNIFIER: &str = icon!("2.8", r#"<circle cx="10.5" cy="10.5" r="6.3"/><path d="M15.4 15.4L20 20"/>"#);
pub const SMALL_CLOSE: &str = icon!("3", r#"<path d="M7 7l10 10M17 7L7 17"/>"#);
pub const GLOBE: &str = icon!("2.2", r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.6 3.8 5.5 3.8 8.5s-1.2 5.9-3.8 8.5M12 3.5C9.4 6.1 8.2 9 8.2 12s1.2 5.9 3.8 8.5"/>"#);
pub const GO: &str = icon!("3", r#"<path d="M8 16L16 8M9 8h7v7"/>"#);
