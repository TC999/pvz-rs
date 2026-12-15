//! `properties/*.xml` — the string/integer/boolean/double property tables.
//!
//! Clean-room translation of `src/SexyAppFramework/misc/PropertiesParser.{h,cpp}`
//! (295 lines).
//!
//! The C++ parses one `<Properties>` root and dispatches each child element on
//! its tag:
//!
//! * `<String id=...>text</String>`            -> `mStringProperties`,
//! * `<StringArray id=...><String>..</String></StringArray>`
//! * `<Boolean id=...>1|YES|ON|TRUE|0|NO|OFF|FALSE</Boolean>` (case-insensitive),
//! * `<Integer id=...>123</Integer>`,
//! * `<Double id=...>1.5</Double>`.
//!
//! Anything else fails the whole file, and a failed `LoadProperties` is not
//! fatal at the call site (`required=false`), so a broken override file simply
//! leaves the previously loaded values in place. That is exactly the
//! `pvz-portable.xml` override contract of AGENTS.md 5.5: later files win.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug, thiserror::Error)]
pub enum PropertiesError {
    #[error("XML error: {0}")]
    Xml(String),
    #[error("{0}")]
    Semantic(String),
}

/// The accumulated property table. All five C++ maps live here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Properties {
    pub strings: HashMap<String, String>,
    pub string_arrays: HashMap<String, Vec<String>>,
    pub booleans: HashMap<String, bool>,
    pub integers: HashMap<String, i32>,
    pub doubles: HashMap<String, f64>,
}

impl Properties {
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: GetString(id, def)
    pub fn get_string<'a>(&'a self, id: &str, def: &'a str) -> &'a str {
        self.strings.get(id).map(|v| v.as_str()).unwrap_or(def)
    }

    /// ref: GetBoolean(id, def)
    pub fn get_boolean(&self, id: &str, def: bool) -> bool {
        self.booleans.get(id).copied().unwrap_or(def)
    }

    /// ref: GetInteger(id, def)
    pub fn get_integer(&self, id: &str, def: i32) -> i32 {
        self.integers.get(id).copied().unwrap_or(def)
    }

    /// ref: GetDouble(id, def)
    pub fn get_double(&self, id: &str, def: f64) -> f64 {
        self.doubles.get(id).copied().unwrap_or(def)
    }

    /// Merge another table on top of this one (later files win).
    /// // ref: LoadProperties into the same app-wide maps
    pub fn merge(&mut self, other: &Properties) {
        for (key, value) in &other.strings {
            self.strings.insert(key.clone(), value.clone());
        }
        for (key, value) in &other.string_arrays {
            self.string_arrays.insert(key.clone(), value.clone());
        }
        for (key, value) in &other.booleans {
            self.booleans.insert(key.clone(), *value);
        }
        for (key, value) in &other.integers {
            self.integers.insert(key.clone(), *value);
        }
        for (key, value) in &other.doubles {
            self.doubles.insert(key.clone(), *value);
        }
    }
}

/// ref: `Upper(val)` in the Boolean branch (PropertiesParser.cpp:160).
fn parse_boolean(text: &str) -> Result<bool, PropertiesError> {
    let upper = text.trim().to_ascii_uppercase();
    match upper.as_str() {
        "1" | "YES" | "ON" | "TRUE" => Ok(true),
        "0" | "NO" | "OFF" | "FALSE" => Ok(false),
        other => Err(PropertiesError::Semantic(format!(
            "Invalid Boolean Value: '{other}'"
        ))),
    }
}

/// ref: `StringToInt` -- a full-string parse, so "12x" is an error while the
/// C++ `StringToInt` also rejects trailing garbage.
fn parse_integer(text: &str) -> Result<i32, PropertiesError> {
    text.trim()
        .parse()
        .map_err(|_| PropertiesError::Semantic(format!("Invalid Integer Value: '{text}'")))
}

/// ref: `StringToDouble`.
fn parse_double(text: &str) -> Result<f64, PropertiesError> {
    text.trim()
        .parse()
        .map_err(|_| PropertiesError::Semantic(format!("Invalid Double Value: '{text}'")))
}

/// Parse one `properties/*.xml` document.
///
/// ref: PropertiesParser::DoParseProperties (231-268) — a file must start with
/// a `<Properties>` root; every child element is dispatched on its tag and an
/// unknown tag fails the file.
pub fn parse_properties(xml: &[u8]) -> Result<Properties, PropertiesError> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut props = Properties::new();
    let mut seen_root = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if !seen_root {
                    // ref: 243-252 -- only <Properties> may open the document
                    if tag != "Properties" {
                        return Err(PropertiesError::Semantic(format!(
                            "Invalid Section '{tag}'"
                        )));
                    }
                    seen_root = true;
                    continue;
                }
                let id = attr(&e, "id").unwrap_or_default();
                match tag.as_str() {
                    "String" => {
                        let text = read_text(&mut reader, &mut buf)?;
                        props.strings.insert(id, text);
                    }
                    "StringArray" => {
                        let items = read_string_array(&mut reader, &mut buf)?;
                        props.string_arrays.insert(id, items);
                    }
                    "Boolean" => {
                        let text = read_text(&mut reader, &mut buf)?;
                        let value = parse_boolean(&text)?;
                        props.booleans.insert(id, value);
                    }
                    "Integer" => {
                        let text = read_text(&mut reader, &mut buf)?;
                        let value = parse_integer(&text)?;
                        props.integers.insert(id, value);
                    }
                    "Double" => {
                        let text = read_text(&mut reader, &mut buf)?;
                        let value = parse_double(&text)?;
                        props.doubles.insert(id, value);
                    }
                    other => {
                        return Err(PropertiesError::Semantic(format!(
                            "Invalid Section '{other}'"
                        )));
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => return Err(PropertiesError::Xml(err.to_string())),
        }
        buf.clear();
    }

    if !seen_root {
        return Err(PropertiesError::Semantic(
            "missing <Properties> root".into(),
        ));
    }
    Ok(props)
}

