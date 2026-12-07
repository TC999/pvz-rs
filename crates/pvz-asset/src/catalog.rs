//! The image catalog: `resources.xml` definitions resolved to real files.
//!
//! Two jobs, both taken from the C++ resource manager:
//!
//! 1. **declaration** -- [`crate::resources`] already parses the manifest
//!    (ids, paths, `rows`/`cols`);
//! 2. **resolution** -- an id names a path *without* an extension and the pak
//!    holds `.png`/`.jpg`/`.gif`, so the path has to be probed the way
//!    `ImageLib::FastFileExists` does (ref: ImageLib.cpp:1196-1229).
//!
//! The catalog also resolves the ids a definition asks for that the manifest
//! does not declare. Reanimations name their images directly
//! (`IMAGE_REANIM_SUNFLOWER_HEAD`) and the C++ falls back to a directory walk
//! over `gDefLoadResPaths` (Definition.cpp:172):
//!
//! ```text
//! IMAGE_          -> ""            IMAGE_          -> particles/
//! IMAGE_REANIM_   -> reanim/       IMAGE_REANIM_   -> images/
//! ```
//!
//! so the same catalog answers for both spellings.

use std::collections::HashMap;

use crate::pak::{alpha_image_candidates, probe_image_path, ImageSource, PakInterface};
use crate::resources::{ResourceDef, ResourceKind, ResourceManifest};

/// One image the catalog can load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEntry {
    /// The resource id the game names, e.g. `IMAGE_REANIM_SUNFLOWER_HEAD`.
    pub id: String,
    /// The concrete file path (extension included) that exists.
    pub path: String,
    /// Sprite-sheet rows. // ref: ImageRes::mRows
    pub rows: u32,
    /// Sprite-sheet columns. // ref: ImageRes::mCols
    pub cols: u32,
    /// The image exists only as an alpha mask (`<dir>/_<name>` or `<path>_`),
    /// so it has to be painted white. // ref: ApplyAlphaAsImage
    pub alpha_only: bool,
    /// The `alphagrid` mask that holds this sheet's per-cel coverage, already
    /// resolved to a real file. // ref: ImageRes::mAlphaGridImage
    pub alpha_grid: Option<String>,
}

impl ImageEntry {
    /// Whether the sheet holds more than one cel.
    pub fn is_grid(&self) -> bool {
        self.rows > 1 || self.cols > 1
    }
}

/// The definition-path fallbacks, in the C++ order.
/// // ref: Definition.cpp:172 gDefLoadResPaths
pub const DEF_LOAD_RES_PATHS: [(&str, &str); 4] = [
    ("IMAGE_", ""),
    ("IMAGE_", "particles/"),
    ("IMAGE_REANIM_", "reanim/"),
    ("IMAGE_REANIM_", "images/"),
];

/// The resolved image table.
#[derive(Debug, Clone, Default)]
pub struct ImageCatalog {
    by_id: HashMap<String, ImageEntry>,
    /// insertion order, so a caller can preload deterministically
    order: Vec<String>,
}

