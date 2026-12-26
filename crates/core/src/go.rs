//! What typing in the search bar can open: a site, or a search on the web.

/// Endings that make a word a file name and not a site ("main.rs" is a site, "notes.txt" isn't).
const FILE_ENDINGS: &str = " js ts jsx tsx py java cpp cs txt md json xml csv pdf doc docx xls xlsx ppt pptx png jpg jpeg gif \
    webp svg mp3 mp4 wav zip rar exe dll bat sh htm html css ";

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Site { url: String, label: String },
    /// Search the web for this.
    Words(String),
}

/// "nothing.com", "https://…" and "localhost:3000" open that site; anything else is searched.
pub fn target(typed: &str) -> Option<Target> {
    let s = typed.trim();
    if s.is_empty() {
        return None;
    }
    let search = Some(Target::Words(s.into()));
    if s.contains(char::is_whitespace) {
        return search;
    }
    let site = |url: String, label: &str| Some(Target::Site { url, label: label.into() });
    if let Some((scheme, rest)) = s.split_once("://").filter(|(_, rest)| !rest.is_empty()) {
        match scheme.to_ascii_lowercase().as_str() {
            "http" | "https" => return site(s.into(), rest),
            "ftp" | "file" => return site(s.into(), s),
            "brave" | "chrome" => return site(format!("chrome://{rest}"), s),
            _ => {}
        }
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    if name.eq_ignore_ascii_case("localhost") || is_number_address(name) {
        return site(format!("http://{s}"), s);
    }
    let is_file = host == s && s.rsplit_once('.').is_some_and(|(_, end)| FILE_ENDINGS.contains(&format!(" {} ", end.to_ascii_lowercase())));
    if is_domain(name) && !is_file {
        return site(format!("https://{s}"), s);
    }
    search
}

/// 192.168.1.1
fn is_number_address(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}
/// words.with.dots, ending in letters
fn is_domain(name: &str) -> bool {
    let Some((front, end)) = name.rsplit_once('.') else { return false };
    (2..=24).contains(&end.len())
        && end.bytes().all(|b| b.is_ascii_alphabetic())
        && front.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// May a page ask for this address to be opened?
pub fn may_open(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, _)| ["http", "https", "ftp", "file", "chrome"].contains(&scheme.to_ascii_lowercase().as_str()))
}
/// Can the bubbles be shown on this page? The browser's own pages and the web store say no.
pub fn may_show_on(url: &str) -> bool {
    ["http:", "https:", "file:"].iter().any(|s| url.starts_with(s)) && !url.starts_with("https://chromewebstore.google.com/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_open_and_words_are_searched() {
        for (typed, url, label) in [
            ("nothing.com", "https://nothing.com", "nothing.com"),
            (" Docs.RS/serde?x=1 ", "https://Docs.RS/serde?x=1", "Docs.RS/serde?x=1"),
            ("https://a.b/c", "https://a.b/c", "a.b/c"),
            ("HTTP://a", "HTTP://a", "a"),
            ("ftp://x.y", "ftp://x.y", "ftp://x.y"),
            ("brave://settings", "chrome://settings", "brave://settings"),
            ("localhost:3000/app", "http://localhost:3000/app", "localhost:3000/app"),
            ("192.168.1.1", "http://192.168.1.1", "192.168.1.1"),
            ("example.com:8080", "https://example.com:8080", "example.com:8080"),
            ("site.com/readme.md", "https://site.com/readme.md", "site.com/readme.md"),
            ("main.rs", "https://main.rs", "main.rs"),
        ] {
            assert_eq!(target(typed), Some(Target::Site { url: url.into(), label: label.into() }), "{typed}");
        }
        for typed in ["cats", "how to tie a tie", "notes.txt", "Photo.JPEG", "a..com", "1.5", "https://", "mailto://x", "a.b.c1", "example.com is down", "1.2.3.4.5", "x.com:", "-"] {
            assert_eq!(target(typed), Some(Target::Words(typed.into())), "{typed}");
        }
        assert_eq!(target("   "), None);
    }

    #[test]
    fn where_things_may_go() {
        assert!(may_open("https://a.b") && may_open("CHROME://settings") && may_open("file:///C:/"));
        assert!(!may_open("javascript:alert(1)//://") && !may_open("data:text/html,x") && !may_open(""));
        assert!(may_show_on("https://a.b") && may_show_on("file:///C:/a.html"));
        assert!(!may_show_on("chrome://settings") && !may_show_on("https://chromewebstore.google.com/x") && !may_show_on(""));
    }
}