/// The `id` attribute of a start element.
fn attr(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<String> {
    for attribute in e.attributes().flatten() {
        if attribute.key.as_ref() == name.as_bytes() {
            return attribute
                .unescape_value()
                .ok()
                .map(|value| value.into_owned());
        }
    }
    None
}

/// ref: ParseSingleElement (57-81) — the text content up to the matching end tag.
fn read_text(reader: &mut Reader<&[u8]>, buf: &mut Vec<u8>) -> Result<String, PropertiesError> {
    let mut text = String::new();
    loop {
        match reader.read_event_into(buf) {
            Ok(Event::Text(t)) => {
                let raw = std::str::from_utf8(t.as_ref())
                    .map_err(|err| PropertiesError::Xml(err.to_string()))?;
                text.push_str(raw);
            }
            // quick-xml 0.38 reports every entity as its own event, so the
            // C++ XMLParser's decoded text has to be reassembled here.
            Ok(Event::GeneralRef(r)) => {
                match r
                    .resolve_char_ref()
                    .map_err(|err| PropertiesError::Xml(err.to_string()))?
                {
                    // a numeric reference (&#65; / &#x41;)
                    Some(ch) => text.push(ch),
                    // ref: Sexy::XMLDecodeString (Common.cpp:422-458) -- the
                    // five XML entities plus the two PopCap ones: &nbsp; is a
                    // space and &cr; is a newline. An unknown name is dropped
                    // rather than failing, exactly like the C++ (it keeps the
                    // bare '&' and skips the name).
                    None => {
                        let name = r
                            .decode()
                            .map_err(|err| PropertiesError::Xml(err.to_string()))?;
                        match name.as_ref() {
                            "lt" => text.push('<'),
                            "amp" => text.push('&'),
                            "gt" => text.push('>'),
                            "quot" => text.push('"'),
                            "apos" => text.push('\''),
                            "nbsp" => text.push(' '),
                            // PopCap's own line break (LawnStrings uses it freely)
                            "cr" => text.push('\n'),
                            // ref: 455-457 falls through to c == '&'
                            _ => text.push('&'),
                        }
                    }
                }
            }
            Ok(Event::CData(c)) => {
                text.push_str(&String::from_utf8_lossy(&c));
            }
            Ok(Event::End(_)) => return Ok(text),
            Ok(Event::Eof) => {
                return Err(PropertiesError::Semantic(
                    "unexpected end of properties file".into(),
                ))
            }
            Ok(_) => {}
            Err(err) => return Err(PropertiesError::Xml(err.to_string())),
        }
        buf.clear();
    }
}

/// ref: ParseStringArray (83-120) — a list of `<String>` children.
fn read_string_array(
    reader: &mut Reader<&[u8]>,
    buf: &mut Vec<u8>,
) -> Result<Vec<String>, PropertiesError> {
    let mut items = Vec::new();
    loop {
        match reader.read_event_into(buf) {
            Ok(Event::Start(e)) => {
                if e.name().as_ref() != b"String" {
                    return Err(PropertiesError::Semantic(format!(
                        "Invalid Section '{}'",
                        String::from_utf8_lossy(e.name().as_ref())
                    )));
                }
                items.push(read_text(reader, buf)?);
            }
            Ok(Event::End(_)) => return Ok(items),
            Ok(Event::Eof) => {
                return Err(PropertiesError::Semantic(
                    "unexpected end of StringArray".into(),
                ))
            }
            Ok(_) => {}
            Err(err) => return Err(PropertiesError::Xml(err.to_string())),
        }
        buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(xml: &str) -> Properties {
        parse_properties(xml.as_bytes()).expect("parse")
    }

    #[test]
    fn strings_integers_booleans_and_doubles_load() {
        let props = parse(
            r#"<?xml version="1.0" encoding="UTF-8" ?>
<Properties>
  <String id="GAME_TITLE">Plants vs. Zombies</String>
  <Integer id="WINDOW_WIDTH">800</Integer>
  <Boolean id="FULLSCREEN">NO</Boolean>
  <Double id="VOLUME">0.85</Double>
</Properties>"#,
        );
        assert_eq!(props.get_string("GAME_TITLE", ""), "Plants vs. Zombies");
        assert_eq!(props.get_integer("WINDOW_WIDTH", 0), 800);
        assert!(!props.get_boolean("FULLSCREEN", true));
        assert_eq!(props.get_double("VOLUME", 0.0), 0.85);
    }

    #[test]
    fn boolean_spellings_follow_the_cpp_table() {
        for (text, expected) in [
            ("1", true),
            ("YES", true),
            ("ON", true),
            ("TRUE", true),
            ("true", true),
            ("0", false),
            ("NO", false),
            ("OFF", false),
            ("FALSE", false),
            ("off", false),
        ] {
            let xml = format!("<Properties><Boolean id=\"B\">{text}</Boolean></Properties>");
            assert_eq!(parse(&xml).get_boolean("B", !expected), expected, "{text}");
        }
    }

    #[test]
    fn an_invalid_boolean_fails_the_file() {
        let xml = "<Properties><Boolean id=\"B\">maybe</Boolean></Properties>";
        assert!(parse_properties(xml.as_bytes()).is_err());
    }

    #[test]
    fn an_invalid_integer_or_double_fails_the_file() {
        assert!(
            parse_properties(b"<Properties><Integer id=\"I\">12x</Integer></Properties>").is_err()
        );
        assert!(
            parse_properties(b"<Properties><Double id=\"D\">abc</Double></Properties>").is_err()
        );
    }

    #[test]
    fn string_arrays_keep_their_order() {
        let props = parse(
            r#"<Properties>
  <StringArray id="NAMES">
    <String>alpha</String>
    <String>beta</String>
    <String>gamma</String>
  </StringArray>
</Properties>"#,
        );
        assert_eq!(
            props
                .string_arrays
                .get("NAMES")
                .cloned()
                .unwrap_or_default(),
            vec!["alpha", "beta", "gamma"]
        );
    }

    #[test]
    fn a_missing_root_or_a_bad_section_fails() {
        assert!(parse_properties(b"<NotProperties></NotProperties>").is_err());
        assert!(parse_properties(b"").is_err());
        assert!(parse_properties(b"<Properties><Bogus id=\"B\">x</Bogus></Properties>").is_err());
    }

    #[test]
    fn defaults_are_returned_for_missing_keys() {
        let props = parse("<Properties></Properties>");
        assert_eq!(props.get_string("MISSING", "fallback"), "fallback");
        assert_eq!(props.get_integer("MISSING", 42), 42);
        assert!(props.get_boolean("MISSING", true));
        assert_eq!(props.get_double("MISSING", 1.5), 1.5);
    }

    #[test]
    fn a_later_file_overrides_the_earlier_one() {
        let mut base = parse(
            "<Properties><String id=\"S\">base</String><Integer id=\"I\">1</Integer></Properties>",
        );
        let overlay = parse(
            "<Properties><String id=\"S\">override</String><Double id=\"D\">2.5</Double></Properties>",
        );
        base.merge(&overlay);
        assert_eq!(base.get_string("S", ""), "override");
        assert_eq!(base.get_integer("I", 0), 1, "untouched keys survive");
        assert_eq!(base.get_double("D", 0.0), 2.5);
    }

    #[test]
    fn xml_entities_are_decoded_like_the_cpp_table() {
        let props = parse("<Properties><String id=\"S\">a &amp; b</String></Properties>");
        assert_eq!(props.get_string("S", ""), "a & b");

        let props = parse("<Properties><String id=\"S\">&lt;tag&gt;</String></Properties>");
        assert_eq!(props.get_string("S", ""), "<tag>");

        let props = parse("<Properties><String id=\"S\">x&quot;y&apos;z</String></Properties>");
        assert_eq!(props.get_string("S", ""), "x\"y'z");

        // the two PopCap entities
        let props = parse("<Properties><String id=\"S\">a&nbsp;b</String></Properties>");
        assert_eq!(props.get_string("S", ""), "a b");

        let props = parse("<Properties><String id=\"S\">line1&cr;line2</String></Properties>");
        assert_eq!(props.get_string("S", ""), "line1\nline2");

        // a numeric character reference
        let props = parse("<Properties><String id=\"S\">&#65;&#x42;</String></Properties>");
        assert_eq!(props.get_string("S", ""), "AB");
    }

    #[test]
    fn an_unknown_entity_keeps_the_ampersand() {
        // ref: 455-457 -- an unrecognised name leaves c as '&'
        let props = parse("<Properties><String id=\"S\">a &bogus; b</String></Properties>");
        assert_eq!(props.get_string("S", ""), "a & b");
    }

    #[test]
    fn the_shipped_default_xml_parses() {
        let xml = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../properties/default.xml"),
        )
        .expect("properties/default.xml");
        let props = parse_properties(xml.as_bytes()).expect("parse");
        // the resource folder may be an English or a localized pack, so only
        // the presence of the key and a non-empty value are language-neutral
        assert!(!props.get_string("DIALOG_BUTTON_OK", "").is_empty());
        assert!(props.strings.contains_key("LOCALE"));
    }
}
