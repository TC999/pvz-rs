//! ImageFont `.txt` definition parsing (bitmap fonts).
//!
//! Clean-room translation of the `FontData::HandleCommand` subset used by
//! game font files in `src/SexyAppFramework/graphics/ImageFont.cpp`
//! (`Define`, `CreateLayer`, `LayerSetImage`, `LayerSetAscent`,
//! `LayerSetCharWidths`, `LayerSetImageMap`, `LayerSetCharOffsets`,
//! `LayerSetAscentPadding`, `LayerSetLineSpacingOffset`,
//! `LayerSetPointSize`, `SetDefaultPointSize`).
//!
//! The file is a sequence of `Command args...;` statements. Lists are
//! parenthesized and may nest: `( 1, 2, ( 3, 4 ), 5 )`. Character literals
//! are single-quoted UTF-8 (`'A'`). `Define NAME LIST` binds a name for
//! later reference; layer commands reference fonts by `LayerName`.

use std::collections::HashMap;

#[derive(Debug, thiserror::Error)]
pub enum FontParseError {
    #[error("missing semicolon after `{0}`")]
    MissingSemicolon(String),
    #[error("unknown define reference `{0}`")]
    UnknownDefine(String),
    #[error("unknown layer `{0}`")]
    UnknownLayer(String),
    #[error("list size mismatch in `{0}`")]
    SizeMismatch(String),
    #[error("bad token near `{0}`")]
    BadToken(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Glyph metrics for one character in one layer.
/// // ref: class CharData
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CharData {
    /// Advance width in pixels (0 = unset).
    pub width: i32,
    /// Source rectangle in the layer image (x, y, w, h).
    pub image_rect: Option<[i32; 4]>,
    /// Draw offset (x, y).
    pub offset: [i32; 2],
}

/// One font layer. // ref: class FontLayer (subset)
#[derive(Debug, Clone, PartialEq)]
pub struct FontLayer {
    pub name: String,
    /// Image path from LayerSetImage.
    pub image: String,
    pub ascent: i32,
    pub ascent_padding: i32,
    pub line_spacing_offset: i32,
    pub point_size: i32,
    /// ref: `FontLayer::mColorMult` (ImageFont.cpp:115) -- the layer's tint
    /// multiplier, white unless LayerSetColorMult overrides it.
    pub color_mult: [u8; 4],
    /// ref: `FontLayer::mColorAdd` (ImageFont.cpp:116) -- the tint addend,
    /// black unless LayerSetColorAdd overrides it.
    pub color_add: [u8; 4],
    /// ref: `FontLayer::mBaseOrder` (ImageFont.cpp:118) -- the order the layer's
    /// glyphs sort at inside a string (the outline layer paints under the main
    /// one).
    pub base_order: i32,
    /// Per-character metrics keyed by char.
    pub chars: HashMap<char, CharData>,
    /// Fallback height = max(rect.h + offset.y). // ref: LayerSetImageMap tail
    pub default_height: i32,
}

impl Default for FontLayer {
    fn default() -> Self {
        Self {
            name: String::new(),
            image: String::new(),
            ascent: 0,
            ascent_padding: 0,
            line_spacing_offset: 0,
            point_size: 0,
            // ref: FontLayer ctor (ImageFont.cpp:115-118)
            color_mult: [255, 255, 255, 255],
            color_add: [0, 0, 0, 0],
            base_order: 0,
            chars: HashMap::new(),
            default_height: 0,
        }
    }
}

/// Parsed font definition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImageFontDef {
    pub layers: Vec<FontLayer>,
    pub default_point_size: i32,
}

impl ImageFontDef {
    /// First layer lookup by name (case-insensitive).
    pub fn layer(&self, name: &str) -> Option<&FontLayer> {
        self.layers
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(name))
    }

    /// ref: _Font::StringWidth — sum of char widths over all layers uses the
    /// first layer in this port (game fonts ship exactly one layer).
    pub fn string_width(&self, s: &str) -> i32 {
        let Some(layer) = self.layers.first() else {
            return 0;
        };
        s.chars()
            .map(|c| layer.chars.get(&c).map(|d| d.width).unwrap_or(0))
            .sum()
    }
}

