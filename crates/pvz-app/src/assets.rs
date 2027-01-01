//! The runtime asset store: pak + resources.xml + decoded textures.
//!
//! The C++ registers every `<Image>` in `properties/resources.xml` at parse
//! time and decodes lazily per resource group (ResourceManager::StartLoadResources
//! / LoadNextResource). This port keeps the same split:
//!
//! * [`AssetStore::new`] parses the manifest and registers **every** image the
//!   manifest declares -- with its `rows`/`cols` grid -- plus the bitmap fonts,
//!   so a draw command can be turned into a sprite index without touching the
//!   archive;
//! * [`AssetStore::texture`] decodes one image on first use and caches the
//!   RGBA bytes, which is what the renderer uploads.
//!
//! Nothing here knows about wgpu: the store hands out sprite metadata and pixel
//! data, and the app decides when to upload.

use std::collections::HashMap;
use std::path::Path;

use pvz_asset::catalog::ImageCatalog;
use pvz_asset::font::{load_font_from_bytes, ImageFontDef};
use pvz_asset::{ImageSource, PakInterface, ResourceManifest};
use pvz_render::Sprite;

/// Audio extensions probed for an extension-less manifest sound path, in order.
/// // ref: LawnApp's sound loader -- the shipped PvZ sounds are OGG; the rest
/// are listed so a modded pak with WAV/MP3 still plays.
const SOUND_EXTENSIONS: [&str; 6] = [".ogg", ".wav", ".mp3", ".flac", ".au", ".mo3"];

/// One decoded texture: RGBA8 plus its pixel size.
#[derive(Debug, Clone)]
pub struct Texture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The almanac showcase's off-board pogo clock.
///
/// // ref: AlmanacDialog::Update (Zombie.cpp:4363-4366) -- the C++ almanac
/// keeps a real `Zombie` and calls `Zombie::Update` every tick. Off the board
/// its `UpdateZombiePogo` still runs: the phase counter ticks down
/// (4340-4343), the altitude curve is evaluated (1448) and the `anim_pogo`
/// take is rewound at phase counter 7 (1451-1456). The port draws the
/// showcase from a reanimation instance instead of a logic zombie, so this
/// carries the same clock for the selected pogo showcase.
#[derive(Debug, Clone, Copy)]
pub struct AlmanacPogo {
    /// ref: Zombie::mPhaseCounter -- 80 at the start of each bounce
    pub phase_counter: i32,
    /// ref: Zombie::mAltitude -- the current height above the showcase ground
    pub altitude: f32,
}

/// True for the named reanimation instances the board's own update owns.
///
/// The port keys every per-entity instance with a tag in front of a definition
/// path (`path#zombie:{id}`, `path#charred:{id}`, ...). While the pause menu
/// freezes the board (Board.cpp:5712-5718) these are the instances that must
/// stop; the selector's clouds, the title's sprouts and the almanac showcase
/// carry other tags and keep animating.
fn is_board_owned_instance(key: &str) -> bool {
    const PREFIXES: [&str; 8] = [
        "zombie:",
        "plant:",
        "mower:",
        "projectile:",
        "body:",
        "charred:",
        "splash:",
        "effect:",
    ];
    let Some((_, tag)) = key.split_once('#') else {
        return false;
    };
    PREFIXES.iter().any(|prefix| tag.starts_with(prefix))
}

/// The images, fonts and textures the app draws with.
pub struct AssetStore {
    pak: Option<PakInterface>,
    /// the read-only resource folder (where `main.pak` and `properties/` live);
    /// a few manifest images only exist on disk
    /// // ref: ImageLib::CheckSinglePath -- pak first, then the resource folder
    res_dir: Option<std::path::PathBuf>,
    /// every image the manifest declared, resolved to a real file
    catalog: ImageCatalog,
    /// the sprite table handed to pvz-render; one entry per registered image
    sprites: Vec<Sprite>,
    /// image id -> index into `sprites`
    sprite_index: HashMap<String, u32>,
    /// decoded textures, keyed by sprite index
    textures: HashMap<u32, Texture>,
    /// parsed bitmap fonts, keyed by resource id (e.g. `FONT_BRIANNETOD16`)
    fonts: HashMap<String, ImageFontDef>,
    /// the id -> dimensions table the UI canvas measures with
    sizes: HashMap<String, (u32, u32)>,
    /// sprite index -> the image only exists as an alpha mask (paint it white)
    alpha_only: HashMap<u32, bool>,
    /// sprite index -> the resolved `alphagrid` mask path and the sheet grid
    /// // ref: ImageRes::mAlphaGridImage
    alpha_grid: HashMap<u32, (String, u32, u32)>,
    /// font glyph image id -> pak path
    font_images: HashMap<String, String>,
    /// parsed reanimations, keyed by their pak path
    reanims: HashMap<String, pvz_reanim::Reanimation>,
    /// the parsed definitions, shared by every instance spawned from a path
    reanim_defs: HashMap<String, pvz_asset::reanim::ReanimDefinition>,
    /// named reanimation instances (clouds / leaves / flowers): the C++ spawns
    /// several live reanimations from one definition
    /// // ref: GameSelector::GameSelector 305-336
    reanim_instances: HashMap<String, pvz_reanim::Reanimation>,
    /// the selected almanac showcase's pogo bounce clock (None unless a pogo
    /// is the showcase)
    almanac_pogo: Option<AlmanacPogo>,
    /// the `[KEY]` -> text table every screen draws through
    /// // ref: LawnApp.cpp:1640 `PvzpStringListLoad("Properties/LawnStrings.txt")`
    strings: pvz_asset::StringTable,
    /// sound resource id (`SOUND_*`) -> the pak path with a real extension
    sound_paths: HashMap<String, String>,
}

impl AssetStore {
    /// An empty store: no pak, no manifest. The app still runs (it just draws
    /// the clear colour), which keeps `--help` and the headless tests honest.
    pub fn empty() -> Self {
        Self {
            pak: None,
            res_dir: None,
            catalog: ImageCatalog::new(),
            sprites: Vec::new(),
            sprite_index: HashMap::new(),
            textures: HashMap::new(),
            fonts: HashMap::new(),
            sizes: HashMap::new(),
            alpha_only: HashMap::new(),
            alpha_grid: HashMap::new(),
            font_images: HashMap::new(),
            reanims: HashMap::new(),
            reanim_defs: HashMap::new(),
            reanim_instances: HashMap::new(),
            almanac_pogo: None,
            strings: pvz_asset::StringTable::new(),
            sound_paths: HashMap::new(),
        }
    }

    /// Open the pak and register everything the manifest declares.
    ///
    /// ref: LawnApp::LawnApp (1177-1183) -- `ParseResourcesFile` then the `Init`
    /// group. The port registers all groups up front because the sprite table is
    /// cheap (metadata only) and the pixels still load on demand.
    pub fn open(pak_path: Option<&Path>) -> Self {
        Self::open_with_dir(pak_path, None)
    }

