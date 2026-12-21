// SPDX-License-Identifier: LGPL-3.0-or-later
//! The localization table: `properties/LawnStrings.txt` and the `[KEY]`
//! lookup every screen draws its text through.
//!
//! Clean-room translation of `src/PvzpLib/PvzpStringFile.cpp` (the string-list
//! half: `PvzpStringListReadName` 67-101, `PvzpStringListReadValue` 114-122,
//! `PvzpStringListReadItems` 124-142 and `PvzpStringTranslate` 177-185).
//!
//! The file format is a flat sequence of `[NAME]` markers each followed by its
//! text up to the next marker; the name is trimmed and upper-cased, the value
//! is trimmed and stripped of carriage returns. A key the table does not know
//! comes back as `<Missing NAME>`, exactly like the C++.

use std::collections::HashMap;

/// The table. // ref: `gSexyAppBase->mStringProperties`
#[derive(Debug, Clone, Default)]
pub struct StringTable {
    /// upper-cased key -> value
    entries: HashMap<String, String>,
}

impl StringTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// ref: `SetString` -- the key is stored upper-cased
    pub fn insert(&mut self, name: &str, value: &str) {
        self.entries
            .insert(name.trim().to_uppercase(), value.trim().to_string());
    }

    /// ref: `PvzpStringListFind` (162-175) -- a missing key becomes
    /// `<Missing NAME>` rather than an empty string, so a hole is visible.
    pub fn find(&self, name: &str) -> String {
        match self.entries.get(&name.to_uppercase()) {
            Some(value) => value.clone(),
            None => format!("<Missing {name}>"),
        }
    }

    /// ref: `PvzpStringTryTranslate` (187-197) -- `None` when the key is not
    /// a `[KEY]` marker or the table does not know it.
    pub fn try_translate(&self, text: &str) -> Option<String> {
        let name = bracket_key(text)?;
        self.entries.get(&name.to_uppercase()).cloned()
    }

    /// ref: `PvzpStringTranslate` (177-185) -- only a `[KEY]` marker is looked
    /// up; any other string passes through untouched.
    pub fn translate(&self, text: &str) -> String {
        match bracket_key(text) {
            Some(name) => self.find(&name),
            None => text.to_string(),
        }
    }

    /// ref: `SexyAppBase::GetString(theId, theDefault)` (SexyAppBase.cpp:3123-3131)
    /// -- a raw property lookup. Unlike [`Self::translate`] the key is not a
    /// `[KEY]` marker, and a missing entry returns the caller's default rather
    /// than `<Missing NAME>`. This is what screens such as the achievement
    /// reel use for `ACHIEVEMENTS_TITLE` and the achievement names.
    pub fn get_string(&self, name: &str, default: &str) -> String {
        match self.entries.get(&name.to_uppercase()) {
            Some(value) => value.clone(),
            None => default.to_string(),
        }
    }

    /// ref: `PvzpStringListExists` (199-202)
    pub fn contains_key(&self, text: &str) -> bool {
        self.try_translate(text).is_some()
    }

    /// ref: `PvzpStringListReadItems` (124-142)
    pub fn load_items(&mut self, text: &str) -> bool {
        let bytes = text.as_bytes();
        let mut offset = 0usize;
        loop {
            let Some(name) = read_name(bytes, &mut offset) else {
                return false;
            };
            if name.is_empty() {
                return true;
            }
            let value = read_value(bytes, &mut offset);
            self.insert(&name, &value);
        }
    }

    /// ref: `PvzpStringListReadFile` (144-154)
    pub fn load_file(&mut self, text: &str) -> bool {
        self.load_items(text)
    }
}

/// ref: `PvzpStringListReadName` (67-101) -- the next `[NAME]` marker.
fn read_name(bytes: &[u8], offset: &mut usize) -> Option<String> {
    let rest = &bytes[*offset..];
    let start = rest.iter().position(|b| *b == b'[');
    let Some(start) = start else {
        // ref: 72-79 -- only whitespace left means "done"
        let tail = std::str::from_utf8(rest).ok()?;
        if tail.chars().all(char::is_whitespace) {
            return Some(String::new());
        }
        return None;
    };
    let after = &rest[start + 1..];
    let end = after.iter().position(|b| *b == b']')?;
    let name = std::str::from_utf8(&after[..end]).ok()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    // ref: 98 -- the C++ advances past the ']' from the marker start
    *offset += start + 1 + end + 1;
    Some(name)
}