impl ImageCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build the catalog from a manifest, keeping only ids that resolve.
    ///
    /// ref: ResourceManager::ParseResources -- every `<Image>` becomes a
    /// resource; the port resolves the file eagerly so a draw command can be
    /// turned into a sprite without another pak probe.
    pub fn from_manifest(source: &dyn ImageSource, manifest: &ResourceManifest) -> Self {
        let mut catalog = Self::new();
        for def in &manifest.defs {
            if def.kind != ResourceKind::Image {
                continue;
            }
            catalog.declare(source, def);
        }
        catalog
    }

    /// Add one manifest definition. A path that does not resolve is dropped:
    /// the C++ reports a load failure per resource, and a checkout without
    /// that file simply has one less sprite.
    pub fn declare(&mut self, source: &dyn ImageSource, def: &ResourceDef) -> bool {
        // ref: ImageLib::GetImage (1254-1311) -- a resource whose colour file is
        // missing but whose alpha companion exists is still loadable; it becomes
        // opaque white. `IMAGE_BLANK` ships exactly like that (`images/BLANK_.GIF`),
        // and the UI needs it as the flat-fill texture.
        let (path, alpha_only) = match probe_image_path(source, &def.path) {
            Some(path) => (path, false),
            None => match Self::resolve_glyph_image(source, &def.path) {
                Some(path) => (path, true),
                None => return false,
            },
        };
        // ref: 306-308 -- the mask is a separate image; keep the path it
        // resolves to so the decode can composite it
        let alpha_grid = def
            .alpha_grid
            .as_deref()
            .and_then(|base| probe_image_path(source, base));
        self.insert(ImageEntry {
            id: def.id.clone(),
            path,
            rows: def.rows.max(1) as u32,
            cols: def.cols.max(1) as u32,
            alpha_only,
            alpha_grid,
        })
    }

    fn insert(&mut self, entry: ImageEntry) -> bool {
        if self.by_id.contains_key(&entry.id) {
            return false;
        }
        self.order.push(entry.id.clone());
        self.by_id.insert(entry.id.clone(), entry);
        true
    }

    /// Resolve one id, falling back to the definition search paths.
    ///
    /// ref: DefinitionLoadImage (Definition.cpp:332-364) -- first the resource
    /// map, then each `gDefLoadResPaths` entry whose prefix matches.
    pub fn resolve(&mut self, source: &dyn ImageSource, id: &str) -> Option<&ImageEntry> {
        if !self.by_id.contains_key(id) {
            self.resolve_fallback(source, id);
        }
        self.by_id.get(id)
    }

    fn resolve_fallback(&mut self, source: &dyn ImageSource, id: &str) -> bool {
        for (prefix, dir) in DEF_LOAD_RES_PATHS {
            let Some(stem) = id.strip_prefix(prefix) else {
                continue;
            };
            if stem.is_empty() {
                continue;
            }
            let base = format!("{dir}{stem}");
            if let Some(path) = probe_image_path(source, &base) {
                return self.insert(ImageEntry {
                    id: id.to_string(),
                    path,
                    rows: 1,
                    cols: 1,
                    alpha_only: false,
                    alpha_grid: None,
                });
            }
        }
        false
    }

    /// Look up an id that was already declared or resolved.
    pub fn get(&self, id: &str) -> Option<&ImageEntry> {
        self.by_id.get(id)
    }

    /// Every entry, in declaration order.
    pub fn entries(&self) -> impl Iterator<Item = &ImageEntry> {
        self.order.iter().filter_map(|id| self.by_id.get(id))
    }

    /// How many images the catalog can load.
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Resolve the image a font layer draws with.
    ///
    /// ref: ImageLib::GetImage (1277-1307) -- the shipped fonts have no colour
    /// image at all, only an alpha mask (`data/_BrianneTod16.png`); the C++
    /// falls back to the mask and paints it white, which is what the glyph
    /// colour multiply then tints.
    pub fn resolve_glyph_image(source: &dyn ImageSource, base: &str) -> Option<String> {
        Self::resolve_glyph_image_ex(source, base).map(|(path, _)| path)
    }

    /// The same, also reporting whether the file found is an alpha **mask**.
    ///
    /// A mask has no colour of its own: its gray level *is* the coverage, so the
    /// loader has to promote it into the alpha byte and paint the RGB white
    /// (ImageLib.cpp:1245-1252). A font whose colour sheet exists
    /// (`DwarvenTodcraft24.png`) keeps its own RGBA and must **not** be masked,
    /// or every glyph becomes an opaque block of its blue channel.
    pub fn resolve_glyph_image_ex(source: &dyn ImageSource, base: &str) -> Option<(String, bool)> {
        if let Some(path) = probe_image_path(source, base) {
            return Some((path, false));
        }
        for candidate in alpha_image_candidates(base) {
            if let Some(path) = probe_image_path(source, &candidate) {
                return Some((path, true));
            }
        }
        None
    }

    /// Decode one image and compose its alpha companion, if any.
    ///
    /// ref: ImageLib::GetImage (1254-1311) -- the colour channels come from the
    /// main file and the alpha channel from `<dir>/_<name>` or `<path>_` when
    /// one of them exists. An image that exists only as an alpha mask becomes
    /// white, which is how the bitmap fonts ship (ImageLib.cpp:1297-1307).
    pub fn load_rgba(source: &dyn ImageSource, path: &str) -> Option<(Vec<u8>, (u32, u32))> {
        Self::load_rgba_with(source, path, false)
    }

    /// Decode one image, optionally treating the file itself as the alpha mask.
    pub fn load_rgba_with(
        source: &dyn ImageSource,
        path: &str,
        alpha_only: bool,
    ) -> Option<(Vec<u8>, (u32, u32))> {
        Self::load_rgba_with_grid(source, path, alpha_only, None, 1, 1)
    }

    /// The full decode: alpha mask, then the per-cel `alphagrid` companion.
    ///
    /// `alpha_grid` is the mask that holds one cel's coverage; `rows`/`cols`
    /// say how the sheet tiles it. // ref: ResourceManager::LoadAlphaGridImage
    /// (602-647)
    pub fn load_rgba_with_grid(
        source: &dyn ImageSource,
        path: &str,
        alpha_only: bool,
        alpha_grid: Option<&str>,
        rows: u32,
        cols: u32,
    ) -> Option<(Vec<u8>, (u32, u32))> {
        if alpha_only {
            let (alpha, (width, height)) = source
                .image_bytes(path)
                .and_then(|bytes| decode_rgba(&bytes))?;
            return Some((whiten(alpha), (width, height)));
        }
        let Some((mut rgba, (width, height))) = source
            .image_bytes(path)
            .and_then(|bytes| decode_rgba(&bytes))
        else {
            return Self::load_alpha_only(source, path);
        };
        for candidate in alpha_image_candidates(strip_image_extension(path)) {
            let Some(alpha_path) = probe_image_path(source, &candidate) else {
                continue;
            };
            let Some(alpha_bytes) = source.image_bytes(&alpha_path) else {
                continue;
            };
            let Some((alpha, (aw, ah))) = decode_rgba(&alpha_bytes) else {
                continue;
            };
            if aw != width || ah != height {
                continue;
            }
            // ref: ComposeAlpha -- keep RGB, take the alpha byte
            let (dst_px, _) = rgba.as_chunks_mut::<4>();
            let (src_px, _) = alpha.as_chunks::<4>();
            for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                dst[3] = src[0];
            }
            break;
        }
        if let Some(grid_path) = alpha_grid {
            compose_alpha_grid(source, grid_path, &mut rgba, (width, height), rows, cols);
        }
        Some((rgba, (width, height)))
    }

    /// An image that exists only as an alpha mask becomes opaque white with that
    /// mask's alpha. // ref: ApplyAlphaAsImage (ImageLib.cpp:1305-1306)
    fn load_alpha_only(source: &dyn ImageSource, path: &str) -> Option<(Vec<u8>, (u32, u32))> {
        for candidate in alpha_image_candidates(strip_image_extension(path)) {
            let Some(alpha_path) = probe_image_path(source, &candidate) else {
                continue;
            };
            let Some((alpha, (width, height))) = source
                .image_bytes(&alpha_path)
                .and_then(|bytes| decode_rgba(&bytes))
            else {
                continue;
            };
            return Some((whiten(alpha), (width, height)));
        }
        None
    }

    /// Convenience wrapper for the pak-backed case.
    pub fn load_rgba_from_pak(pak: &PakInterface, path: &str) -> Option<(Vec<u8>, (u32, u32))> {
        Self::load_rgba(pak, path)
    }
}