    /// Open the pak and also look for images in `res_dir`.
    ///
    /// ref: ImageLib::CheckSinglePath (1152-1194) -- the C++ consults the pak and
    /// then the resource folder. A few manifest resources are disk-only (the
    /// partner logo is `properties/partner_logo.jpg`), so both spellings have to
    /// work or those screens stay blank.
    pub fn open_with_dir(pak_path: Option<&Path>, res_dir: Option<&Path>) -> Self {
        let mut store = Self::empty();
        store.res_dir = res_dir.map(Path::to_path_buf);
        let Some(path) = pak_path else {
            return store;
        };
        let mut pak = PakInterface::new();
        if let Err(err) = pak.add_pak_file(path) {
            tracing::warn!(%err, pak = %path.display(), "could not open the pak");
            return store;
        }

        // ref: ParseResourcesFile("properties/resources.xml")
        let manifest = pak
            .read("properties/resources.xml")
            .and_then(|bytes| pvz_asset::resources::load_resources_from_bytes(&bytes).ok());

        // the pak has to be installed before registering: `source()` reads
        // through `self.pak`, so registering first would see an empty store
        store.pak = Some(pak);
        let Some(manifest) = manifest else {
            tracing::warn!("no properties/resources.xml in the pak; no images registered");
            return store;
        };
        store.register_manifest(&manifest);
        store.register_fonts(&manifest);
        store.register_sounds(&manifest);
        store.load_strings();
        store
    }

    /// Load `properties/LawnStrings.txt`.
    ///
    /// // ref: LawnApp.cpp:1640 -- the C++ loads the string list before the
    /// localized properties, so a properties file can override a string.
    fn load_strings(&mut self) {
        let source = pvz_asset::ResourceSource {
            pak: self.pak.as_ref(),
            dir: self.res_dir.as_deref(),
        };
        let Some(bytes) = source.image_bytes("properties/LawnStrings.txt") else {
            tracing::warn!("no properties/LawnStrings.txt; screen text stays as keys");
            return;
        };
        // ref: SexyAppBase::ReadUTF8StringFromFile (1486-1492) -- the C++
        // decodes through Buffer::ToUTF8String, so a UTF-16LE Chinese table
        // (with BOM) becomes UTF-8 instead of NUL-laden mojibake. Without this
        // every key lookup misses and the whole UI draws no text.
        let Some(text) = pvz_asset::decode_text(&bytes) else {
            tracing::warn!("properties/LawnStrings.txt has an invalid text encoding");
            return;
        };
        if !self.strings.load_file(&text) {
            tracing::warn!("properties/LawnStrings.txt did not parse cleanly");
        }
        tracing::info!(strings = self.strings.len(), "string table loaded");
    }

    /// The localization table. // ref: `PvzpStringTranslate`
    pub fn strings(&self) -> &pvz_asset::StringTable {
        &self.strings
    }

    /// The pak, for callers that need to read non-image files (the particle
    /// definitions, which are XML rather than sprites).
    pub fn pak(&self) -> Option<&PakInterface> {
        self.pak.as_ref()
    }

