//! `resources.xml` resource manifest parsing.
//!
//! Clean-room translation of `ResourceManager` parsing in
//! `src/SexyAppFramework/misc/ResourceManager.cpp`
//! (`ParseResources` / `ParseSetDefaults` / `ParseCommonResource` /
//! `ParseImageResource` / `ParseFontResource` / `ParseSoundResource`),
//! limited to the data the Rust port needs: id -> path mapping with the
//! `SetDefaults` path/idprefix context, image rows/cols, font/sound paths.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

/// Kind of a declared resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Image,
    Font,
    Sound,
}

/// One declared resource entry.
/// // ref: ImageRes/FontRes/SoundRes common fields
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceDef {
    /// Full resource id, e.g. `IMAGE_REANIM_SUNFLOWER_HEAD`.
    pub id: String,
    pub kind: ResourceKind,
    /// Resolved path = default_path + path attribute.
    pub path: String,
    /// Name of the `<Resources id="...">` group this entry belongs to.
    pub group: String,
    /// Sprite sheet layout (images only). // ref: ImageRes mRows/mCols
    pub rows: i32,
    pub cols: i32,
    /// The `alphagrid` companion path, already joined with the default path.
    ///
    /// ref: ResourceManager.cpp:306-308 -- `mAlphaGridImage = mDefaultPath +
    /// alphagrid`. A grid resource's colour file is a flat black page and the
    /// companion holds the per-cel coverage; without the merge the page draws
    /// as an opaque black rectangle over the note.
    pub alpha_grid: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ResourceParseError {
    #[error("XML error: {0}")]
    Xml(String),
    #[error("{0}")]
    Semantic(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Parsed manifest: id lookup plus the ordered list of definitions.
#[derive(Debug, Clone, Default)]
pub struct ResourceManifest {
    pub defs: Vec<ResourceDef>,
    by_id: HashMap<String, usize>,
}

impl ResourceManifest {
    /// Case-sensitive lookup by full id.
    pub fn get(&self, id: &str) -> Option<&ResourceDef> {
        self.by_id.get(id).map(|&i| &self.defs[i])
    }

    /// All defs of one group (e.g. `LoaderBar`).
    pub fn group<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a ResourceDef> + 'a {
        self.defs.iter().filter(move |d| d.group == name)
    }
}

/// Streaming parse state. // ref: mDefaultPath/mDefaultIdPrefix/mCurResGroup
#[derive(Default)]
struct ParserState {
    default_path: String,
    default_id_prefix: String,
    cur_group: String,
}

impl ParserState {
    // ref: ParseSetDefaults
    fn set_defaults(&mut self, attrs: &Attrs) {
        if let Some(p) = attrs.get("path") {
            // ref: RemoveTrailingSlash + '/'
            let p = p.trim_end_matches('/');
            self.default_path = format!("{}/", p);
        }
        if let Some(p) = attrs.get("idprefix") {
            self.default_id_prefix = p.to_string();
        }
    }

    // ref: ParseCommonResource (id + path resolution)
    fn common(
        &self,
        attrs: &Attrs,
        kind: ResourceKind,
        out_rows: &mut i32,
        out_cols: &mut i32,
    ) -> Result<ResourceDef, ResourceParseError> {
        let path_attr = attrs
            .get("path")
            .ok_or_else(|| ResourceParseError::Semantic("No path specified.".to_string()))?;
        let path = if let Some(stripped) = path_attr.strip_prefix('!') {
            // "!program" style paths pass through unchanged
            stripped.to_string()
        } else {
            format!("{}{}", self.default_path, path_attr)
        };
        let id = match attrs.get("id") {
            Some(id) => format!("{}{}", self.default_id_prefix, id),
            None => {
                // ref: mDefaultIdPrefix + GetFileName(path, true)
                let file = path.rsplit('/').next().unwrap_or(&path);
                format!("{}{}", self.default_id_prefix, file)
            }
        };
        // image defaults // ref: rows/cols default 1
        *out_rows = attrs.get("rows").and_then(|v| v.parse().ok()).unwrap_or(1);
        *out_cols = attrs.get("cols").and_then(|v| v.parse().ok()).unwrap_or(1);
        // ref: 306-308 -- the companion mask sits in the same default path
        let alpha_grid = attrs
            .get("alphagrid")
            .map(|grid| format!("{}{}", self.default_path, grid));
        Ok(ResourceDef {
            id,
            kind,
            path,
            group: self.cur_group.clone(),
            rows: *out_rows,
            cols: *out_cols,
            alpha_grid,
        })
    }
}

type Attrs = HashMap<String, String>;

fn attrs_of(e: &quick_xml::events::BytesStart) -> Attrs {
    let mut map = Attrs::new();
    for a in e.attributes().flatten() {
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let value = String::from_utf8_lossy(&a.value).into_owned();
        map.insert(key, value);
    }
    map
}

/// Parse a resources manifest from XML text.
pub fn parse_resources(xml: &str) -> Result<ResourceManifest, ResourceParseError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut manifest = ResourceManifest::default();
    let mut st = ParserState::default();
    // depth inside a <Resources> group; 0 = outside
    let mut group_depth: usize = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match name.as_str() {
                    "Resources" => {
                        let attrs = attrs_of(&e);
                        st.cur_group = attrs.get("id").cloned().unwrap_or_default();
                        group_depth = 1;
                    }
                    "SetDefaults" if group_depth > 0 => {
                        st.set_defaults(&attrs_of(&e));
                    }
                    "Image" | "Font" | "Sound" if group_depth > 0 => {
                        let attrs = attrs_of(&e);
                        let kind = match name.as_str() {
                            "Image" => ResourceKind::Image,
                            "Font" => ResourceKind::Font,
                            _ => ResourceKind::Sound,
                        };
                        let mut rows = 1;
                        let mut cols = 1;
                        let def = st.common(&attrs, kind, &mut rows, &mut cols)?;
                        if manifest.by_id.contains_key(&def.id) {
                            // ref: "Resource already defined." Fail (duplicate ids
                            // keep the first definition)
                            continue;
                        }
                        manifest.by_id.insert(def.id.clone(), manifest.defs.len());
                        manifest.defs.push(def);
                    }
                    _ => {}
                }
                // entering any child of a group keeps group_depth > 0
                if group_depth > 0 {
                    group_depth += 1;
                }
            }
            Ok(Event::Empty(e)) => {
                // self-closing tags: handle like Start+End
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if group_depth > 0 {
                    match name.as_str() {
                        "SetDefaults" => st.set_defaults(&attrs_of(&e)),
                        "Image" | "Font" | "Sound" => {
                            let attrs = attrs_of(&e);
                            let kind = match name.as_str() {
                                "Image" => ResourceKind::Image,
                                "Font" => ResourceKind::Font,
                                _ => ResourceKind::Sound,
                            };
                            let mut rows = 1;
                            let mut cols = 1;
                            let def = st.common(&attrs, kind, &mut rows, &mut cols)?;
                            if manifest.by_id.contains_key(&def.id) {
                                continue;
                            }
                            manifest.by_id.insert(def.id.clone(), manifest.defs.len());
                            manifest.defs.push(def);
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if name == "Resources" && group_depth > 0 {
                    // leaving the group
                    // (groups do not nest in game data; treat as flat)
                    group_depth = 0;
                    st.cur_group = String::new();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ResourceParseError::Xml(e.to_string())),
            _ => {}
        }
    }

    Ok(manifest)
}

/// Load a resources manifest from a byte slice (e.g. pak entry).
pub fn load_resources_from_bytes(bytes: &[u8]) -> Result<ResourceManifest, ResourceParseError> {
    let xml = std::str::from_utf8(bytes)
        .map_err(|e| ResourceParseError::Xml(format!("invalid utf-8: {}", e)))?;
    parse_resources(xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<ResourceManifest>
<Resources id="Init">
  <SetDefaults path="images" idprefix="IMAGE_" />
  <Image id="BLANK" path="blank" />
  <SetDefaults path="reanim" idprefix="IMAGE_REANIM_" />
  <Image id="SODROLLCAP" path="SodRollCap" />
</Resources>
<Resources id="LoaderBar">
  <SetDefaults path="data" idprefix="FONT_" />
  <Font id="BRIANNETOD16" path="BrianneTod16.txt" />
  <SetDefaults path="sounds" idprefix="SOUND_" />
  <Sound id="BUTTONCLICK" path="buttonclick" />
  <Image id="SHEET" path="sheet" rows="2" cols="4" />
</Resources>
</ResourceManifest>"#;

    #[test]
    fn parses_groups_paths_and_prefixes() {
        let m = parse_resources(SAMPLE).unwrap();

        let blank = m.get("IMAGE_BLANK").unwrap();
        assert_eq!(blank.kind, ResourceKind::Image);
        assert_eq!(blank.path, "images/blank");
        assert_eq!(blank.group, "Init");

        let cap = m.get("IMAGE_REANIM_SODROLLCAP").unwrap();
        assert_eq!(cap.path, "reanim/SodRollCap");

        let font = m.get("FONT_BRIANNETOD16").unwrap();
        assert_eq!(font.kind, ResourceKind::Font);
        assert_eq!(font.path, "data/BrianneTod16.txt");

        let snd = m.get("SOUND_BUTTONCLICK").unwrap();
        assert_eq!(snd.kind, ResourceKind::Sound);
        assert_eq!(snd.path, "sounds/buttonclick");

        // The idprefix stays in effect until the next SetDefaults, so the
        // last Image of LoaderBar legitimately gets the SOUND_ prefix.
        let sheet = m.get("SOUND_SHEET").unwrap();
        assert_eq!((sheet.rows, sheet.cols), (2, 4));

        assert_eq!(m.group("LoaderBar").count(), 3);
        assert_eq!(m.get("IMAGE_BLANK").map(|d| d.group.as_str()), Some("Init"));
    }

    #[test]
    fn missing_path_fails() {
        let err = parse_resources(r#"<Resources id="g"><Image id="X" /></Resources>"#).unwrap_err();
        assert!(matches!(err, ResourceParseError::Semantic(_)));
    }

    #[test]
    fn duplicate_id_keeps_first() {
        let xml = r#"<Resources id="g">
            <SetDefaults path="images" idprefix="IMAGE_" />
            <Image id="A" path="one" />
            <Image id="A" path="two" />
        </Resources>"#;
        let m = parse_resources(xml).unwrap();
        assert_eq!(m.get("IMAGE_A").unwrap().path, "images/one");
    }
}
