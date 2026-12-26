//! Which keys mean something.

/// A key press, as the browser tells it.
#[derive(Clone, Debug, Default)]
pub struct Key {
    /// What it types, like "s" or "Enter".
    pub key: String,
    /// Which key it is on the keyboard, like "KeyS".
    pub code: String,
    pub alt: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    /// Part of a letter that is still being put together (Chinese, Japanese...).
    pub composing: bool,
}

impl Key {
    /// Does it type a letter or sign? Then it belongs in the search bar.
    pub fn types(&self) -> bool {
        self.key.encode_utf16().count() == 1 && self.key != " " && !self.ctrl && !self.meta && !self.alt && !self.composing
    }
    /// Alt+S, on any keyboard layout (Arabic too), but not AltGr letters (AltGr is Ctrl+Alt).
    /// `content.js` has the same test for frames, where no Rust runs.
    pub fn opens_search(&self) -> bool {
        let latin = self.key.len() == 1 && self.key.as_bytes()[0].is_ascii_alphabetic();
        let s = if latin { self.key.eq_ignore_ascii_case("s") } else { self.code == "KeyS" };
        s && self.alt && !self.ctrl && !self.meta && !self.shift
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: &str, code: &str) -> Key {
        Key { key: key.into(), code: code.into(), ..Key::default() }
    }

    #[test]
    fn letters_type() {
        assert!(key("a", "KeyA").types() && key("س", "KeyS").types() && key("?", "Slash").types());
        assert!(!key("Enter", "Enter").types() && !key(" ", "Space").types() && !key("", "").types());
        assert!(!Key { ctrl: true, ..key("c", "KeyC") }.types() && !Key { composing: true, ..key("a", "KeyA") }.types());
    }

    #[test]
    fn alt_s_on_every_layout() {
        let alt = |k: Key| Key { alt: true, ..k };
        assert!(alt(key("s", "KeyS")).opens_search() && alt(key("S", "KeyS")).opens_search());
        assert!(alt(key("س", "KeyS")).opens_search(), "Arabic");
        assert!(alt(key("s", "Semicolon")).opens_search(), "Dvorak: the key that types s");
        assert!(!alt(key("o", "KeyS")).opens_search(), "Dvorak: the key where s would be");
        assert!(!key("s", "KeyS").opens_search());
        assert!(!Key { ctrl: true, ..alt(key("ś", "KeyS")) }.opens_search(), "AltGr");
        assert!(!Key { shift: true, ..alt(key("S", "KeyS")) }.opens_search());
    }
}