// ---------- tokenzer ----------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    /// bare word (command or name)
    Word(String),
    /// quoted literal: 'A' or '<'
    Char(String),
    /// integer
    Int(i32),
    Open,
    Close,
    Comma,
    Semi,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, FontParseError> {
    let mut toks = Vec::new();
    let b: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut at_line_start = true;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            at_line_start = true;
            i += 1;
        } else if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
        } else if at_line_start && c == '#' {
            // ref: DescParser::LoadDescriptor (510-511) -- '#' at the start of
            // a line comments the rest of the line out.
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '\u{feff}' {
            // UTF-8 BOM; load_font_from_bytes strips it, parse_font callers
            // (tests, direct text) may still pass it through.
            i += 1;
        } else if c == ';' {
            at_line_start = false;
            toks.push(Tok::Semi);
            i += 1;
        } else if c == '(' {
            at_line_start = false;
            toks.push(Tok::Open);
            i += 1;
        } else if c == ')' {
            at_line_start = false;
            toks.push(Tok::Close);
            i += 1;
        } else if c == ',' {
            at_line_start = false;
            toks.push(Tok::Comma);
            i += 1;
        } else if c == '\'' || c == '"' {
            at_line_start = false;
            // quoted literal: 'X' or "X" (the file writes the quote characters
            // themselves as "'" and '"').
            // ref: DescParser::ParseToList (336-351) -- a backslash makes the
            // next character literal (the shipped Chinese fonts write the quote
            // glyphs as '\"' and '\''), and the quote toggles quoting so the
            // quote characters never enter the value.
            let quote = c;
            i += 1;
            let mut value = String::new();
            let mut closed = false;
            while i < b.len() {
                let ch = b[i];
                if ch == '\\' {
                    i += 1;
                    if i < b.len() {
                        value.push(b[i]);
                        i += 1;
                    }
                } else if ch == quote {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    value.push(ch);
                    i += 1;
                }
            }
            if !closed {
                return Err(FontParseError::BadToken("unterminated literal".into()));
            }
            // a stray empty literal '' means the quote char itself
            if quote == '\'' && value.is_empty() {
                value.push('\'');
            }
            toks.push(Tok::Char(value));
        } else if c == '-' || c.is_ascii_digit() {
            at_line_start = false;
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let s: String = b[start..i].iter().collect();
            toks.push(Tok::Int(
                s.parse().map_err(|_| FontParseError::BadToken(s.clone()))?,
            ));
        } else {
            at_line_start = false;
            let start = i;
            while i < b.len()
                && (b[i].is_alphanumeric() || b[i] == '_' || b[i] == '.' || b[i] == '!')
            {
                i += 1;
            }
            if start == i {
                return Err(FontParseError::BadToken(b[i..].iter().take(8).collect()));
            }
            toks.push(Tok::Word(b[start..i].iter().collect()));
        }
    }
    Ok(toks)
}

// ---------- list values ----------

#[derive(Debug, Clone)]
enum Val {
    Str(String),
    Int(i32),
    List(Vec<Val>),
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    defines: HashMap<String, Vec<Val>>,
}

impl<'a> Parser<'a> {
    /// Read one command argument: either a literal list `( ... )`, a define
    /// reference (expanded into a list value), or a bare word/int/char literal.
    /// Returns `None` at the terminating `;' of the command.
    fn parse_arg(&mut self, depth: usize) -> Result<Option<Val>, FontParseError> {
        if depth > 8 {
            return Err(FontParseError::BadToken("define recursion too deep".into()));
        }
        match self.next() {
            None | Some(Tok::Semi) => Ok(None),
            Some(Tok::Open) => {
                let mut inner = Vec::new();
                loop {
                    match self.next() {
                        Some(Tok::Close) => break,
                        Some(Tok::Open) => {
                            // nested list: delegate by re-parsing one level
                            self.pos -= 1;
                            if let Some(v) = self.parse_arg(depth + 1)? {
                                inner.push(v);
                            }
                        }
                        Some(Tok::Comma) => {}
                        Some(Tok::Char(s)) => inner.push(Val::Str(s)),
                        Some(Tok::Int(v)) => inner.push(Val::Int(v)),
                        Some(Tok::Word(w)) => {
                            if let Some(vals) = self.defines.get(&w.to_ascii_uppercase()).cloned() {
                                inner.push(Val::List(vals));
                            } else {
                                inner.push(Val::Str(w));
                            }
                        }
                        None | Some(Tok::Semi) => {
                            return Err(FontParseError::MissingSemicolon("list".into()))
                        }
                    }
                }
                Ok(Some(Val::List(inner)))
            }
            Some(Tok::Close) => Err(FontParseError::BadToken("unexpected )".into())),
            Some(Tok::Comma) => self.parse_arg(depth),
            Some(Tok::Char(s)) => Ok(Some(Val::Str(s))),
            Some(Tok::Int(v)) => Ok(Some(Val::Int(v))),
            Some(Tok::Word(w)) => {
                if let Some(vals) = self.defines.get(&w.to_ascii_uppercase()).cloned() {
                    Ok(Some(Val::List(vals)))
                } else {
                    Ok(Some(Val::Str(w)))
                }
            }
        }
    }

