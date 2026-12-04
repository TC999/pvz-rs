//! `.reanim` XML definition parsing.
//!
//! Clean-room translation of the definition loading path in
//! `src/PvzpLib/Reanimator.cpp` (`ReanimationLoadDefinition`) and the
//! reanim field tables in `src/PvzpLib/Definition.cpp`
//! (`gReanimatorDefFields` / `gReanimatorTrackDefFields` /
//! `gReanimatorTransformDefFields`).
//!
//! The C++ loader is a generic DefMap reflection walker over a streaming XML
//! parser. The reanim schema is fixed, so this module hard-codes the same
//! field names and semantics:
//!
//! - `<fps>12</fps>`      -> `ReanimDefinition::fps` (default 12.0)
//! - `<track>` (repeated) -> one `ReanimTrack` each
//!   - `<name>`...</name>`   -> `track.name` (default "")
//!   - `<t>`...</t>` (repeated) -> one `ReanimTransform` each
//!     - `x/y/kx/ky/sx/sy/f/a` -> float fields, default `-10000.0`
//!       (`DEFAULT_FIELD_PLACEHOLDER`)
//!     - `i`            -> image resource id (e.g. `IMAGE_REANIM_HEAD`)
//!     - `font`         -> font resource id
//!     - `text`         -> string (text tracks)
//!
//! After parsing, the missing-data fill-in pass of
//! `ReanimationLoadDefinition` (Reanimator.cpp:226-260) is applied per track:
//! every unset (placeholder / None / empty) field inherits the value from the
//! previous frame; inherited floats start from (0, 0, 0, 0, 1, 1, 0, 1).

use quick_xml::events::Event;
use quick_xml::Reader;

/// Sentinel for "not set" float fields. // ref: DEFAULT_FIELD_PLACEHOLDER
pub const DEFAULT_FIELD_PLACEHOLDER: f32 = -10000.0;

/// Per-frame transform of one track. // ref: class ReanimatorTransform
#[derive(Debug, Clone, PartialEq)]
pub struct ReanimTransform {
    pub trans_x: f32,
    pub trans_y: f32,
    pub skew_x: f32,
    pub skew_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// Sprite cel index; -1.0 means "draw nothing this frame".
    pub frame: f32,
    pub alpha: f32,
    /// Image resource id (e.g. IMAGE_REANIM_HEAD), None = not set.
    pub image: Option<String>,
    /// Font resource id, None = not set.
    pub font: Option<String>,
    /// Text for text tracks, "" = not set.
    pub text: String,
}

impl Default for ReanimTransform {
    // ref: ReanimatorTransformConstructor
    fn default() -> Self {
        Self {
            trans_x: DEFAULT_FIELD_PLACEHOLDER,
            trans_y: DEFAULT_FIELD_PLACEHOLDER,
            skew_x: DEFAULT_FIELD_PLACEHOLDER,
            skew_y: DEFAULT_FIELD_PLACEHOLDER,
            scale_x: DEFAULT_FIELD_PLACEHOLDER,
            scale_y: DEFAULT_FIELD_PLACEHOLDER,
            frame: DEFAULT_FIELD_PLACEHOLDER,
            alpha: DEFAULT_FIELD_PLACEHOLDER,
            image: None,
            font: None,
            text: String::new(),
        }
    }
}

/// One animation track: a name plus one transform per frame.
/// // ref: class ReanimatorTrack
#[derive(Debug, Clone, PartialEq)]
pub struct ReanimTrack {
    pub name: String,
    pub transforms: Vec<ReanimTransform>,
}

/// Parsed `.reanim` definition. // ref: class ReanimatorDefinition
#[derive(Debug, Clone, PartialEq)]
pub struct ReanimDefinition {
    pub tracks: Vec<ReanimTrack>,
    pub fps: f32,
}

