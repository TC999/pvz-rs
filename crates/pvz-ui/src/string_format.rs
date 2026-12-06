//! The `{FORMAT}` control codes inside localized strings.
//!
//! LawnStrings.txt writes rich text with inline codes: `{SHORTLINE}` is a
//! divider, `{KEYWORD}` switches to the brown highlight, `{STAT}` to the red
//! number colour, `{FLAVOR}` to the flavour-text colour. The C++ parser lives in
//! `PvzpWriteString` (PvzpStringFile.cpp:227-298) and walks the string one
//! character at a time, flushing the accumulated run whenever it meets a
//! complete `{NAME}`; `PvzpWriteStringSetFormat` (204-220) looks the name up in
//! the `gLawnStringFormats` table (32-46).
//!
//! This module is the headless half of that: it turns a localized string into
//! the runs a canvas has to draw, each with its colour and line-spacing offset.
//! Drawing stays the caller's job.

/// The colour a format code switches to, as 0xAARRGGBB.
/// // ref: gLawnStringFormats (PvzpStringFile.cpp:32-46)
pub const COLOR_NORMAL: u32 = 0xFF_28_32_5A;
pub const COLOR_FLAVOR: u32 = 0xFF_8F_43_1B;
pub const COLOR_KEYWORD: u32 = 0xFF_8F_43_1B;
pub const COLOR_NOCTURNAL: u32 = 0xFF_88_32_AA;
pub const COLOR_AQUATIC: u32 = 0xFF_0B_A1_DB;
pub const COLOR_STAT: u32 = 0xFF_CC_24_1D;
pub const COLOR_METAL: u32 = 0xFF_CC_24_1D;
pub const COLOR_KEYMETAL: u32 = 0xFF_8F_43_1B;

/// One format the parser knows.
/// // ref: PvzpStringListFormat (PvzpStringFile.cpp:32-46)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringFormat {
    pub name: &'static str,
    /// the colour the following text draws in; `None` keeps the caller's colour
    pub color: Option<u32>,
    /// extra pixels between lines (negative pulls them together)
    pub line_spacing_offset: i32,
    /// ref: PVZP_FORMAT_IGNORE_NEWLINES (bit 0) -- newlines collapse to spaces
    pub ignore_newlines: bool,
}

/// ref: gLawnStringFormats (PvzpStringFile.cpp:32-46), in table order.
pub const LAWN_FORMATS: [StringFormat; 12] = [
    StringFormat {
        name: "NORMAL",
        color: Some(COLOR_NORMAL),
        line_spacing_offset: 0,
        ignore_newlines: false,
    },
    StringFormat {
        name: "FLAVOR",
        color: Some(COLOR_FLAVOR),
        line_spacing_offset: 0,
        ignore_newlines: true,
    },
    StringFormat {
        name: "KEYWORD",
        color: Some(COLOR_KEYWORD),
        line_spacing_offset: 0,
        ignore_newlines: false,
    },
    StringFormat {
        name: "NOCTURNAL",
        color: Some(COLOR_NOCTURNAL),
        line_spacing_offset: 0,
        ignore_newlines: false,
    },
    StringFormat {
        name: "AQUATIC",
        color: Some(COLOR_AQUATIC),
        line_spacing_offset: 0,
        ignore_newlines: false,
    },
    StringFormat {
        name: "STAT",
        color: Some(COLOR_STAT),
        line_spacing_offset: 0,
        ignore_newlines: false,
    },
    StringFormat {
        name: "METAL",
        color: Some(COLOR_METAL),
        line_spacing_offset: 0,
        ignore_newlines: true,
    },
    StringFormat {
        name: "KEYMETAL",
        color: Some(COLOR_KEYMETAL),
        line_spacing_offset: 0,
        ignore_newlines: true,
    },
    StringFormat {
        name: "SHORTLINE",
        color: None,
        line_spacing_offset: -9,
        ignore_newlines: false,
    },
    StringFormat {
        name: "EXTRASHORTLINE",
        color: None,
        line_spacing_offset: -14,
        ignore_newlines: false,
    },
    StringFormat {
        name: "CREDITS1",
        color: None,
        line_spacing_offset: 3,
        ignore_newlines: false,
    },
    StringFormat {
        name: "CREDITS2",
        color: None,
        line_spacing_offset: 2,
        ignore_newlines: false,
    },
];