    /// Consume a trailing ';' if present (parse_arg already ate it otherwise).
    fn skip_semi(&mut self) {
        if matches!(self.peek(), Some(Tok::Semi)) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    /// Evaluate a token stream segment until `;` into values (flattening
    /// define references).
    fn parse_values(&mut self, depth: usize) -> Result<Vec<Val>, FontParseError> {
        if depth > 8 {
            return Err(FontParseError::BadToken("define recursion too deep".into()));
        }
        let mut out = Vec::new();
        loop {
            match self.next() {
                None | Some(Tok::Semi) => return Ok(out),
                Some(Tok::Open) => {
                    let inner = self.parse_values(depth + 1)?;
                    out.push(Val::List(inner));
                    // consume the closing paren
                    match self.next() {
                        Some(Tok::Close) => {}
                        _ => return Err(FontParseError::BadToken("expected )".into())),
                    }
                }
                Some(Tok::Close) => {
                    // list end reached — push back and return
                    self.pos -= 1;
                    return Ok(out);
                }
                Some(Tok::Comma) => {}
                Some(Tok::Char(s)) => out.push(Val::Str(s)),
                Some(Tok::Int(v)) => out.push(Val::Int(v)),
                Some(Tok::Word(w)) => {
                    if let Some(vals) = self.defines.get(&w.to_ascii_uppercase()).cloned() {
                        out.extend(vals);
                    } else {
                        out.push(Val::Str(w));
                    }
                }
            }
        }
    }
}

fn val_to_str(v: &Val) -> Option<String> {
    match v {
        Val::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// ref: `FontData::GetColorFromDataElement` (ImageFont.cpp:223-246) -- a
/// four-element list is a 0..1 factor per channel, a bare integer is ARGB.
fn val_to_color(v: &Val) -> Option<[u8; 4]> {
    match v {
        Val::List(inner) if inner.len() == 4 => {
            let mut out = [0u8; 4];
            for (slot, item) in out.iter_mut().zip(inner.iter()) {
                let Val::Int(raw) = item else {
                    return None;
                };
                // C++: (int)(aFactorVector[i] * 255)
                *slot = ((*raw as f32) * 255.0).clamp(0.0, 255.0) as u8;
            }
            Some(out)
        }
        Val::Int(argb) => {
            let v = *argb as u32;
            Some([
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
                ((v >> 24) & 0xFF) as u8,
            ])
        }
        _ => None,
    }
}

fn vals_to_ints(label: &str, vals: &[Val]) -> Result<Vec<i32>, FontParseError> {
    vals.iter()
        .map(|v| match v {
            Val::Int(i) => Ok(*i),
            _ => Err(FontParseError::BadToken(label.to_string())),
        })
        .collect()
}

fn vals_to_strs(label: &str, vals: &[Val]) -> Result<Vec<String>, FontParseError> {
    vals.iter()
        .map(|v| match v {
            Val::Str(s) => Ok(s.clone()),
            _ => Err(FontParseError::BadToken(label.to_string())),
        })
        .collect()
}

fn vals_to_int_pairs(label: &str, vals: &[Val]) -> Result<Vec<[i32; 2]>, FontParseError> {
    vals.iter()
        .map(|v| match v {
            Val::List(inner) if inner.len() == 2 => {
                let a = match inner[0] {
                    Val::Int(a) => a,
                    _ => return Err(FontParseError::BadToken(label.into())),
                };
                let b = match inner[1] {
                    Val::Int(b) => b,
                    _ => return Err(FontParseError::BadToken(label.into())),
                };
                Ok([a, b])
            }
            _ => Err(FontParseError::BadToken(label.to_string())),
        })
        .collect()
}

fn vals_to_int_quads(label: &str, vals: &[Val]) -> Result<Vec<[i32; 4]>, FontParseError> {
    vals.iter()
        .map(|v| match v {
            Val::List(inner) if inner.len() == 4 => {
                let mut q = [0i32; 4];
                for (k, item) in inner.iter().enumerate() {
                    q[k] = match item {
                        Val::Int(a) => *a,
                        _ => return Err(FontParseError::BadToken(label.into())),
                    };
                }
                Ok(q)
            }
            _ => Err(FontParseError::BadToken(label.to_string())),
        })
        .collect()
}

/// Parse a font definition from its text form.
pub fn parse_font(src: &str) -> Result<ImageFontDef, FontParseError> {
    let toks = tokenize(src)?;
    let mut p = Parser {
        toks: &toks,
        pos: 0,
        defines: HashMap::new(),
    };

    let mut font = ImageFontDef::default();
    // index of the active layer for Layer* commands
    let mut cur_layer: Option<usize> = None;

    while p.pos < p.toks.len() {
        // command word
        let cmd = match p.next() {
            Some(Tok::Word(w)) => w,
            None => break,
            _ => return Err(FontParseError::BadToken("expected command".into())),
        };
        let cmd_u = cmd.to_ascii_uppercase();

        match cmd_u.as_str() {
            "DEFINE" => {
                let name = match p.next() {
                    Some(Tok::Word(w)) => w.to_ascii_uppercase(),
                    _ => return Err(FontParseError::BadToken("Define needs a name".into())),
                };
                let mut vals = p.parse_values(0)?;
                // `Define X ( ... );` stores the list contents directly
                if vals.len() == 1 {
                    if let Some(Val::List(inner)) = vals.pop() {
                        vals = inner;
                    }
                }
                p.defines.insert(name, vals);
            }
            "CREATELAYER" => {
                let name = match p.next() {
                    Some(Tok::Word(w)) => w,
                    _ => return Err(FontParseError::BadToken("CreateLayer needs a name".into())),
                };
                // consume ';'
                p.next();
                font.layers.push(FontLayer {
                    name: name.clone(),
                    ..Default::default()
                });
                cur_layer = Some(font.layers.len() - 1);
            }
            "SETDEFAULTPOINTSIZE" => {
                if let Some(Tok::Int(v)) = p.next() {
                    font.default_point_size = v;
                }
                p.next(); // ';'
            }
            "LAYERSETIMAGE" => {
                let _layer = p.next();
                let img = match p.next() {
                    Some(Tok::Word(w)) => w,
                    Some(Tok::Char(c)) => c,
                    _ => {
                        return Err(FontParseError::BadToken(
                            "LayerSetImage needs an image".into(),
                        ))
                    }
                };
                p.next(); // ';'
                if let Some(li) = cur_layer {
                    font.layers[li].image = img;
                }
            }
            "LAYERSETASCENT" => {
                p.next(); // layer name
                if let Some(Tok::Int(v)) = p.next() {
                    if let Some(li) = cur_layer {
                        font.layers[li].ascent = v;
                    }
                }
                p.next(); // ';'
            }
            "LAYERSETASCENTPADDING" => {
                p.next();
                if let Some(Tok::Int(v)) = p.next() {
                    if let Some(li) = cur_layer {
                        font.layers[li].ascent_padding = v;
                    }
                }
                p.next();
            }
            "LAYERSETLINESPACINGOFFSET" => {
                p.next();
                if let Some(Tok::Int(v)) = p.next() {
                    if let Some(li) = cur_layer {
                        font.layers[li].line_spacing_offset = v;
                    }
                }
                p.next();
            }
            "LAYERSETPOINTSIZE" => {
                p.next();
                if let Some(Tok::Int(v)) = p.next() {
                    if let Some(li) = cur_layer {
                        font.layers[li].point_size = v;
                    }
                }
                p.next();
            }
            // ref: LayerSetColorMult / LayerSetColorAdd (ImageFont.cpp:625-656)
            "LAYERSETCOLORMULT" | "LAYERSETCOLORADD" => {
                let mult = cmd_u == "LAYERSETCOLORMULT";
                p.next(); // layer name
                let value = p.parse_arg(0)?;
                p.skip_semi();
                if let Some(li) = cur_layer {
                    if let Some(color) = value.as_ref().and_then(val_to_color) {
                        if mult {
                            font.layers[li].color_mult = color;
                        } else {
                            font.layers[li].color_add = color;
                        }
                    }
                }
            }
            // ref: LayerSetBaseOrder (ImageFont.cpp:933-944)
            "LAYERSETBASEORDER" => {
                p.next(); // layer name
                if let Some(Tok::Int(v)) = p.next() {
                    if let Some(li) = cur_layer {
                        font.layers[li].base_order = v;
                    }
                }
                p.next(); // ';'
            }
            "LAYERSETCHARWIDTHS" => {
                p.next(); // layer name
                let chars = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                let widths = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                p.skip_semi();
                let chars = match chars {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let widths = match widths {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let chars = vals_to_strs("LayerSetCharWidths chars", &chars)?;
                let widths = vals_to_ints("LayerSetCharWidths widths", &widths)?;
                if chars.len() != widths.len() {
                    return Err(FontParseError::SizeMismatch("LayerSetCharWidths".into()));
                }
                if let Some(li) = cur_layer {
                    for (c, w) in chars.iter().zip(widths.iter()) {
                        if let Some(ch) = c.chars().next() {
                            font.layers[li].chars.entry(ch).or_default().width = *w;
                        }
                    }
                }
            }
            "LAYERSETIMAGEMAP" => {
                p.next();
                let chars = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                let rects = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                p.skip_semi();
                let chars = match chars {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let rects = match rects {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let rects = vals_to_int_quads("LayerSetImageMap rects", &rects)?;
                if chars.len() != rects.len() {
                    return Err(FontParseError::SizeMismatch("LayerSetImageMap".into()));
                }
                if let Some(li) = cur_layer {
                    let mut default_height = 0;
                    for (c, r) in chars.iter().zip(rects.iter()) {
                        if let Some(name) = val_to_str(c) {
                            let Some(ch) = name.chars().next() else {
                                continue;
                            };
                            let cd = font.layers[li].chars.entry(ch).or_default();
                            cd.image_rect = Some(*r);
                            default_height = default_height.max(r[3] + cd.offset[1]);
                        }
                    }
                    font.layers[li].default_height = default_height;
                }
            }
            "LAYERSETCHAROFFSETS" => {
                p.next();
                let chars = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                let offsets = p.parse_arg(0)?.unwrap_or(Val::List(Vec::new()));
                p.skip_semi();
                let chars = match chars {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let offsets = match offsets {
                    Val::List(v) => v,
                    v => vec![v],
                };
                let offsets = vals_to_int_pairs("LayerSetCharOffsets offsets", &offsets)?;
                if chars.len() != offsets.len() {
                    return Err(FontParseError::SizeMismatch("LayerSetCharOffsets".into()));
                }
                if let Some(li) = cur_layer {
                    for (c, o) in chars.iter().zip(offsets.iter()) {
                        if let Some(name) = val_to_str(c) {
                            let Some(ch) = name.chars().next() else {
                                continue;
                            };
                            let cd = font.layers[li].chars.entry(ch).or_default();
                            cd.offset = *o;
                            // ref: LayerSetImageMap recompute of default_height
                            if let Some(r) = cd.image_rect {
                                font.layers[li].default_height =
                                    font.layers[li].default_height.max(r[3] + o[1]);
                            }
                        }
                    }
                }
            }
            _ => {
                // Unknown command: skip tokens to the next ';'
                loop {
                    match p.next() {
                        None | Some(Tok::Semi) => break,
                        _ => {}
                    }
                }
            }
        }
    }

    Ok(font)
}

/// Parse a font definition from a byte slice (e.g. pak entry).
///
/// ref: FontData::Load -> DescParser::LoadDescriptor (447-461) reads the
/// descriptor with `ReadUTF8StringFromFile`, which decodes through
/// `Buffer::ToUTF8String`: UTF-8 BOM stripping, UTF-16LE/BE conversion and a
/// Windows-1252 fallback. The Chinese data files start with a UTF-8 BOM and
/// spell escaped quote glyphs as `'\"' / `'\''`; both have to be handled or
/// the whole font fails to parse and the UI draws no text at all.
pub fn load_font_from_bytes(bytes: &[u8]) -> Result<ImageFontDef, FontParseError> {
    let text = crate::decode::decode_text(bytes)
        .ok_or_else(|| FontParseError::BadToken("invalid text encoding".into()))?;
    parse_font(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_brianne_style_font() {
        let src = r#"
Define CharList
 ( 'A', 'B', 'C' );

Define WidthList
 ( 11, 13, 10 );

Define RectList
 ( ( 0, 0, 12, 23), ( 13, 0, 13, 23), ( 27, 0, 10, 23) );

Define OffsetList
 ( ( 1, 0), ( -1, 0), ( 0, 0) );

CreateLayer               Main;
LayerSetImage             Main 'BrianneTod16';
LayerSetAscent            Main 19;
LayerSetCharWidths        Main CharList WidthList;
LayerSetCharWidths        Main (' ') (5);
LayerSetImageMap          Main CharList RectList;
LayerSetCharOffsets       Main CharList OffsetList;
LayerSetAscentPadding     Main 0;
LayerSetLineSpacingOffset Main 0;
LayerSetPointSize         Main 16;

SetDefaultPointSize  16;"#;

        let f = parse_font(src).unwrap();
        assert_eq!(f.default_point_size, 16);
        assert_eq!(f.layers.len(), 1);
        let main = f.layer("Main").unwrap();
        assert_eq!(main.image, "BrianneTod16");
        assert_eq!(main.ascent, 19);
        assert_eq!(main.point_size, 16);

        let a = main.chars.get(&'A').unwrap();
        assert_eq!(a.width, 11);
        assert_eq!(a.image_rect, Some([0, 0, 12, 23]));
        assert_eq!(a.offset, [1, 0]);

        let space = main.chars.get(&' ').unwrap();
        assert_eq!(space.width, 5);
        assert_eq!(space.image_rect, None);

        let c = main.chars.get(&'C').unwrap();
        assert_eq!(c.width, 10);
        assert_eq!(c.image_rect, Some([27, 0, 10, 23]));
        assert_eq!(c.offset, [0, 0]);

        // max(rect.h + offset.y): heights are all 23, offset.y all 0
        assert_eq!(main.default_height, 23);

        assert_eq!(f.string_width("ABC"), 11 + 13 + 10);
        assert_eq!(f.string_width("A C"), 11 + 5 + 10);
    }

    /// The Chinese game fonts start with a UTF-8 BOM and write the quote glyphs
    /// as backslash escapes. Before these were handled the whole descriptor
    /// failed to parse and every font fell back to drawing nothing.
    #[test]
    fn parses_bom_and_escaped_quote_glyphs() {
        let src = "\u{feff}Define CharList ( 'A', '\\\"', '\\'', '\\\\' );\n\
Define WidthList ( 10, 12, 6, 8 );\n\
CreateLayer Main;\n\
LayerSetImage Main 'Brianne';\n\
LayerSetAscent Main 14;\n\
LayerSetCharWidths Main CharList WidthList;\n";
        let f = parse_font(src).unwrap();
        let main = f.layer("Main").unwrap();
        assert_eq!(main.chars.get(&'A').unwrap().width, 10);
        assert_eq!(main.chars.get(&'"').unwrap().width, 12, "escaped double quote");
        assert_eq!(main.chars.get(&'\'').unwrap().width, 6, "escaped apostrophe");
        assert_eq!(main.chars.get(&'\\').unwrap().width, 8, "escaped backslash");
    }

    #[test]
    fn parses_utf8_bom_bytes_and_utf16_descriptors() {
        let src = "\u{feff}CreateLayer Main;\nLayerSetAscent Main 9;\n";
        let with_bom = {
            let mut b = vec![0xEF, 0xBB, 0xBF];
            b.extend_from_slice(src.as_bytes().strip_prefix("\u{feff}".as_bytes()).unwrap());
            b
        };
        assert_eq!(load_font_from_bytes(&with_bom).unwrap().layer("Main").unwrap().ascent, 9);

        // UTF-16LE with BOM
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "CreateLayer Main;".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let f = load_font_from_bytes(&utf16).unwrap();
        assert_eq!(f.layers.len(), 1);
    }

    #[test]
    fn unknown_command_skipped() {
        let src =
            "CreateLayer Main;LayerSetAscent Main 5;SomeUnknownCmd 1 2 3;LayerSetPointSize Main 8;";
        let f = parse_font(src).unwrap();
        let m = f.layer("Main").unwrap();
        assert_eq!(m.ascent, 5);
        assert_eq!(m.point_size, 8);
    }
}