impl Default for ReanimDefinition {
    // ref: ReanimatorDefinitionConstructor
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            fps: 12.0,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ReanimParseError {
    #[error("XML error: {0}")]
    Xml(String),
    #[error("unexpected element `{0}` inside `{1}`")]
    UnexpectedElement(String, String),
    #[error("cannot parse float value `{0}` for `{1}`")]
    BadFloat(String, String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

fn parse_f32(s: &str, field: &str) -> Result<f32, ReanimParseError> {
    // C++ uses sscanf("%f") which skips leading whitespace; trim to match.
    s.trim()
        .parse::<f32>()
        .map_err(|_| ReanimParseError::BadFloat(s.to_string(), field.to_string()))
}

/// Streaming state machine over the fixed reanim element grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Top,
    Track,
    Transform,
}

/// Parse a `.reanim` definition from its XML text and apply fill-in.
pub fn parse_reanim(xml: &str) -> Result<ReanimDefinition, ReanimParseError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut def = ReanimDefinition::default();
    let mut scope = Scope::Top;

    // track under construction
    let mut track_name = String::new();
    let mut track_transforms: Vec<ReanimTransform> = Vec::new();
    let mut cur_transform: Option<ReanimTransform> = None;
    // text content of the current leaf element
    let mut leaf: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match (&scope, name.as_str()) {
                    (Scope::Top, "track") => {
                        track_name = String::new();
                        track_transforms = Vec::new();
                        scope = Scope::Track;
                    }
                    (Scope::Track, "t") => {
                        cur_transform = Some(ReanimTransform::default());
                        scope = Scope::Transform;
                    }
                    (Scope::Track, "name") => leaf = Some(String::new()),
                    (
                        Scope::Transform,
                        "x" | "y" | "kx" | "ky" | "sx" | "sy" | "f" | "a" | "i" | "font" | "text",
                    ) => {
                        leaf = Some(String::new());
                    }
                    (Scope::Top, "fps") => leaf = Some(String::new()),
                    // Unknown top-level wrapper containers are skipped.
                    (Scope::Top, _) => {}
                    _ => {
                        return Err(ReanimParseError::UnexpectedElement(
                            name,
                            format!("{:?}", scope),
                        ))
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(buf) = leaf.as_mut() {
                    buf.push_str(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match (&scope, name.as_str()) {
                    (Scope::Track, "name") => {
                        track_name = leaf.take().unwrap_or_default();
                    }
                    (Scope::Transform, "t") => {
                        // </t>: close the current transform
                        if let Some(t) = cur_transform.take() {
                            track_transforms.push(t);
                        }
                        scope = Scope::Track;
                    }
                    (Scope::Transform, leaf_name) => {
                        let value = leaf.take().unwrap_or_default();
                        let t = cur_transform.as_mut().expect("transform exists inside <t>");
                        match leaf_name {
                            "x" => t.trans_x = parse_f32(&value, leaf_name)?,
                            "y" => t.trans_y = parse_f32(&value, leaf_name)?,
                            "kx" => t.skew_x = parse_f32(&value, leaf_name)?,
                            "ky" => t.skew_y = parse_f32(&value, leaf_name)?,
                            "sx" => t.scale_x = parse_f32(&value, leaf_name)?,
                            "sy" => t.scale_y = parse_f32(&value, leaf_name)?,
                            "f" => t.frame = parse_f32(&value, leaf_name)?,
                            "a" => t.alpha = parse_f32(&value, leaf_name)?,
                            "i" => t.image = Some(value),
                            "font" => t.font = Some(value),
                            "text" => t.text = value,
                            _ => {
                                return Err(ReanimParseError::UnexpectedElement(
                                    leaf_name.to_string(),
                                    "t".to_string(),
                                ))
                            }
                        }
                    }
                    (Scope::Track, "track") => {
                        if let Some(t) = cur_transform.take() {
                            // defensive: a <t> end should have closed it
                            track_transforms.push(t);
                        }
                        def.tracks.push(ReanimTrack {
                            name: std::mem::take(&mut track_name),
                            transforms: std::mem::take(&mut track_transforms),
                        });
                        scope = Scope::Top;
                    }
                    (Scope::Top, "fps") => {
                        let value = leaf.take().unwrap_or_default();
                        def.fps = parse_f32(&value, &name)?;
                    }
                    (Scope::Top, _) => {} // skipped wrapper containers
                    _ => {
                        return Err(ReanimParseError::UnexpectedElement(
                            name,
                            format!("{:?}", scope),
                        ))
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ReanimParseError::Xml(e.to_string())),
            _ => {}
        }
    }

    fill_in_missing_data(&mut def);
    Ok(def)
}

/// Load a `.reanim` from a byte slice (e.g. pak entry contents).
pub fn load_reanim_from_bytes(bytes: &[u8]) -> Result<ReanimDefinition, ReanimParseError> {
    let xml = std::str::from_utf8(bytes)
        .map_err(|e| ReanimParseError::Xml(format!("invalid utf-8 in reanim: {}", e)))?;
    parse_reanim(xml)
}

/// Per-track fill-in of unset fields from the previous frame.
/// // ref: ReanimationLoadDefinition + ReanimationFillInMissingData
fn fill_in_missing_data(def: &mut ReanimDefinition) {
    for track in &mut def.tracks {
        let mut prev = ReanimTransform {
            // ref: the aPrev* initializers (Reanimator.cpp:229-239)
            trans_x: 0.0,
            trans_y: 0.0,
            skew_x: 0.0,
            skew_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            frame: 0.0,
            alpha: 1.0,
            image: None,
            font: None,
            text: String::new(),
        };
        for t in &mut track.transforms {
            fill_f32(&mut prev.trans_x, &mut t.trans_x);
            fill_f32(&mut prev.trans_y, &mut t.trans_y);
            fill_f32(&mut prev.skew_x, &mut t.skew_x);
            fill_f32(&mut prev.skew_y, &mut t.skew_y);
            fill_f32(&mut prev.scale_x, &mut t.scale_x);
            fill_f32(&mut prev.scale_y, &mut t.scale_y);
            fill_f32(&mut prev.frame, &mut t.frame);
            fill_f32(&mut prev.alpha, &mut t.alpha);
            fill_opt(&mut prev.image, &mut t.image);
            fill_opt(&mut prev.font, &mut t.font);
            // text: empty string inherits the previous non-empty value
            if t.text.is_empty() {
                t.text = prev.text.clone();
            } else {
                prev.text = t.text.clone();
            }
        }
    }
}

/// ref: ReanimationFillInMissingData(float&, float&)
fn fill_f32(prev: &mut f32, value: &mut f32) {
    if *value == DEFAULT_FIELD_PLACEHOLDER {
        *value = *prev;
    } else {
        *prev = *value;
    }
}

/// ref: ReanimationFillInMissingData(void*&, void*&)
fn fill_opt<T: Clone>(prev: &mut Option<T>, value: &mut Option<T>) {
    if value.is_none() {
        *value = prev.clone();
    } else {
        *prev = value.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<fps>12</fps>
<track>
<name>backleaf</name>
<t><f>-1</f></t>
<t></t>
<t><x>27.7</x><y>53</y><sx>0.555</sx><sy>0.555</sy><f>0</f><i>IMAGE_REANIM_PEASHOOTER_BACKLEAF</i></t>
<t><y>53.5</y><sx>0.561</sx><sy>0.529</sy></t>
</track>
<track>
<name>texttrack</name>
<t><text>hello</text><f>-1</f></t>
<t><text>world</text><f>-1</f></t>
</track>"#;

    #[test]
    fn parses_fps_tracks_and_fill_in() {
        let def = parse_reanim(SAMPLE).unwrap();
        assert_eq!(def.fps, 12.0);
        assert_eq!(def.tracks.len(), 2);

        let t0 = &def.tracks[0];
        assert_eq!(t0.name, "backleaf");
        assert_eq!(t0.transforms.len(), 4);

        // frame 0: f=-1 set explicitly
        assert_eq!(t0.transforms[0].frame, -1.0);
        // x/y unset -> inherit from initial prev (0.0)
        assert_eq!(t0.transforms[0].trans_x, 0.0);
        assert_eq!(t0.transforms[0].trans_y, 0.0);
        // scale unset -> initial prev (1.0)
        assert_eq!(t0.transforms[0].scale_x, 1.0);
        assert_eq!(t0.transforms[0].alpha, 1.0);

        // frame 1: empty <t> -> everything inherited from frame 0
        assert_eq!(t0.transforms[1].frame, -1.0);
        assert_eq!(t0.transforms[1].image, None);

        // frame 2: sets x/y/sx/sy/f/i
        assert_eq!(t0.transforms[2].trans_x, 27.7);
        assert_eq!(t0.transforms[2].trans_y, 53.0);
        assert_eq!(t0.transforms[2].scale_x, 0.555);
        assert_eq!(
            t0.transforms[2].image.as_deref(),
            Some("IMAGE_REANIM_PEASHOOTER_BACKLEAF")
        );

        // frame 3: only y/sx/sy set -> x/f/i inherited from frame 2
        assert_eq!(t0.transforms[3].trans_x, 27.7);
        assert_eq!(t0.transforms[3].frame, 0.0);
        assert_eq!(
            t0.transforms[3].image.as_deref(),
            Some("IMAGE_REANIM_PEASHOOTER_BACKLEAF")
        );
        assert_eq!(t0.transforms[3].scale_y, 0.529);
    }

    #[test]
    fn text_fill_in() {
        let def = parse_reanim(SAMPLE).unwrap();
        let t1 = &def.tracks[1];
        assert_eq!(t1.transforms[0].text, "hello");
        assert_eq!(t1.transforms[1].text, "world");
    }

    #[test]
    fn default_fps_is_twelve() {
        let def = parse_reanim("<track><name>a</name><t></t></track>").unwrap();
        assert_eq!(def.fps, 12.0);
        assert_eq!(def.tracks[0].name, "a");
        assert_eq!(def.tracks[0].transforms.len(), 1);
    }

    #[test]
    fn bad_float_rejected() {
        let err = parse_reanim("<track><t><x>abc</x></t></track>").unwrap_err();
        assert!(matches!(err, ReanimParseError::BadFloat(_, _)));
    }
}
