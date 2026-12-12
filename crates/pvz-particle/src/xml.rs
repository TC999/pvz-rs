// SPDX-License-Identifier: LGPL-3.0-or-later
//! The minimal element tree the particle definitions are read from.
//!
//! `particles/*.xml` is a tiny, flat schema (`<Emitter>` with leaf children and
//! a `<Field>` list), so the raw text of each leaf is all the loader needs; the
//! C++ reflection loader reads it the same way through its `XMLParser`
//! (`DefinitionReadXMLString`, Definition.cpp:680-709).

use quick_xml::events::Event;
use quick_xml::Reader;

/// One XML element: its name, the concatenated text of its own leaf content and
/// its children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Element {
    pub name: String,
    pub text: String,
    pub children: Vec<Element>,
}

/// Parse a document into its root element.
///
/// The shipped particle files may carry a single `<Emitter>` root or a list of
/// them under one wrapper, and numeric leaves are allowed to wrap lines, so the
/// text is the concatenation of everything between the start and end tags.
pub fn parse(xml: &str) -> Result<Element, quick_xml::Error> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<Element> = vec![Element {
        name: String::new(),
        text: String::new(),
        children: Vec::new(),
    }];
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                stack.push(Element {
                    name,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            Ok(Event::Text(e)) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::CData(e)) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::End(_)) => {
                if stack.len() <= 1 {
                    continue;
                }
                let done = stack.pop().expect("stack has a root");
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(done);
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => return Err(err),
        }
    }
    let mut root = stack.pop().unwrap_or_default();
    // a fragment (`<Emitter>..</Emitter><Emitter>..</Emitter>`, which the
    // shipped files may be) has no single root: keep the synthetic one, whose
    // children are the top-level elements
    if root.name.is_empty() && root.children.len() == 1 {
        let only = root.children.remove(0);
        // ref: a real document has exactly one root element
        root = only;
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_elements_and_leaf_text() {
        let doc = parse(
            "<Emitter><Name>X</Name><Field><FieldType>Friction</FieldType></Field></Emitter>",
        )
        .unwrap();
        assert_eq!(doc.name, "Emitter");
        assert_eq!(doc.children.len(), 2);
        assert_eq!(doc.children[0].name, "Name");
        assert_eq!(doc.children[0].text, "X");
        assert_eq!(doc.children[1].children[0].text, "Friction");
    }

    #[test]
    fn reads_a_list_of_emitters_under_no_wrapper() {
        let doc =
            parse("<Emitter><Name>A</Name></Emitter><Emitter><Name>B</Name></Emitter>").unwrap();
        // the fragment has no single root: both emitters sit at the top level
        assert!(doc.name.is_empty());
        assert_eq!(doc.children.len(), 2);
        let names: Vec<&str> = doc
            .children
            .iter()
            .map(|c| c.children[0].text.as_str())
            .collect();
        assert_eq!(names, vec!["A", "B"]);
    }
}