    /// The pak-plus-folder image source.
    fn source(&self) -> pvz_asset::ResourceSource<'_> {
        pvz_asset::ResourceSource {
            pak: self.pak.as_ref(),
            dir: self.res_dir.as_deref(),
        }
    }

    /// Register every declared `<Sound>` and resolve it to a real file.
    ///
    /// // ref: ResourceManager::ParseSoundResource -- the manifest gives an
    /// extension-less path (`sounds/awooga`); the pak stores the OGG with its
    /// extension (`SOUNDS/AWOOGA.OGG`), so the extension is probed like the
    /// image loader does.
    fn register_sounds(&mut self, manifest: &ResourceManifest) {
        let mut resolved = 0usize;
        for def in &manifest.defs {
            if def.kind != pvz_asset::ResourceKind::Sound || def.path.is_empty() {
                continue;
            }
            if let Some(path) = self.resolve_sound_path(&def.path) {
                self.sound_paths.insert(def.id.clone(), path);
                resolved += 1;
            }
        }
        tracing::info!(
            sound_paths = self.sound_paths.len(),
            resolved,
            "sound catalog registered"
        );
    }

    /// First existing extension for an extension-less sound path.
    fn resolve_sound_path(&self, base: &str) -> Option<String> {
        let source = self.source();
        for ext in SOUND_EXTENSIONS {
            let candidate = format!("{base}{ext}");
            if source.image_exists(&candidate) {
                return Some(candidate);
            }
        }
        None
    }

    /// The encoded sound bank (`SOUND_*` id -> file bytes) the audio backend
    /// loads from. Sounds the pak does not carry are simply absent.
    pub fn sound_bank(&self) -> HashMap<String, Vec<u8>> {
        let source = self.source();
        let mut out = HashMap::with_capacity(self.sound_paths.len());
        for (id, path) in &self.sound_paths {
            if let Some(bytes) = source.image_bytes(path) {
                // the gameplay ids are upper-case; normalise so variation
                // ids declared from a lower-case filename still resolve
                out.insert(id.to_ascii_uppercase(), bytes);
            }
        }
        // The looping level music (MO3) is not a SOUND_* resource; the C++
        // music layer loads it directly from the pak. Surface it here so the
        // tracker player (pvz-app audio) can start it from the sound bank.
        for (key, name) in [
            ("MAIN_MUSIC", "mainmusic"),
            ("MAINMUSIC_HIHATS", "mainmusic_hihats"),
        ] {
            if let Some(path) = self.resolve_sound_path(&format!("sounds/{name}")) {
                if let Some(bytes) = source.image_bytes(&path) {
                    out.insert(key.to_string(), bytes);
                }
            }
        }
        out
    }

    /// Register every declared image, keeping its `rows`/`cols`.
    fn register_manifest(&mut self, manifest: &ResourceManifest) {
        self.catalog = ImageCatalog::from_manifest(&self.source(), manifest);
        let entries: Vec<_> = self
            .catalog
            .entries()
            .map(|e| {
                (
                    e.id.clone(),
                    e.rows,
                    e.cols,
                    e.alpha_only,
                    e.alpha_grid.clone(),
                )
            })
            .collect();
        for (id, rows, cols, alpha_only, alpha_grid) in entries {
            if let Some(index) = self.register_sprite(&id, rows, cols) {
                self.alpha_only.insert(index, alpha_only);
                if let Some(grid) = alpha_grid {
                    self.alpha_grid.insert(index, (grid, rows, cols));
                }
            }
        }
        tracing::info!(
            declared = manifest.defs.len(),
            registered = self.sprites.len(),
            "image catalog registered"
        );
    }

    /// Register one image id and return its sprite index.
    ///
    /// The pixel size is not known until the image is decoded, so the sprite
    /// starts at zero and is filled in by [`AssetStore::ensure_decoded`]. A
    /// draw of a not-yet-decoded image therefore has no quad, which is exactly
    /// the "first frames have holes" behaviour the render list documents.
    fn register_sprite(&mut self, id: &str, rows: u32, cols: u32) -> Option<u32> {
        if let Some(index) = self.sprite_index.get(id) {
            return Some(*index);
        }
        let index = self.sprites.len() as u32;
        self.sprites
            .push(Sprite::new(id, 0, 0).with_grid(rows, cols));
        self.sprite_index.insert(id.to_string(), index);
        Some(index)
    }

    /// Parse every `<Font>` and register the image its layer draws with.
    ///
    /// ref: ImageFont.cpp:570-602 -- `LayerSetImage Main 'HouseofTerror28'`
    /// resolves against the font file's own directory, so `data/Foo.txt` with
    /// image `Foo` means `data/Foo.png`.
    fn register_fonts(&mut self, manifest: &ResourceManifest) {
        let defs: Vec<(String, String)> = manifest
            .defs
            .iter()
            .filter(|d| d.kind == pvz_asset::ResourceKind::Font)
            .map(|d| (d.id.clone(), d.path.clone()))
            .collect();
        for (id, path) in defs {
            let source = self.source();
            let Some(bytes) = source.image_bytes(&path) else {
                continue;
            };
            let Ok(mut font) = load_font_from_bytes(&bytes) else {
                tracing::warn!(font = %id, "font did not parse");
                continue;
            };
            // resolve each layer's image next to the font file
            let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            for layer in &mut font.layers {
                if layer.image.is_empty() {
                    continue;
                }
                let base = if dir.is_empty() {
                    layer.image.clone()
                } else {
                    format!("{dir}/{}", layer.image)
                };
                let Some((resolved, is_mask)) =
                    ImageCatalog::resolve_glyph_image_ex(&self.source(), &base)
                else {
                    continue;
                };
                // the glyph image gets its own id so the sprite table can hold
                // it without colliding with a manifest image of the same name
                let image_id = format!("FONTIMAGE:{id}:{}", layer.image);
                let index = self.sprites.len() as u32;
                self.sprites.push(Sprite::new(&image_id, 0, 0));
                self.sprite_index.insert(image_id.clone(), index);
                self.font_images.insert(image_id.clone(), resolved);
                // A glyph sheet that exists only as an alpha mask carries no
                // colour: its gray level is the coverage and the visible colour
                // comes from the `DrawString` colour. Without this the glyphs
                // draw as opaque blocks (alpha 255 everywhere, RGB black).
                // A font with a real colour sheet (DwarvenTodcraft24.png) keeps
                // its own RGBA. // ref: ImageLib::GetImage 1297-1307
                if is_mask {
                    self.alpha_only.insert(index, true);
                }
                layer.image = image_id;
            }
            self.fonts.insert(id, font);
        }
        tracing::info!(fonts = self.fonts.len(), "bitmap fonts registered");
    }

    /// The sprite table the renderer resolves draw commands against.
    pub fn sprites(&self) -> &[Sprite] {
        &self.sprites
    }

    /// The title screen's loader art: the images the `LoaderBar` group declares.
    ///
    /// ref: LawnApp.cpp:1637-1651 -- `LoadingThreadProc` loads the `LoaderBar`
    /// group first and only then sets `mLoaderScreenIsLoaded`, which is what
    /// unlocks the title screen's own drawing. The port has every image
    /// registered up front, so the equivalent signal is "the loader art decoded".
    pub fn load_loader_bar(&mut self) -> bool {
        const LOADER_BAR: [&str; 7] = [
            pvz_ui::title::IMAGE_TITLESCREEN,
            pvz_ui::title::IMAGE_PVZ_LOGO,
            pvz_ui::title::IMAGE_POPCAP_LOGO,
            pvz_ui::title::IMAGE_PARTNER_LOGO,
            pvz_ui::title::IMAGE_LOADBAR_DIRT,
            pvz_ui::title::IMAGE_LOADBAR_GRASS,
            pvz_ui::title::IMAGE_REANIM_SODROLLCAP,
        ];
        let mut all = true;
        for id in LOADER_BAR {
            if self.ensure_resolved(id).is_none() {
                all = false;
            }
        }
        all
    }

    /// Image id -> sprite index.
    pub fn sprite_of(&self, id: &str) -> Option<u32> {
        self.sprite_index.get(id).copied()
    }

    /// The pak path behind an id (manifest image or font glyph image).
    fn path_of(&self, id: &str) -> Option<String> {
        if let Some(path) = self.font_images.get(id) {
            return Some(path.clone());
        }
        self.catalog.get(id).map(|entry| entry.path.clone())
    }

    /// Decode one image on first use. Returns the sprite index when the image is
    /// available, so callers can upload it.
    ///
    /// ref: ResourceManager::LoadNextResource -- the pixels load the first time a
    /// resource is needed, not at parse time.
    pub fn ensure_decoded(&mut self, id: &str) -> Option<u32> {
        let index = self.sprite_of(id)?;
        if self.textures.contains_key(&index) {
            return Some(index);
        }
        let path = self.path_of(id)?;
        let alpha_only = self.alpha_only.get(&index).copied().unwrap_or(false);
        // ref: 306-308 + 602-647 -- a grid resource's colour file is a flat
        // black page; its alpha only exists in the `alphagrid` companion
        let grid = self.alpha_grid.get(&index).cloned();
        let (grid_path, rows, cols) = match grid {
            Some((grid, rows, cols)) => (Some(grid), rows, cols),
            None => (None, 1, 1),
        };
        // the source is pak-plus-folder: a manifest image may live on disk only
        let (rgba, (width, height)) = ImageCatalog::load_rgba_with_grid(
            &self.source(),
            &path,
            alpha_only,
            grid_path.as_deref(),
            rows,
            cols,
        )?;
        self.sprites[index as usize].width = width;
        self.sprites[index as usize].height = height;
        self.sizes.insert(id.to_string(), (width, height));
        self.textures.insert(
            index,
            Texture {
                rgba,
                width,
                height,
            },
        );
        Some(index)
    }

    /// Resolve an id through the definition search paths, then decode it.
    ///
    /// This is the path a reanimation's `IMAGE_REANIM_*` name takes when the
    /// manifest never declared it (ref: Definition.cpp:332-364).
    pub fn ensure_resolved(&mut self, id: &str) -> Option<u32> {
        if self.sprite_index.contains_key(id) {
            return self.ensure_decoded(id);
        }
        // the source borrows self, so build it from raw fields to keep the
        // catalog's &mut borrow independent
        let source = pvz_asset::ResourceSource {
            pak: self.pak.as_ref(),
            dir: self.res_dir.as_deref(),
        };
        let (rows, cols) = {
            let entry = self.catalog.resolve(&source, id)?;
            (entry.rows, entry.cols)
        };
        self.register_sprite(id, rows, cols);
        self.ensure_decoded(id)
    }

    /// Install or replace a runtime-generated texture under `id`.
    ///
    /// The pool caustic layer is a 128x64 texture rebuilt every drawn frame
    /// (ref: PoolEffect::mCausticImage, PoolEffect.cpp:45-53). It is not a
    /// manifest resource, so it gets its own stable sprite index the first
    /// time it is installed; the sprite keeps `repeat` set so UVs past 1.0
    /// tile like the C++ `RenderImageFlag_Repeat` texture.
    pub fn set_dynamic_texture(
        &mut self,
        id: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> u32 {
        let index = match self.sprite_index.get(id) {
            Some(index) => *index,
            None => {
                let index = self.sprites.len() as u32;
                self.sprites
                    .push(Sprite::new(id, width, height).with_repeat(true));
                self.sprite_index.insert(id.to_string(), index);
                index
            }
        };
        let sprite = &mut self.sprites[index as usize];
        sprite.width = width;
        sprite.height = height;
        sprite.repeat = true;
        self.sizes.insert(id.to_string(), (width, height));
        self.textures.insert(
            index,
            Texture {
                rgba: rgba.to_vec(),
                width,
                height,
            },
        );
        index
    }

    /// The decoded texture for a sprite index.
    pub fn texture(&self, sprite: u32) -> Option<&Texture> {
        self.textures.get(&sprite)
    }

    /// The parsed bitmap font behind a `FONT_*` id.
    pub fn font(&self, id: &str) -> Option<&ImageFontDef> {
        self.fonts.get(id)
    }

    /// The measured size of an image, for the UI's centring math.
    pub fn size_of(&self, id: &str) -> Option<(u32, u32)> {
        if let Some(size) = self.sizes.get(id) {
            return Some(*size);
        }
        // a registered but not-yet-decoded sprite has no size
        self.sprites
            .get(self.sprite_of(id)? as usize)
            .filter(|s| s.width > 0 && s.height > 0)
            .map(|s| (s.width, s.height))
    }

    /// Decode every glyph image a font draws with.
    ///
    /// ref: ImageFont.cpp:583 -- `LayerSetImage` loads the layer image through
    /// `GetSharedImage`, so the glyph atlas is a texture like any other.
    pub fn ensure_font_decoded(&mut self, font_id: &str) -> bool {
        let Some(font) = self.fonts.get(font_id) else {
            return false;
        };
        let images: Vec<String> = font
            .layers
            .iter()
            .map(|layer| layer.image.clone())
            .filter(|image| !image.is_empty())
            .collect();
        let mut any = false;
        for image in images {
            if self.ensure_decoded(&image).is_some() {
                any = true;
            }
        }
        any
    }

    /// Advance the selector's backdrop by one logic tick.
    ///
    /// ref: GameSelector::Update 898 -- the backdrop reanimation advances
    /// every tick (the slide-in animation + the held doors).
    ///
    /// This deliberately does **not** load the backdrop: `reanim_mut` loads on
    /// first use and starts `anim_idle`, which draws no background at all --
    /// the selector would lose its sky, hills and lawn. The draw path owns
    /// the choice of animation (`anim_open`); the tick only advances what is
    /// already playing. Loading here would also make the result depend on
    /// whether a tick happened to land before the first draw.
    pub fn advance_selector_backdrop(&mut self, path: &str) {
        if let Some(reanim) = self.reanims.get_mut(path) {
            reanim.update();
        }
    }

    /// Load (or fetch) a reanimation by pak path.
    ///
    /// ref: DefinitionLoadXML -- a reanimation is parsed once and then shared.
    /// Its image ids are resolved through the definition search paths when the
    /// animation is first asked for, so the caller does not have to know them.
    pub fn reanim_mut(&mut self, path: &str) -> Option<&mut pvz_reanim::Reanimation> {
        // an already-loaded reanimation keeps whatever animation it is playing;
        // only a first load has to pick a default
        if self.reanims.contains_key(path) {
            return self.reanims.get_mut(path);
        }
        self.reanim_mut_with(path, "anim_idle", pvz_reanim::ReanimLoopType::Loop, 12.0)
    }

    /// Load (or fetch) a **named instance** of a reanimation definition, so
    /// several live copies (the six selector clouds, the leaves, the flowers)
    /// can play different animations at once. The first call seeds the shared
    /// definition through [`Self::reanim_mut_with`]; later calls clone it.
    pub fn reanim_instance(
        &mut self,
        path: &str,
        tag: &str,
        anim: &str,
        loop_type: pvz_reanim::ReanimLoopType,
        rate: f32,
    ) -> Option<&mut pvz_reanim::Reanimation> {
        let key = format!("{}#{}", path, tag);
        if !self.reanim_instances.contains_key(&key) {
            // Build the instance from the shared *definition*, never from the
            // live backdrop: the C++ spawns a fresh `Reanimation` per cloud /
            // leaf / flower, and cloning the backdrop would drag its current
            // animation along (the port used to reset the selector's
            // `anim_open` to a cloud animation that way).
            let def = match self.reanim_defs.get(path) {
                Some(def) => def.clone(),
                None => {
                    let bytes = self.pak.as_ref()?.read(path)?;
                    let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
                    self.reanim_defs.insert(path.to_string(), def.clone());
                    def
                }
            };
            let mut inst = pvz_reanim::Reanimation::new(def);
            inst.play_reanim(anim, loop_type, 0, rate);
            // register the instance's image ids so the sprite table resolves them
            let ids: Vec<String> = inst
                .definition
                .tracks
                .iter()
                .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
                .collect();
            for id in ids {
                let _ = self.ensure_resolved(&id);
            }
            self.reanim_instances.insert(key.clone(), inst);
        }
        self.reanim_instances.get_mut(&key)
    }

    /// Create (or fetch) a named reanimation that plays its **whole
    /// definition**, without a `PlayReanim` layer span.
    ///
    /// // ref: `mApp->AddReanimation(..., REANIM_FIRE_PEA)`
    /// (Projectile.cpp:1208) -- the fire pea is never started through
    /// `PlayReanim`; it loops the full definition at the anim rate set right
    /// after (1217). The default frame span of [`pvz_reanim::Reanimation::new`]
    /// is the whole definition, so this only seeds the instance and its rate.
    pub fn whole_reanim_instance(
        &mut self,
        path: &str,
        tag: &str,
        rate: f32,
    ) -> Option<&mut pvz_reanim::Reanimation> {
        let key = format!("{}#{}", path, tag);
        if !self.reanim_instances.contains_key(&key) {
            let def = match self.reanim_defs.get(path) {
                Some(def) => def.clone(),
                None => {
                    let bytes = self.pak.as_ref()?.read(path)?;
                    let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
                    self.reanim_defs.insert(path.to_string(), def.clone());
                    def
                }
            };
            let mut inst = pvz_reanim::Reanimation::new(def);
            inst.anim_rate = rate;
            let ids: Vec<String> = inst
                .definition
                .tracks
                .iter()
                .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
                .collect();
            for id in ids {
                let _ = self.ensure_resolved(&id);
            }
            self.reanim_instances.insert(key.clone(), inst);
        }
        self.reanim_instances.get_mut(&key)
    }

    /// Spawn the selector's zombie-hand reanimation, from the ground up.
    ///
    /// // ref: `GameSelector::ClickedAdventure` (GameSelector.cpp:1162-1168) --
    /// *every* press adds a fresh `Reanimation` and stores its id. Reusing the
    /// instance left the hand holding its last frame, so the second visit to the
    /// selector showed it already raised with no rise animation. The port keeps
    /// one slot per tag, so the slot is rebuilt instead of skipped.
    pub fn spawn_zombie_hand(&mut self) {
        let path = "reanim/Zombie_hand.reanim";
        const TAG: &str = "zombie_hand";
        let key = format!("{}#{}", path, TAG);
        let def = match self.reanim_defs.get(path) {
            Some(def) => def.clone(),
            None => {
                let bytes = match self.pak.as_ref().and_then(|pak| pak.read(path)) {
                    Some(bytes) => bytes,
                    None => return,
                };
                let def = match pvz_asset::reanim::load_reanim_from_bytes(&bytes) {
                    Ok(def) => def,
                    Err(_) => return,
                };
                self.reanim_defs.insert(path.to_string(), def.clone());
                def
            }
        };
        let mut inst = pvz_reanim::Reanimation::new(def);
        inst.loop_type = pvz_reanim::ReanimLoopType::PlayOnceAndHold;
        for (i, track) in inst.definition.tracks.iter().enumerate() {
            if track.name.len() >= 4 && track.name[..4].eq_ignore_ascii_case("rock") {
                if let Some(ti) = inst.track_instances.get_mut(i) {
                    ti.ignore_clip_rect = true;
                }
            }
        }
        let ids: Vec<String> = inst
            .definition
            .tracks
            .iter()
            .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
            .collect();
        for id in ids {
            let _ = self.ensure_resolved(&id);
        }
        self.reanim_instances.insert(key, inst);
    }
    /// Advance every named instance by one logic tick.
    ///
    /// `board_paused` mirrors `Board::mPaused` (Board.cpp:5712-5718): while
    /// the pause menu holds the board, the instances the board owns (the
    /// per-entity body / head layers, projectiles, mowers and the one-shot
    /// effect reanimations) stop advancing; the menu's own and the selector's
    /// instances keep playing.
    pub fn update_reanim_instances(&mut self, board_paused: bool) {
        for (key, inst) in self.reanim_instances.iter_mut() {
            if board_paused && is_board_owned_instance(key) {
                continue;
            }
            inst.update();
        }
        self.tick_almanac_pogo();
    }

    /// Start the almanac showcase's pogo bounce clock.
    ///
    /// Called while the selected showcase zombie is a pogo; the C++ creates a
    /// fresh `Zombie` on SetupZombie, so the clock restarts from the first
    /// bounce (`phase_counter = 80`, `altitude = 9`).
    pub fn ensure_almanac_pogo_showcase(&mut self) {
        if self.almanac_pogo.is_none() {
            self.almanac_pogo = Some(AlmanacPogo {
                phase_counter: pvz_core::gameplay::POGO_BOUNCE_TIME,
                altitude: 9.0,
            });
        }
    }

    /// The current almanac showcase pogo altitude (0 when not showing one).
    pub fn almanac_pogo_altitude(&self) -> f32 {
        self.almanac_pogo.map(|pogo| pogo.altitude).unwrap_or(0.0)
    }

    /// ref: Zombie::Update (Zombie.cpp:4340-4343, 4363-4366) +
    /// UpdateZombiePogo (1430-1520) -- advance the off-board showcase pogo.
    ///
    /// A UI-wave zombie is never on the board, so the C++ skips UpdatePlaying
    /// but still runs the pogo branch: the phase counter drops, the bounce
    /// altitude follows the 40 px bounce curve, the bounce take is rewound at
    /// phase counter 7 and, with no plant to vault (FindPlantTarget is guarded
    /// by IsOnBoard), the counter restarts at 80 when it reaches zero.
    fn tick_almanac_pogo(&mut self) {
        let Some(state) = self.almanac_pogo.as_mut() else {
            return;
        };
        // ref: 4340-4343 -- the phase counter ticks while not immobilized
        if state.phase_counter > 0 {
            state.phase_counter -= 1;
        }
        // ref: 1436-1448 -- PHASE_POGO_BOUNCING's aHeight is 40 -> 9..49
        state.altitude = pvz_core::curve::animate_curve_f32(
            pvz_core::gameplay::POGO_BOUNCE_TIME,
            0,
            state.phase_counter,
            9.0,
            49.0,
            pvz_core::enums::PvzpCurves::CurveBounceSlowMiddle,
        );
        // ref: 1451-1456 -- the C++ rewinds the bounce take at counter 7
        let rewind = state.phase_counter == 7;
        // ref: 1499-1506 -- no target off-board: bounce in place, counter = 80
        if state.phase_counter == 0 {
            state.phase_counter = pvz_core::gameplay::POGO_BOUNCE_TIME;
        }
        if rewind {
            if let Some((_, reanim)) = self
                .reanim_instances
                .iter_mut()
                .find(|(key, _)| key.ends_with("#almanac_zombie:18"))
            {
                reanim.anim_time = 0.0;
            }
        }
    }

    /// Drop the almanac's named showcase reanimation instances so the next
    /// draw rebuilds them from the current page/selection.
    ///
    /// // ref: AlmanacDialog::SetPage/SetupPlant/SetupZombie -- the C++ kills
    /// the old Plant/Zombie and creates a fresh one, which restarts its
    /// reanimation. The port keys instances `#almanac_plant:{i}` /
    /// `#almanac_zombie:{type}` and rebuilds them here.
    pub fn clear_almanac_reanims(&mut self) {
        let keys: Vec<String> = self
            .reanim_instances
            .keys()
            .filter(|k| k.contains("#almanac_"))
            .cloned()
            .collect();
        for key in keys {
            self.reanim_instances.remove(&key);
        }
        // SetPage/SetupZombie rebuild the showcase Zombie (and restart its
        // pogo bounce clock) in the C++
        self.almanac_pogo = None;
    }

    /// The keys of every instance of one definition path.
    pub fn reanim_instance_keys(&self, path: &str) -> Vec<String> {
        let prefix = format!("{}#", path);
        self.reanim_instances
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect()
    }

    /// One named instance by its full key.
    pub fn reanim_instance_by_key(&mut self, key: &str) -> Option<&mut pvz_reanim::Reanimation> {
        self.reanim_instances.get_mut(key)
    }

    /// Set the selected instances' overlay matrices (the attach offset), then
    /// return their draw commands for one frame.
    ///
    /// `overlay_for` receives the instance's tag (the part after `path#`),
    /// so the caller can give the leaf its track offset while the clouds stay
    /// in screen space.
    ///
    /// `tag_filter` selects **which** instances this call draws. It is not
    /// optional on purpose: every instance spawned from one definition shares
    /// this map, so an unfiltered call would draw the clouds a second time --
    /// and the selector calls this twice per frame, the second time after the
    /// gravestone. // ref: GameSelector.cpp:551-554 draws the clouds between the
    /// two render groups, 677-679 draws only the leaf and the flowers after the
    /// normal group.
    pub fn instance_draw_commands(
        &mut self,
        path: &str,
        tag_filter: &dyn Fn(&str) -> bool,
        overlay_for: &dyn Fn(&str) -> pvz_reanim::Matrix3,
    ) -> Vec<pvz_reanim::DrawCommand> {
        let prefix = format!("{}#", path);
        let mut out = Vec::new();
        for (key, inst) in self.reanim_instances.iter_mut() {
            let Some(tag) = key.strip_prefix(&prefix) else {
                continue;
            };
            if !tag_filter(tag) {
                continue;
            }
            inst.overlay_matrix = overlay_for(tag);
            out.extend(inst.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
        }
        out
    }

    /// Fetch a loaded reanimation without touching which animation it plays.
    ///
    /// The draw paths use this: reading the reanimation to collect its commands
    /// must not restart its animation. Loading still happens through
    /// [`Self::reanim_mut_with`].
    pub fn reanim_get_mut(&mut self, path: &str) -> Option<&mut pvz_reanim::Reanimation> {
        self.reanims.get_mut(path)
    }

    /// Load (or fetch) a reanimation and start one named animation.
    ///
    /// ref: `Reanimation::PlayReanim` -- the caller picks the animation track and
    /// its loop type, exactly like `GameSelector` plays `anim_open` once and
    /// holds the last frame (GameSelector.cpp:295).
    pub fn reanim_mut_with(
        &mut self,
        path: &str,
        anim: &str,
        loop_type: pvz_reanim::ReanimLoopType,
        rate: f32,
    ) -> Option<&mut pvz_reanim::Reanimation> {
        if self.reanims.contains_key(path) {
            let reanim = self.reanims.get_mut(path)?;
            // ref: PlayReanim -- switching to a *different* animation has to
            // restart it. Re-playing the one already running would reset its
            // progress every frame, so it is left alone.
            if reanim.current_layer() != Some(anim) {
                reanim.play_reanim(anim, loop_type, 0, rate);
            }
            return self.reanims.get_mut(path);
        }
        // first load: parse, resolve the art it names, then store it
        let bytes = self.pak.as_ref()?.read(path)?;
        let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
        let mut reanim = pvz_reanim::Reanimation::new(def);
        reanim.play_reanim(anim, loop_type, 0, rate);
        let ids: Vec<String> = reanim
            .definition
            .tracks
            .iter()
            .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
            .collect();
        for id in ids {
            self.ensure_resolved(&id);
        }
        self.reanims.insert(path.to_string(), reanim);
        self.reanims.get_mut(path)
    }

    /// Load (or fetch) a reanimation that plays its **whole definition**.
    ///
    /// // ref: `ReanimationInitialize` (Reanimator.cpp:397-420) -- a bare
    /// `AddReanimation` sets `mFrameCount` from the first track's transform
    /// count and never calls `SetFramesForLayer`, so every track runs over the
    /// definition's full frame span (the loop type stays `REANIM_LOOP`).
    ///
    /// The intro's sod roll needs exactly that: `reanim/SodRoll.reanim` has no
    /// named animation layers at all -- only the `SodRoll` and `SodRollCap`
    /// tracks -- and the cap's rightward travel *is* the frame animation. Asking
    /// for a layer that does not exist (`anim_idle`) collapses the frame span to
    /// one frame, so the roll stands still while the sod scrolls out from under
    /// it.
    pub fn reanim_whole(&mut self, path: &str) -> Option<&mut pvz_reanim::Reanimation> {
        if self.reanims.contains_key(path) {
            return self.reanims.get_mut(path);
        }
        let bytes = self.pak.as_ref()?.read(path)?;
        let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
        let reanim = pvz_reanim::Reanimation::new(def);
        let ids: Vec<String> = reanim
            .definition
            .tracks
            .iter()
            .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
            .collect();
        for id in ids {
            self.ensure_resolved(&id);
        }
        self.reanims.insert(path.to_string(), reanim);
        self.reanims.get_mut(path)
    }

    /// Create (or fetch) a named instance of a one-shot board effect
    /// reanimation (the charred zombie body).
    ///
    /// // ref: `LawnApp::AddReanimation` (LawnApp.cpp:2301-2304) +
    /// `Reanimation::Reanimation` (Reanimator.cpp:309-333) -- a bare
    /// allocation starts at the definition's FPS with loop type
    /// `REANIM_PLAY_ONCE` and the whole definition as its frame span.
    /// `SetFramesForLayer` narrows it to a named layer, and
    /// `SetImageOverride` blanks tracks. The instance plays once and marks
    /// itself `dead`; the board entry is retired by
    /// [`Self::retire_charred_reanims`].
    pub fn spawn_effect_reanim(
        &mut self,
        path: &str,
        tag: &str,
        rate_factor: f32,
        layer: Option<&str>,
        blank_tracks: &[&str],
    ) -> Option<&mut pvz_reanim::Reanimation> {
        let key = format!("{}#{}", path, tag);
        if !self.reanim_instances.contains_key(&key) {
            let def = match self.reanim_defs.get(path) {
                Some(def) => def.clone(),
                None => {
                    let bytes = self.pak.as_ref()?.read(path)?;
                    let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
                    self.reanim_defs.insert(path.to_string(), def.clone());
                    def
                }
            };
            let mut inst = pvz_reanim::Reanimation::new(def);
            // ref: Reanimation.cpp:314 -- the C++ constructor default.
            inst.loop_type = pvz_reanim::ReanimLoopType::PlayOnce;
            // ref: ReanimationInitialize (404) -- mAnimRate = mDefinition->mFPS,
            // then ApplyBurn (8766) multiplies it by RandRangeFloat(0.9, 1.1).
            inst.anim_rate *= rate_factor;
            if let Some(layer) = layer {
                // ref: 8767-8774 -- SetFramesForLayer, loop type untouched.
                inst.set_frames_for_layer(layer);
            }
            if !blank_tracks.is_empty() {
                // ref: 8775-8779 -- SetImageOverride(track, IMAGE_BLANK).
                let _ = self.ensure_resolved("IMAGE_BLANK");
                for track in blank_tracks {
                    inst.set_image_override(track, Some("IMAGE_BLANK"));
                }
            }
            let ids: Vec<String> = inst
                .definition
                .tracks
                .iter()
                .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
                .collect();
            for id in ids {
                let _ = self.ensure_resolved(&id);
            }
            self.reanim_instances.insert(key.clone(), inst);
        }
        self.reanim_instances.get_mut(&key)
    }

    /// Drop the charred corpse entries whose one-shot animation finished,
    /// together with their live instances.
    ///
    /// // ref: Board::DrawGameObjects (Board.cpp:6191-6194) skips `mDead`
    /// reanimations and the effect system deletes them. The shell owns the
    /// live `Reanimation`, so it retires both together; a corpse the draw
    /// path has not created yet (no instance) stays for the next draw.
    pub fn retire_charred_reanims(&mut self, board: &mut pvz_core::board::Board) {
        let mut done: Vec<u32> = Vec::new();
        let mut live: Vec<String> = Vec::new();
        for entry in &board.charred_reanims {
            let Some(path) = pvz_core::reanim_defs::reanim_file(entry.corpse.reanim_type) else {
                continue;
            };
            let key = format!("{}#charred:{}", path, entry.id);
            match self.reanim_instances.get(&key) {
                Some(inst) if inst.dead => done.push(entry.id),
                Some(_) => live.push(key),
                // not drawn yet: keep the entry and let the draw create it
                None => live.push(key),
            }
        }
        // any `charred:` instance the current board does not reference is a
        // leftover of a previous board (the ids restart per board)
        let stale: Vec<String> = self
            .reanim_instances
            .keys()
            .filter(|key| key.contains("#charred:") && !live.contains(key))
            .cloned()
            .collect();
        for key in stale {
            self.reanim_instances.remove(&key);
        }
        if !done.is_empty() {
            board
                .charred_reanims
                .retain(|entry| !done.contains(&entry.id));
        }
    }

    /// Drop the splash reanimation entries whose one-shot animation finished,
    /// together with their live instances.
    ///
    /// // ref: Board::DrawGameObjects (6191-6204) -- a `mDead` reanimation
    /// is skipped and the effect system deletes it. Same split as
    /// [`Self::retire_charred_reanims`]: the board owns the descriptors, the
    /// shell owns the live instances and keys them `splash:{id}`.
    pub fn retire_splash_reanims(&mut self, board: &mut pvz_core::board::Board) {
        let Some(path) = pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimSplash,
        ) else {
            return;
        };
        let mut done: Vec<u32> = Vec::new();
        let mut live: Vec<String> = Vec::new();
        for entry in &board.splash_reanims {
            let key = format!("{}#splash:{}", path, entry.id);
            match self.reanim_instances.get(&key) {
                Some(inst) if inst.dead => done.push(entry.id),
                Some(_) => live.push(key),
                // not drawn yet: keep the entry and let the draw create it
                None => live.push(key),
            }
        }
        let stale: Vec<String> = self
            .reanim_instances
            .keys()
            .filter(|key| key.contains("#splash:") && !live.contains(key))
            .cloned()
            .collect();
        for key in stale {
            self.reanim_instances.remove(&key);
        }
        if !done.is_empty() {
            board
                .splash_reanims
                .retain(|entry| !done.contains(&entry.id));
        }
    }

    /// Drop the generic effect reanimation entries whose one-shot animation
    /// finished, together with their live instances.
    ///
    /// // ref: `Zombie::UpdateZombieDigger` (Zombie.cpp:2729, 2760, 2772) --
    /// `AddReanimation` creates a `REANIM_PLAY_ONCE` reanimation that marks
    /// itself `mDead` once it plays out; `Board::DrawGameObjects` (6191-6204)
    /// skips dead reanimations and the effect system frees them. The board owns
    /// the descriptors, the shell owns the live instances (keyed `effect:{id}`).
    pub fn retire_effect_reanims(&mut self, board: &mut pvz_core::board::Board) {
        let mut done: Vec<u32> = Vec::new();
        let mut live: Vec<String> = Vec::new();
        for entry in &board.effect_reanims {
            let Some(path) = pvz_core::reanim_defs::reanim_file(entry.reanim_type) else {
                continue;
            };
            let key = format!("{}#effect:{}", path, entry.id);
            match self.reanim_instances.get(&key) {
                Some(inst) if inst.dead => done.push(entry.id),
                Some(_) => live.push(key),
                // not drawn yet: keep the entry and let the draw create it
                None => live.push(key),
            }
        }
        let stale: Vec<String> = self
            .reanim_instances
            .keys()
            .filter(|key| key.contains("#effect:") && !live.contains(key))
            .cloned()
            .collect();
        for key in stale {
            self.reanim_instances.remove(&key);
        }
        if !done.is_empty() {
            board
                .effect_reanims
                .retain(|entry| !done.contains(&entry.id));
        }
    }

    /// Decode a batch of ids up front (the loader bar's tick advances over this
    /// list in the C++). Missing ids are skipped.
    pub fn preload(&mut self, ids: &[&str]) -> usize {
        let mut loaded = 0;
        for id in ids {
            if self.ensure_resolved(id).is_some() {
                loaded += 1;
            }
        }
        loaded
    }
    /// The per-tick housekeeping the board entities' reanimations need.
    ///
    /// ref: the `Animate()` call in the C++ entity updates (Zombie.cpp:4368,
    /// Plant.cpp:2870) -- every live entity advances its own reanimation once
    /// per tick.
    ///
    /// ## Where the advancing happens now
    ///
    /// The port gives every entity its own **named instance** of the shared
    /// definition (`reanim_instance`, tag `zombie:{slot}` / `plant:{slot}`),
    /// exactly like the C++ gives every entity its own `Reanimation`. Those
    /// instances advance through `update_reanim_instances`, which the shell
    /// calls once per logic tick, and the *draw path* decides which layer each
    /// one plays (`pvz_ui::entity_anim`).
    ///
    /// This function therefore only does what needs the board: pruning a dead
    /// zombie's instance (its slot is reused by the next spawn) and seeding the
    /// death fade once the death animation has looped.
    pub fn advance_entity_reanims(&mut self, board: &mut pvz_core::board::Board) -> Vec<&'static str> {
        use pvz_core::reanim_defs as rd;

        // A dead zombie's per-entity reanimation instance is gone for good;
        // prune it so a later level's first zombie (which reuses the same
        // `zombie:{index}` tag) cannot pick up the dead zombie's leftover fade
        // alpha or death-anim state.
        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            if !zombie.dead {
                continue;
            }
            let reanim_type = rd::zombie_reanim(zombie.zombie_type);
            if let Some(path) = rd::reanim_file(reanim_type) {
                let key = format!("{}#zombie:{}", path, index);
                self.reanim_instances.remove(&key);
            }
        }

        // A dead mower's per-entity instance is gone for good: prune it so a
        // bonus mower that reuses the slot starts on its layer's first frame
        // instead of inheriting the previous mower's pool/vacuum progress.
        for index in 0..board.lawn_mowers.max_used_count() {
            let Some(mower) = board.lawn_mowers.get_at(index) else {
                continue;
            };
            if !mower.dead {
                continue;
            }
            if let Some(path) = rd::reanim_file(rd::mower_reanim(mower.mower_type)) {
                let key = format!("{}#mower:{}", path, index);
                self.reanim_instances.remove(&key);
            }
        }

        // ref: Plant::UpdateTanglekelp (Plant.cpp:1221) -- the grab reanim is
        // attached to the zombie and dies with it. Drop the per-zombie
        // instance as soon as no live tangle kelp holds that zombie, so a
        // recycled slot does not replay the previous grab.
        if let Some(path) = rd::reanim_file(rd::ReanimationType::ReanimTanglekelp) {
            let prefix = format!("{}#zombie:", path);
            let stale: Vec<String> = self
                .reanim_instances
                .keys()
                .filter(|key| {
                    let Some(rest) = key.strip_prefix(&prefix) else {
                        return false;
                    };
                    let Some(index) = rest
                        .strip_suffix(":tanglekelp")
                        .and_then(|s| s.parse::<u32>().ok())
                    else {
                        return false;
                    };
                    let alive = board
                        .zombies
                        .get_at(index)
                        .is_some_and(|zombie| !zombie.dead);
                    let held = board.plants.iter().any(|(_, plant)| {
                        !plant.dead
                            && plant.seed_type == pvz_core::enums::SeedType::SeedTanglekelp
                            && plant.target_zombie_index == Some(index as usize)
                    });
                    !(alive && held)
                })
                .cloned()
                .collect();
            for key in stale {
                self.reanim_instances.remove(&key);
            }
        }

        // ref: ConvertToFireball (Projectile.cpp:1208) -- the fire-pea
        // reanimation belongs to one conversion, not to the slot. A fireball
        // that died or was replaced must not let the next fireball in the same
        // slot inherit the old animation's progress, so prune the instance as
        // soon as the slot no longer holds a live fireball.
        if let Some(path) = rd::reanim_file(rd::ReanimationType::ReanimFirePea) {
            let prefix = format!("{}#projectile:", path);
            let stale: Vec<String> = self
                .reanim_instances
                .keys()
                .filter(|key| {
                    let Some(rest) = key.strip_prefix(&prefix) else {
                        return false;
                    };
                    let Some(index) = rest
                        .strip_suffix(":fire")
                        .and_then(|s| s.parse::<u32>().ok())
                    else {
                        return false;
                    };
                    !board.projectiles.get_at(index).is_some_and(|p| {
                        !p.dead
                            && p.projectile_type
                                == pvz_core::enums::ProjectileType::ProjectileFireball
                    })
                })
                .cloned()
                .collect();
            for key in stale {
                self.reanim_instances.remove(&key);
            }
        }

        // ref: UpdateDeath (Zombie.cpp:9280-9283) -- when the death animation
        // completes one loop the body fades out over 100 ticks. The reanimation
        // lives in the per-entity instance; the fade counter and the reap live
        // in the core zombie update.
        self.drive_zombie_death_fades(board);
        let mut sounds = self.drive_zombie_chew_sounds(board);
        sounds.extend(self.drive_zombie_death_fall_sounds(board));
        sounds.extend(self.drive_plant_timed_sounds(board));
        sounds
    }

    /// ref: Zombie::Animate (4931-5010) -- the eat animation triggers its chew
    /// foley when the body reanimation crosses the hand keyframes (aLeftHandTime
    /// / aRightHandTime, 4951-4997). The core gate `zombie_chew_sound` picks the
    /// foley from what is being chewed (AnimateChewSound, 4823-4877).
    fn drive_zombie_chew_sounds(
        &self,
        board: &pvz_core::board::Board,
    ) -> Vec<&'static str> {
        use pvz_core::enums::ZombiePhase;
        use pvz_core::reanim_defs as rd;

        let mut sounds = Vec::new();
        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            // ref: 4949 -- the chew timed events live in the mIsEating && mHasHead
            // branch of Zombie::Animate
            if zombie.dead || !zombie.is_eating || !zombie.has_head {
                continue;
            }
            // ref: 4934-4941 -- these phases return before mAnimCounter advances
            if matches!(
                zombie.zombie_phase,
                ZombiePhase::PhaseJackInTheBoxPopping
                    | ZombiePhase::PhaseNewspaperMaddening
                    | ZombiePhase::PhaseDiggerRising
                    | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                    | ZombiePhase::PhaseDiggerRiseWithoutAxe
                    | ZombiePhase::PhaseDiggerStunned
            ) || zombie.is_immobilized()
            {
                continue;
            }
            let reanim_type = rd::zombie_reanim(zombie.zombie_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            let key = format!("{}#zombie:{}", path, index);
            let Some(reanim) = self.reanim_instances.get(&key) else {
                continue;
            };
            // Only the eating layer carries the hand keyframes; a zombie still
            // playing its walk layer has no chew event yet.
            if !reanim
                .current_layer()
                .is_some_and(|layer| layer.starts_with("anim_eat"))
            {
                continue;
            }
            let (left, right) = zombie_chew_hand_times(zombie.zombie_type);
            if should_trigger_timed_event(reanim, left)
                || should_trigger_timed_event(reanim, right)
            {
                if let Some(sound) = pvz_core::gameplay::zombie_chew_sound(board, zombie) {
                    sounds.push(sound);
                }
            }
        }
        sounds
    }

    /// ref: UpdateDeath (Zombie.cpp:9280-9283) -- a dying zombie's body fades
    /// out once its death animation completes one loop. The per-entity reanimation
    /// instance (tag `zombie:{index}`, created by the draw path) holds the
    /// animation; this seeds `zombie_fade` on the board zombie when the animation
    /// has looped, and the core zombie update counts it down and reaps the body.
    fn drive_zombie_death_fades(&mut self, board: &mut pvz_core::board::Board) {
        use pvz_core::reanim_defs as rd;

        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            // ref: UpdateDeath (9251-9283) -- only a dying body that takes the
            // ordinary fade path seeds it; the flat-tyred zamboni's wheelie
            // countdown does not (see `zombie_seeds_death_fade`).
            if !pvz_ui::entity_anim::zombie_seeds_death_fade(zombie) {
                continue;
            }
            let reanim_type = rd::zombie_reanim(zombie.zombie_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            let key = format!("{}#zombie:{}", path, index);
            let looped = self
                .reanim_instances
                .get(&key)
                .map(|inst| inst.loop_count >= 1)
                .unwrap_or(false);
            if looped {
                // ref: 9282 -- a normal zombie fades over 100 ticks (10 in pool)
                let fade = if zombie.in_pool { 10 } else { 100 };
                if let Some(slot) = board.zombies.get_at_mut(index) {
                    slot.zombie_fade = fade;
                }
            }
        }
    }

    /// ref: Zombie::UpdateDeath (Zombie.cpp:9094-9202) -- when the death
    /// animation crosses `aFallTime` the body hits the ground:
    /// FOLEY_ZOMBIE_FALLING (plus FOLEY_THUMP for a gargantuar). The C++ keys
    /// the event off the body reanimation's clock; the port reads the same
    /// timed event from the per-entity reanimation instance (like the chew foley).
    fn drive_zombie_death_fall_sounds(
        &self,
        board: &pvz_core::board::Board,
    ) -> Vec<&'static str> {
        use pvz_core::enums::{ZombiePhase, ZombieType};
        use pvz_core::reanim_defs as rd;

        let mut sounds = Vec::new();
        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            if zombie.dead || zombie.zombie_phase != ZombiePhase::PhaseZombieDying {
                continue;
            }
            // ref: 9094 -- no fall foley while the body is in the pool
            if zombie.in_pool {
                continue;
            }
            let Some(fall_time) = Self::zombie_death_fall_time(zombie.zombie_type) else {
                continue;
            };
            let reanim_type = rd::zombie_reanim(zombie.zombie_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            let key = format!("{}#zombie:{}", path, index);
            let Some(reanim) = self.reanim_instances.get(&key) else {
                continue;
            };
            if should_trigger_timed_event(reanim, fall_time) {
                sounds.push("FOLEY_ZOMBIE_FALLING");
                if matches!(
                    zombie.zombie_type,
                    ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
                ) {
                    sounds.push("FOLEY_THUMP");
                }
            }
        }
        sounds
    }

    /// ref: UpdateDeath (Zombie.cpp:9096-9188) -- the body-landing moment of a
    /// death animation as a fraction of the death track; None for the types
    /// whose death has no fall thump (or a different branch in the C++).
    fn zombie_death_fall_time(zombie_type: pvz_core::enums::ZombieType) -> Option<f32> {
        use pvz_core::enums::ZombieType::*;
        match zombie_type {
            ZombieSnorkel | ZombieZamboni | ZombieDolphinRider | ZombieBungee
            | ZombieCatapult | ZombieImp | ZombieBoss => None,
            ZombieNormal | ZombieFlag | ZombieTrafficCone | ZombiePail | ZombieDoor
            | ZombiePeaHead | ZombieWallnutHead | ZombieTallnutHead | ZombieJalapenoHead
            | ZombieGatlingHead | ZombieSquashHead | ZombieDuckyTube => Some(0.77),
            ZombiePolevaulter => Some(0.68),
            ZombieFootball => Some(0.52),
            ZombieNewspaper => Some(0.63),
            ZombieDancer | ZombieBackupDancer => Some(0.83),
            ZombieBobsled => Some(0.81),
            ZombieJackInTheBox => Some(0.64),
            ZombieBalloon => Some(0.68),
            ZombieDigger => Some(0.85),
            ZombiePogo => Some(0.84),
            ZombieYeti => Some(0.68),
            ZombieLadder => Some(0.62),
            ZombieGargantuar | ZombieRedeyeGargantuar => Some(0.86),
            _ => None,
        }
    }

    /// ref: Plant::UpdateCobCannon (Plant.cpp:1668-1705) -- the cob cannon's
    /// load animation plays FOLEY_SHOOP at 0.5 s and the firing animation
    /// plays FOLEY_COB_LAUNCH at 0.48 s. The C++ reads the timed event off
    /// the body reanimation; the port reads it off the per-entity instance
    /// (`plant:{index}`), like the zombie fall / chew foleys.
    fn drive_plant_timed_sounds(&self, board: &pvz_core::board::Board) -> Vec<&'static str> {
        use pvz_core::enums::SeedType;
        use pvz_core::plant::PlantState;
        use pvz_core::reanim_defs as rd;

        let mut sounds = Vec::new();
        for index in 0..board.plants.max_used_count() {
            let Some(plant) = board.plants.get_at(index) else {
                continue;
            };
            if plant.dead || plant.seed_type != SeedType::SeedCobcannon {
                continue;
            }
            let Some(path) = rd::reanim_file(rd::plant_reanim(plant.seed_type)) else {
                continue;
            };
            let key = format!("{}#plant:{}", path, index);
            let Some(reanim) = self.reanim_instances.get(&key) else {
                continue;
            };
            match plant.state {
                PlantState::CobcannonLoading if should_trigger_timed_event(reanim, 0.5) => {
                    sounds.push("FOLEY_SHOOP");
                }
                PlantState::CobcannonFiring if should_trigger_timed_event(reanim, 0.48) => {
                    sounds.push("FOLEY_COB_LAUNCH");
                }
                _ => {}
            }
        }
        sounds
    }
}

