//! Searching the open tabs.

use crate::go::Target;
use crate::Tab;

/// What was typed, as words in small letters.
pub fn words(typed: &str) -> Vec<String> {
    typed.to_lowercase().split_whitespace().map(String::from).collect()
}

/// A web address's site, without "www.".
pub fn host(url: &str) -> &str {
    let Some((scheme, rest)) = url.split_once("://") else { return "" };
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return "";
    }
    let site = rest.split(['/', '?', '#']).next().unwrap_or("");
    let site = site.rsplit('@').next().unwrap_or("");
    let site = match site.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => site,
    };
    site.strip_prefix("www.").unwrap_or(site)
}

/// Does the tab's title or site contain every word?
pub fn matches(tab: &Tab, words: &[String]) -> bool {
    let text = format!("{} {}", tab.title, host(&tab.url)).to_lowercase();
    words.iter().all(|w| text.contains(w.as_str()))
}

/// The text in pieces, each marked when it is one of the searched words.
pub fn pieces<'a>(text: &'a str, words: &[String]) -> Vec<(&'a str, bool)> {
    let mut longest_first: Vec<&String> = words.iter().filter(|w| !w.is_empty()).collect();
    longest_first.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    let (mut out, mut plain, mut at) = (Vec::new(), 0, 0);
    while at < text.len() {
        match longest_first.iter().find_map(|w| starts_with(&text[at..], w)) {
            Some(len) => {
                if at > plain {
                    out.push((&text[plain..at], false));
                }
                out.push((&text[at..at + len], true));
                at += len;
                plain = at;
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    if plain < text.len() {
        out.push((&text[plain..], false));
    }
    out
}

/// How much of `text` the small-letter `word` covers, if the text starts with it.
fn starts_with(text: &str, word: &str) -> Option<usize> {
    let mut left = word.chars().peekable();
    for (at, c) in text.char_indices() {
        if left.peek().is_none() {
            return Some(at);
        }
        for small in c.to_lowercase() {
            if left.next() != Some(small) {
                return None;
            }
        }
    }
    left.peek().is_none().then_some(text.len())
}

/// One result of a search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Tab(i32),
    /// Opening a site, or searching the web.
    Web,
}

/// The results in order: a site goes first, so Enter opens it. A web search goes after the tabs.
pub fn picks(tabs: &[Tab], words: &[String], target: Option<&Target>) -> Vec<Pick> {
    let found = tabs.iter().filter(|t| matches(t, words)).map(|t| Pick::Tab(t.id));
    match target {
        None => found.collect(),
        Some(Target::Site { .. }) => std::iter::once(Pick::Web).chain(found).collect(),
        Some(Target::Words(_)) => found.chain([Pick::Web]).collect(),
    }
}

/// The next result with the arrow keys, going round at the ends.
pub fn step(at: usize, by: i32, count: usize) -> usize {
    if count == 0 { 0 } else { (at as i64 + i64::from(by)).rem_euclid(count as i64) as usize }
}

/// Which letters changed: `(start, old end, new end)`. The rest stayed the same, so only new
/// letters get their little animation.
pub fn changed(old: &[char], new: &[char]) -> (usize, usize, usize) {
    let most = old.len().min(new.len());
    let start = (0..most).take_while(|&i| old[i] == new[i]).count();
    let end = (0..most - start).take_while(|&i| old[old.len() - 1 - i] == new[new.len() - 1 - i]).count();
    (start, old.len() - end, new.len() - end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: i32, title: &str, url: &str) -> Tab {
        Tab { id, title: title.into(), url: url.into(), ..Tab::default() }
    }

    #[test]
    fn sites_from_addresses() {
        for (url, site) in [
            ("https://www.youtube.com/watch?v=1", "youtube.com"), ("http://localhost:3000/a", "localhost"),
            ("https://me:pw@mail.example.org?x", "mail.example.org"), ("chrome://settings/search", "settings"),
            ("file:///C:/a.txt", ""), ("about:blank", ""), ("data:text/html,a://b", ""), ("http://[::1]:80/", "[::1]"), ("", ""),
        ] {
            assert_eq!(host(url), site, "{url}");
        }
    }

    #[test]
    fn every_word_must_be_somewhere() {
        let t = tab(1, "Learn RUST in a day", "https://www.example.com/x");
        for (q, hit) in [("rust", true), ("day learn", true), ("exam rust", true), ("www", false), ("rust python", false), ("", true), ("  ", true)] {
            assert_eq!(matches(&t, &words(q)), hit, "{q}");
        }
    }

    #[test]
    fn found_words_are_marked() {
        let show = |text, q| pieces(text, &words(q)).iter().map(|(t, hit)| if *hit { format!("[{t}]") } else { t.to_string() }).collect::<String>();
        assert_eq!(show("Glass Tabs", "tab glass"), "[Glass] [Tab]s");
        assert_eq!(show("Banana", "an"), "B[an][an]a");
        assert_eq!(show("searching", "sea search"), "[search]ing", "the longest word wins");
        assert_eq!(show("a.b (c)", ".b ("), "a[.b] [(]c)", "signs are only signs");
        assert_eq!(show("École ÉCOLE", "école"), "[École] [ÉCOLE]");
        assert_eq!(show("مرحبا بك", "بك"), "مرحبا [بك]");
        assert_eq!(show("🎵 music", "mus"), "🎵 [mus]ic");
        assert_eq!(show("plain", ""), "plain");
        assert_eq!(show("", "a"), "");
    }

    #[test]
    fn a_site_comes_first_and_the_web_last() {
        let tabs = [tab(1, "nothing", ""), tab(2, "other", ""), tab(3, "nothing else", "")];
        let w = words("nothing");
        assert_eq!(picks(&tabs, &w, None), [Pick::Tab(1), Pick::Tab(3)]);
        let site = Target::Site { url: String::new(), label: String::new() };
        assert_eq!(picks(&tabs, &w, Some(&site)), [Pick::Web, Pick::Tab(1), Pick::Tab(3)]);
        assert_eq!(picks(&tabs, &w, Some(&Target::Words(String::new()))), [Pick::Tab(1), Pick::Tab(3), Pick::Web]);
    }

    #[test]
    fn arrows_go_round() {
        assert_eq!([step(0, 1, 3), step(2, 1, 3), step(0, -1, 3), step(0, 1, 0)], [1, 0, 2, 0]);
    }

    #[test]
    fn only_new_letters_change() {
        let c = |a: &str, b: &str| changed(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>());
        assert_eq!(c("", "a"), (0, 0, 1));
        assert_eq!(c("tab", "tabs"), (3, 3, 4));
        assert_eq!(c("tbs", "tabs"), (1, 1, 2));
        assert_eq!(c("aa", "aaa"), (2, 2, 3));
        assert_eq!(c("glass", ""), (0, 5, 0));
        assert_eq!(c("same", "same"), (4, 4, 4));
        assert_eq!(c("old", "new"), (0, 3, 3));
    }
}