/// One run of text between two format codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub text: String,
    /// the colour in force for this run
    pub color: u32,
    /// ref: the format's mLineSpacingOffset at the time the run started
    pub line_spacing_offset: i32,
}

/// ref: PvzpWriteStringSetFormat (204-220) -- the *first* entry whose name
/// prefixes `theFormat` wins, and it only overrides what it actually sets.
fn apply_format(name: &str, color: &mut u32, spacing: &mut i32) -> bool {
    for format in LAWN_FORMATS {
        if name.starts_with(format.name) {
            if let Some(new_color) = format.color {
                *color = new_color;
            }
            *spacing = format.line_spacing_offset;
            return true;
        }
    }
    false
}

/// Split a localized string into the runs a canvas draws.
///
/// `default_color` is the colour the caller already set; a format code only
/// changes it when the table names one.
/// // ref: PvzpWriteString (PvzpStringFile.cpp:256-297)
pub fn parse_runs(text: &str, default_color: u32) -> Vec<TextRun> {
    let mut runs = Vec::new();
    let mut color = default_color;
    let mut spacing = 0;
    let mut current = String::new();

    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '{' {
            // a complete "{NAME}" is a control code; anything else is literal
            if let Some(end) = text[index + 1..].find('}') {
                let name = &text[index + 1..index + 1 + end];
                // ref: 266 -- the code has to sit before the string end
                let mut next_color = color;
                let mut next_spacing = spacing;
                if apply_format(name, &mut next_color, &mut next_spacing) {
                    if !current.is_empty() {
                        runs.push(TextRun {
                            text: std::mem::take(&mut current),
                            color,
                            line_spacing_offset: spacing,
                        });
                    }
                    color = next_color;
                    spacing = next_spacing;
                    // skip past the '}'
                    for _ in 0..=end {
                        chars.next();
                    }
                    continue;
                }
            }
        }
        current.push(ch);
    }
    if !current.is_empty() {
        runs.push(TextRun {
            text: current,
            color,
            line_spacing_offset: spacing,
        });
    }
    runs
}

/// The plain text of a localized string, with every control code removed.
/// // ref: the same walk with `drawString` false
pub fn strip_formats(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '{' {
            if let Some(end) = text[index + 1..].find('}') {
                let name = &text[index + 1..index + 1 + end];
                let mut color = 0;
                let mut spacing = 0;
                if apply_format(name, &mut color, &mut spacing) {
                    for _ in 0..=end {
                        chars.next();
                    }
                    continue;
                }
            }
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortline_is_a_control_code_not_text() {
        let runs = parse_runs("{SHORTLINE}Damage: 20", COLOR_NORMAL);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "Damage: 20");
        // the divider pulls the following line up
        assert_eq!(runs[0].line_spacing_offset, -9);
    }

    #[test]
    fn keyword_and_stat_switch_colour() {
        let runs = parse_runs("{KEYWORD}Cost:{STAT} 100", COLOR_NORMAL);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "Cost:");
        assert_eq!(runs[0].color, COLOR_KEYWORD);
        assert_eq!(runs[1].text, " 100");
        assert_eq!(runs[1].color, COLOR_STAT);
    }

    #[test]
    fn flavor_returns_to_its_own_colour() {
        let runs = parse_runs("a{FLAVOR}b{NORMAL}c", COLOR_NORMAL);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[1].color, COLOR_FLAVOR);
        assert_eq!(runs[2].color, COLOR_NORMAL);
    }

    #[test]
    fn an_unknown_brace_run_stays_literal() {
        // no closing brace, and a name the table does not know
        let runs = parse_runs("a {b", COLOR_NORMAL);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "a {b");
        let runs = parse_runs("a {NOT_A_FORMAT} b", COLOR_NORMAL);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "a {NOT_A_FORMAT} b");
    }

    #[test]
    fn strip_removes_every_control_code() {
        let text = "{SHORTLINE}Damage:{STAT} normal{SHORTLINE}{FLAVOR}Why?";
        assert_eq!(strip_formats(text), "Damage: normalWhy?");
    }

    #[test]
    fn the_real_description_keeps_its_prose() {
        let raw = "{SHORTLINE}{KEYWORD}Damage:{STAT} normal\n{SHORTLINE}{FLAVOR}How can a single plant grow?";
        let runs = parse_runs(raw, COLOR_NORMAL);
        let joined: String = runs.iter().map(|r| r.text.as_str()).collect();
        assert!(joined.contains("How can a single plant grow?"));
        assert!(!joined.contains('{'));
    }
}