/// ref: Zombie::Animate (4965-4991) -- the left / right hand keyframe fractions
/// of the eat animation at which the chew foley fires.
fn zombie_chew_hand_times(zombie_type: pvz_core::enums::ZombieType) -> (f32, f32) {
    use pvz_core::enums::ZombieType as Z;
    match zombie_type {
        Z::ZombiePolevaulter => (0.38, 0.8),
        Z::ZombieNewspaper | Z::ZombieLadder => (0.42, 0.42),
        Z::ZombieJackInTheBox => (0.53, 0.53),
        Z::ZombieBobsled => (0.33, 0.83),
        Z::ZombieImp => (0.33, 0.79),
        _ => (0.14, 0.68),
    }
}

/// ref: Reanimation::ShouldTriggerTimedEvent (Reanimator.cpp:1297-1307) -- true
/// when the animation crossed `event_time` this tick.
fn should_trigger_timed_event(reanim: &pvz_reanim::Reanimation, event_time: f32) -> bool {
    if reanim.frame_count == 0 || reanim.last_frame_time <= 0.0 || reanim.anim_rate <= 0.0 {
        return false;
    }
    if reanim.anim_time >= reanim.last_frame_time {
        event_time >= reanim.last_frame_time && event_time < reanim.anim_time
    } else {
        event_time >= reanim.last_frame_time || event_time < reanim.anim_time
    }
}