/// ref: `PvzpStringListReadValue` (114-122) -- the text up to the next marker.
fn read_value(bytes: &[u8], offset: &mut usize) -> String {
    let rest = &bytes[*offset..];
    let end = rest.iter().position(|b| *b == b'[').unwrap_or(rest.len());
    let raw = String::from_utf8_lossy(&rest[..end]);
    // ref: 118-119 -- trimmed, carriage returns removed
    let value = raw.trim().replace('\r', "");
    *offset += end;
    value
}

/// The `NAME` inside a `[NAME]` marker. // ref: 179-183
fn bracket_key(text: &str) -> Option<String> {
    if text.len() >= 3 && text.starts_with('[') {
        Some(text[1..text.len() - 1].to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_and_its_text_round_trip() {
        // ref: the `[KEY]value` layout
        let mut table = StringTable::new();
        assert!(table.load_items("[QUIT_HEADER]Leave Game?[QUIT_MESSAGE]Are you sure?"));
        assert_eq!(table.len(), 2);
        assert_eq!(table.translate("[QUIT_HEADER]"), "Leave Game?");
        assert_eq!(table.translate("[QUIT_MESSAGE]"), "Are you sure?");
    }

    #[test]
    fn the_last_entry_runs_to_the_end_of_the_file() {
        let mut table = StringTable::new();
        assert!(table.load_items("[A]one[B]two\n"));
        assert_eq!(table.translate("[B]"), "two");
    }

    #[test]
    fn a_plain_string_passes_through() {
        // ref: 179-184
        let mut table = StringTable::new();
        table.insert("A", "one");
        assert_eq!(table.translate("plain text"), "plain text");
        assert_eq!(table.translate("[]"), "[]", "too short to be a marker");
    }

    #[test]
    fn a_missing_key_reports_its_name() {
        // ref: 171-173
        let table = StringTable::new();
        assert_eq!(table.translate("[NOPE]"), "<Missing NOPE>");
        assert!(table.try_translate("[NOPE]").is_none());
        assert!(!table.contains_key("[NOPE]"));
    }

    #[test]
    fn keys_are_case_insensitive() {
        let mut table = StringTable::new();
        table.insert("Quit_Header", "Leave Game?");
        assert_eq!(table.translate("[QUIT_HEADER]"), "Leave Game?");
        assert_eq!(table.translate("[quit_header]"), "Leave Game?");
    }

    #[test]
    fn get_string_is_a_raw_lookup_with_a_default() {
        // ref: SexyAppBase::GetString(3123-3131) -- bare keys, no `[KEY]`
        // marker parsing, and a missing key returns the default.
        let mut table = StringTable::new();
        table.insert("ACHIEVEMENTS_TITLE", "Achievements");
        assert_eq!(
            table.get_string("ACHIEVEMENTS_TITLE", "ACHIEVEMENTS"),
            "Achievements"
        );
        assert_eq!(
            table.get_string("NO_SUCH_KEY", "ACHIEVEMENTS"),
            "ACHIEVEMENTS"
        );
        assert_eq!(
            table.get_string("[ACHIEVEMENTS_TITLE]", "fallback"),
            "fallback",
            "GetString does not strip brackets"
        );
    }

    #[test]
    fn carriage_returns_are_stripped_and_text_trimmed() {
        // ref: 118-119
        let mut table = StringTable::new();
        assert!(table.load_items("[A]  one\r\ntwo  [B]x"));
        assert_eq!(table.translate("[A]"), "one\ntwo");
    }

    #[test]
    fn a_marker_with_no_value_is_an_empty_string() {
        let mut table = StringTable::new();
        assert!(table.load_items("[A][B]two"));
        assert_eq!(table.translate("[A]"), "");
        assert_eq!(table.translate("[B]"), "two");
    }

    #[test]
    fn whitespace_only_trailing_text_ends_the_parse() {
        // ref: 72-79
        let mut table = StringTable::new();
        assert!(table.load_items("[A]one\n\n   "));
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn an_unterminated_marker_is_rejected() {
        let mut table = StringTable::new();
        assert!(!table.load_items("[A]one[B]two[C"));
    }
}