/// Turn a mask image into "opaque colour + the mask's coverage as alpha".
///
/// // ref: ApplyAlphaAsImage (ImageLib.cpp:1245-1252) --
/// `aBits[i] = theBaseColor | ((aBits[i] & 0xFF) << 24)`. The low byte of the
/// 32-bit ARGB word is the **blue** channel, and that is what the C++ promotes
/// into the alpha byte. Every shipped mask is grayscale (the font sheets are
/// PNG colour type 0 / a grayscale palette), so R=G=B and any channel works --
/// but reading blue keeps the C++'s exact behaviour for a mask that is not.
///
/// This used to paint the RGB white and leave the decoded alpha alone, which
/// made every glyph sheet an opaque white block: `image` decodes an 8-bit gray
/// PNG with alpha 255, so the mask's own coverage was thrown away.
fn whiten(mut rgba: Vec<u8>) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for pixel in pixels.iter_mut() {
        // ref: 1251 -- the base colour is gAlphaComposeColor (0xFFFFFF)
        let coverage = pixel[2];
        pixel[0] = 0xFF;
        pixel[1] = 0xFF;
        pixel[2] = 0xFF;
        pixel[3] = coverage;
    }
    rgba
}

/// Take each cel's alpha from the `alphagrid` companion.
///
/// ref: `ResourceManager::LoadAlphaGridImage` (602-647) -- the sheet and the
/// mask are the same size; the mask holds **one** cel and is tiled over the
/// grid, so cel (i, j) reads the mask at its own local pixel and writes that
/// coverage into the sheet's alpha byte. A size mismatch is a load failure in
/// the C++ (618) and leaves the colour page untouched here.
fn compose_alpha_grid(
    source: &dyn ImageSource,
    grid_path: &str,
    rgba: &mut [u8],
    (width, height): (u32, u32),
    rows: u32,
    cols: u32,
) {
    let Some((alpha, (aw, ah))) = source
        .image_bytes(grid_path)
        .and_then(|bytes| decode_rgba(&bytes))
    else {
        return;
    };
    let rows = rows.max(1);
    let cols = cols.max(1);
    let cel_w = width / cols;
    let cel_h = height / rows;
    if cel_w == 0 || cel_h == 0 || aw != cel_w || ah != cel_h {
        return;
    }
    let (dst_px, _) = rgba.as_chunks_mut::<4>();
    let (src_px, _) = alpha.as_chunks::<4>();
    for row in 0..rows {
        for col in 0..cols {
            for y in 0..cel_h {
                let dst_row = (row * cel_h + y) as usize * width as usize + (col * cel_w) as usize;
                let src_row = y as usize * cel_w as usize;
                for x in 0..cel_w as usize {
                    // ref: 633 -- keep RGB, take the mask's low byte as alpha
                    dst_px[dst_row + x][3] = src_px[src_row + x][0];
                }
            }
        }
    }
}

