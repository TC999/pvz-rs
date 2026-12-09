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

/// One decoded texture: RGBA8 plus its pixel size.
#[derive(Debug, Clone)]
pub struct Texture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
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
    /// the `[KEY]` -> text table every screen draws through
    /// // ref: LawnApp.cpp:1640 `PvzpStringListLoad("Properties/LawnStrings.txt")`
    strings: pvz_asset::StringTable,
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
            strings: pvz_asset::StringTable::new(),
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
        let text = String::from_utf8_lossy(&bytes);
        if !self.strings.load_file(&text) {
            tracing::warn!("properties/LawnStrings.txt did not parse cleanly");
        }
        tracing::info!(strings = self.strings.len(), "string table loaded");
    }

    /// The localization table. // ref: `PvzpStringTranslate`
    pub fn strings(&self) -> &pvz_asset::StringTable {
        &self.strings
    }

    /// The pak-plus-folder image source.
    fn source(&self) -> pvz_asset::ResourceSource<'_> {
        pvz_asset::ResourceSource {
            pak: self.pak.as_ref(),
            dir: self.res_dir.as_deref(),
        }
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

    /// Spawn the selector's zombie-hand reanimation.
    pub fn spawn_zombie_hand(&mut self) {
        let path = "reanim/Zombie_hand.reanim";
        const TAG: &str = "zombie_hand";
        let key = format!("{}#{}", path, TAG);
        if self.reanim_instances.contains_key(&key) {
            return;
        }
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
    pub fn update_reanim_instances(&mut self) {
        for inst in self.reanim_instances.values_mut() {
            inst.update();
        }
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
    /// Advance the board entities' reanimations by one logic tick.
    ///
    /// ref: the `Animate()` call in the C++ entity updates (Zombie.cpp:4368,
    /// Plant.cpp:2870) -- every live entity owns a reanimation and advances
    /// it once per tick.
    ///
    /// ## The sharing difference
    ///
    /// The C++ gives every entity its **own** `Reanimation` (a zombie holds
    /// `mBodyReanimID`), so two zombies of the same type walk out of step.
    /// The port keeps the reanimations in one table keyed by the pak path,
    /// so two zombies of the same type share the animation and walk in
    /// step.
    ///
    /// That is a visible difference, and it is deliberate for now: giving
    /// every entity its own instance means the asset store has to own one
    /// reanimation per entity slot, and the draw path would have to look
    /// the instance up by entity id rather than by path. The port already
    /// does the latter for the selector's clouds (see `reanim_instance`),
    /// so the change is mechanical -- but it belongs with the entity layer
    /// rather than in this batch.
    ///
    /// The paths are de-duplicated here, so a path shared by many entities
    /// advances once per tick, not once per entity.
    pub fn advance_entity_reanims(&mut self, board: &mut pvz_core::board::Board) {
        use pvz_core::reanim_defs as rd;
        use std::collections::HashSet;

        let mut advanced: HashSet<String> = HashSet::new();

        // the plants -- ref: Plant::Update -> Animate (Plant.cpp:2870)
        for index in 0..board.plants.max_used_count() {
            let Some(plant) = board.plants.get_at(index) else {
                continue;
            };
            if plant.dead {
                continue;
            }
            let reanim_type = rd::plant_reanim(plant.seed_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            if !advanced.insert(path.to_string()) {
                continue;
            }
            // the C++ plays `anim_idle` for a plant that is ready and
            // `anim_shoot` when it fires; the port plays the idle loop and
            // lets the plant logic switch it when it shoots.
            self.advance_reanim(path, "anim_idle", 12.0);
        }

        // the zombies -- ref: Zombie::Update -> Animate (Zombie.cpp:4368)
        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            if zombie.dead {
                // A dead zombie's per-entity reanimation instance is gone for
                // good; prune it so a later level's first zombie (which reuses
                // the same `zombie:{index}` tag) cannot pick up the dead
                // zombie's leftover fade alpha or death-anim state.
                let reanim_type = rd::zombie_reanim(zombie.zombie_type);
                if let Some(path) = rd::reanim_file(reanim_type) {
                    let key = format!("{}#zombie:{}", path, index);
                    self.reanim_instances.remove(&key);
                }
                continue;
            }
            // ref: PlayDeathAnim (Zombie.cpp:8963) -- a dying zombie plays
            // anim_death on its own per-entity instance, not the path-wide
            // walk/idle reanimation, so it is skipped here.
            if zombie.zombie_phase == pvz_core::enums::ZombiePhase::PhaseZombieDying {
                continue;
            }
            let reanim_type = rd::zombie_reanim(zombie.zombie_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            if !advanced.insert(path.to_string()) {
                continue;
            }
            // ref: 476 / 678 -- a walking zombie plays `anim_walk`, an idle
            // one `anim_idle`; the rate is 5.5 for the walk.
            let (anim, rate) = if zombie.is_eating {
                ("anim_eat", 8.0)
            } else if zombie.zombie_not_walking() {
                ("anim_idle", 8.0)
            } else {
                ("anim_walk", 5.5)
            };
            self.advance_reanim(path, anim, rate);
        }

        // the coins -- ref: Coin::Update (Coin.cpp:475)
        for index in 0..board.coins.max_used_count() {
            let Some(coin) = board.coins.get_at(index) else {
                continue;
            };
            if coin.dead {
                continue;
            }
            let reanim_type = rd::coin_reanim(coin.coin_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            if !advanced.insert(path.to_string()) {
                continue;
            }
            self.advance_reanim(path, "anim_idle", 12.0);
        }

        // the lawn mowers -- ref: LawnMower::Update (LawnMower.cpp:120)
        for index in 0..board.lawn_mowers.max_used_count() {
            let Some(mower) = board.lawn_mowers.get_at(index) else {
                continue;
            };
            if mower.dead {
                continue;
            }
            let reanim_type = rd::mower_reanim(mower.mower_type);
            let Some(path) = rd::reanim_file(reanim_type) else {
                continue;
            };
            if !advanced.insert(path.to_string()) {
                continue;
            }
            self.advance_reanim(path, "anim_idle", 12.0);
        }

        // ref: UpdateDeath (Zombie.cpp:9280-9283) -- when the death animation
        // completes one loop the body fades out over 100 ticks. The reanimation
        // lives in the per-entity instance; the fade counter and the reap live
        // in the core zombie update.
        self.drive_zombie_death_fades(board);
    }

    /// ref: UpdateDeath (Zombie.cpp:9280-9283) -- a dying zombie's body fades
    /// out once its death animation completes one loop. The per-entity reanimation
    /// instance (tag `zombie:{index}`, created by the draw path) holds the
    /// animation; this seeds `zombie_fade` on the board zombie when the animation
    /// has looped, and the core zombie update counts it down and reaps the body.
    fn drive_zombie_death_fades(&mut self, board: &mut pvz_core::board::Board) {
        use pvz_core::enums::ZombiePhase;
        use pvz_core::reanim_defs as rd;

        for index in 0..board.zombies.max_used_count() {
            let Some(zombie) = board.zombies.get_at(index) else {
                continue;
            };
            if zombie.dead || zombie.zombie_phase != ZombiePhase::PhaseZombieDying {
                continue;
            }
            // once the fade has started the core counts it down; do not re-seed
            if zombie.zombie_fade >= 0 {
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

    /// Make sure the reanimation at `path` plays `anim`, then advance it.
    ///
    /// The animation is only switched when it is not already playing, so a
    /// running animation is never restarted (the same rule the draw path
    /// uses for the selector backdrop).
    fn advance_reanim(&mut self, path: &str, anim: &str, rate: f32) {
        // load it if it is not there yet; the first load picks the animation
        if !self.reanims.contains_key(path) {
            let _ = self.reanim_mut_with(path, anim, pvz_reanim::ReanimLoopType::Loop, rate);
        } else if let Some(reanim) = self.reanims.get_mut(path) {
            if reanim.current_layer() != Some(anim) {
                reanim.play_reanim(anim, pvz_reanim::ReanimLoopType::Loop, 0, rate);
            }
            reanim.update();
        }
    }
}