/// Drop a known image extension, so the alpha probe works on the base name.
///
/// ref: ImageLib::GetImage (1259-1272) -- `anExt` and `aFilename` are split at
/// the last dot before any probe happens.
pub fn strip_image_extension(path: &str) -> &str {
    let slash = path.rfind('/');
    let dot = path.rfind('.');
    match (dot, slash) {
        (Some(d), Some(s)) if d > s => &path[..d],
        (Some(_), None) => &path[..dot.unwrap_or(path.len())],
        _ => path,
    }
}

/// Decode a PNG/JPEG/GIF buffer into RGBA8.
pub fn decode_rgba(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    let image = image::load_from_memory(bytes).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    Some((rgba.into_raw(), (width, height)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pak::PakInterface;
    use crate::resources::parse_resources;

    const MANIFEST: &str = r#"<ResourceManifest>
<Resources id="LoadingImages">
  <SetDefaults path="images" idprefix="IMAGE_" />
  <Image id="TITLESCREEN" path="titlescreen" />
  <Image id="SEEDS" path="seeds" cols="9" />
  <Image id="TOMBSTONES" path="Tombstones" cols="5" rows="4"/>
  <Image id="MISSING" path="not_in_the_pak" />
  <SetDefaults path="reanim" idprefix="IMAGE_REANIM_" />
  <Image id="SUNFLOWER_HEAD" path="SunFlower_head" />
</Resources>
</ResourceManifest>"#;

    /// A source backed by a fixed set of paths; no real bytes needed.
    struct Fake {
        paths: Vec<&'static str>,
    }

    impl ImageSource for Fake {
        fn image_exists(&self, path: &str) -> bool {
            self.paths.iter().any(|p| p.eq_ignore_ascii_case(path))
        }
        fn image_bytes(&self, _path: &str) -> Option<Vec<u8>> {
            None
        }
    }

    fn fake() -> Fake {
        Fake {
            paths: vec![
                "images/titlescreen.jpg",
                "images/seeds.png",
                "images/Tombstones.png",
                "reanim/SunFlower_head.png",
                "reanim/SunFlower_petals.png",
                "particles/sun.png",
            ],
        }
    }

    #[test]
    fn manifest_images_resolve_with_their_grid() {
        let manifest = parse_resources(MANIFEST).unwrap();
        let catalog = ImageCatalog::from_manifest(&fake(), &manifest);

        let title = catalog.get("IMAGE_TITLESCREEN").unwrap();
        assert_eq!(title.path, "images/titlescreen.jpg");
        assert_eq!((title.rows, title.cols), (1, 1));
        assert!(!title.is_grid());

        let seeds = catalog.get("IMAGE_SEEDS").unwrap();
        assert_eq!(seeds.cols, 9);
        assert!(seeds.is_grid());

        let tombs = catalog.get("IMAGE_TOMBSTONES").unwrap();
        assert_eq!((tombs.rows, tombs.cols), (4, 5));

        // a declared id whose file is absent is dropped, not fatal
        assert!(catalog.get("IMAGE_MISSING").is_none());
        assert_eq!(catalog.len(), 4);
    }

    #[test]
    fn undeclared_reanim_ids_resolve_through_the_definition_paths() {
        let manifest = parse_resources(MANIFEST).unwrap();
        let mut catalog = ImageCatalog::from_manifest(&fake(), &manifest);

        // already declared by the manifest
        assert!(catalog
            .resolve(&fake(), "IMAGE_REANIM_SUNFLOWER_HEAD")
            .is_some());
        // declared nowhere: the reanim/ fallback finds it
        let petals = catalog
            .resolve(&fake(), "IMAGE_REANIM_SUNFLOWER_PETALS")
            .expect("fallback");
        // the pak is case-insensitive, so the probed spelling is what the
        // manifest wrote, not what the archive stores
        assert!(petals
            .path
            .eq_ignore_ascii_case("reanim/SunFlower_petals.png"));
        assert_eq!((petals.rows, petals.cols), (1, 1), "fallbacks are one cel");

        // the particles/ fallback only applies to the plain IMAGE_ prefix
        let sun = catalog.resolve(&fake(), "IMAGE_SUN").expect("particles");
        assert!(sun.path.eq_ignore_ascii_case("particles/sun.png"));

        assert!(catalog.resolve(&fake(), "IMAGE_NOWHERE").is_none());
    }

    #[test]
    fn entries_keep_the_declaration_order() {
        let manifest = parse_resources(MANIFEST).unwrap();
        let catalog = ImageCatalog::from_manifest(&fake(), &manifest);
        let ids: Vec<&str> = catalog.entries().map(|e| e.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "IMAGE_TITLESCREEN",
                "IMAGE_SEEDS",
                "IMAGE_TOMBSTONES",
                "IMAGE_REANIM_SUNFLOWER_HEAD",
            ]
        );
    }

    #[test]
    fn a_real_pak_resolves_the_shipped_manifest() {
        // skipped when the user has no main.pak next to the crate
        let candidates = ["main.pak", "../../main.pak", "../../../main.pak"];
        let Some(pak) = candidates
            .iter()
            .map(std::path::Path::new)
            .find(|p| p.is_file())
        else {
            return;
        };
        let mut pi = PakInterface::new();
        pi.add_pak_file(pak).unwrap();
        let bytes = pi.read("properties/resources.xml").unwrap();
        let manifest = crate::resources::load_resources_from_bytes(&bytes).unwrap();
        let catalog = ImageCatalog::from_manifest(&pi, &manifest);

        // the shipped manifest declares well over a thousand images; the ones
        // this port draws today must all be present.
        assert!(catalog.len() > 500, "resolved {} images", catalog.len());
        for id in [
            "IMAGE_TITLESCREEN",
            "IMAGE_PVZ_LOGO",
            "IMAGE_LOADBAR_DIRT",
            "IMAGE_LOADBAR_GRASS",
            "IMAGE_POPCAP_LOGO",
            "IMAGE_BACKGROUND1",
            "IMAGE_BACKGROUND1UNSODDED",
            "IMAGE_SEEDS",
            "IMAGE_SOD1ROW",
        ] {
            assert!(catalog.get(id).is_some(), "{id} did not resolve");
        }
        // a multi-cel sheet keeps its grid
        assert_eq!(catalog.get("IMAGE_SEEDS").unwrap().cols, 9);
        let tombs = catalog.get("IMAGE_TOMBSTONES").unwrap();
        assert_eq!((tombs.rows, tombs.cols), (4, 5));

        // and the bytes really decode
        let title = &catalog.get("IMAGE_TITLESCREEN").unwrap().path;
        let (rgba, (w, h)) = ImageCatalog::load_rgba(&pi, title).expect("decode");
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert_eq!((w, h), (800, 600));
    }
}
