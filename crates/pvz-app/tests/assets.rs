//! The asset store against the user's real main.pak (skipped when absent).
//!
//! These pin the two things the sprite table has to get right for the renderer:
//! every manifest image is registered with its grid, and a texture is decoded
//! exactly once.

use std::path::Path;

use pvz_app::assets::AssetStore;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn every_declared_image_is_registered_with_its_grid() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));

    // the shipped manifest declares ~1200 images and ~20 fonts; every one whose
    // file exists in the pak has to be registered
    assert!(
        store.sprites().len() > 600,
        "registered {} sprites",
        store.sprites().len()
    );

    // a plain image: one cel
    let title = store.sprite_of("IMAGE_TITLESCREEN").expect("title");
    assert_eq!(
        (
            store.sprites()[title as usize].rows,
            store.sprites()[title as usize].cols
        ),
        (1, 1)
    );

    // multi-cel sheets keep the manifest's rows/cols, which is what
    // Sprite::with_grid needs to pick a cel
    let seeds = store.sprite_of("IMAGE_SEEDS").expect("seeds");
    assert_eq!(store.sprites()[seeds as usize].cols, 9);

    let tombs = store.sprite_of("IMAGE_TOMBSTONES").expect("tombstones");
    assert_eq!(
        (
            store.sprites()[tombs as usize].rows,
            store.sprites()[tombs as usize].cols
        ),
        (4, 5)
    );
}

#[test]
fn an_image_decodes_once_and_reports_its_size() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    let index = store.ensure_decoded("IMAGE_TITLESCREEN").expect("decode");
    let texture = store.texture(index).expect("texture");
    assert_eq!((texture.width, texture.height), (800, 600));
    assert_eq!(texture.rgba.len(), 800 * 600 * 4);
    assert_eq!(store.size_of("IMAGE_TITLESCREEN"), Some((800, 600)));

    // the sprite picked the size up, so the renderer can build its quad
    assert_eq!(store.sprites()[index as usize].width, 800);

    // decoding again is a cache hit, not a second read
    assert_eq!(store.ensure_decoded("IMAGE_TITLESCREEN"), Some(index));
}

#[test]
fn a_reanim_image_resolves_through_the_definition_paths() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    // the sunflower's reanimation names this image directly
    let index = store
        .ensure_resolved("IMAGE_REANIM_SUNFLOWER_HEAD")
        .expect("reanim image");
    let texture = store.texture(index).expect("texture");
    assert!(texture.width > 0 && texture.height > 0);
    // a reanim image is a single cel
    assert_eq!(store.sprites()[index as usize].cols, 1);
}

#[test]
fn the_bitmap_fonts_parse_and_point_at_their_glyph_images() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));

    let font = store.font("FONT_BRIANNETOD16").expect("BrianneTod16");
    let layer = font.layers.first().expect("a layer");
    assert_eq!(layer.ascent, 19);
    assert_eq!(layer.point_size, 16);
    assert!(layer.chars.contains_key(&'A'));
    // the glyph image was re-pointed at a registered sprite
    assert!(store.sprite_of(&layer.image).is_some());

    // and the title screen's font is there too
    assert!(store.font("FONT_HOUSEOFTERROR28").is_some());
}

/// A GIF-backed font atlas really decodes.
///
/// Several shipped atlases are GIF (the `_ContinuumBold14` sheet behind
/// `FONT_CONTINUUMBOLD14` is one). The workspace's `image` crate shipped
/// without the gif decoder, so `ensure_font_decoded` returned `false` and every
/// glyph of those fonts silently drew nothing -- which is why the seed bank's
/// sun counter and the store's prices were blank.
#[test]
fn a_gif_backed_font_atlas_decodes() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    // ref: SeedPacket.cpp:985 -- the sun counter's font
    let font = store
        .font("FONT_CONTINUUMBOLD14")
        .expect("ContinuumBold14 is registered");
    let image = font.layers.first().expect("a layer").image.clone();
    assert!(
        store.ensure_font_decoded("FONT_CONTINUUMBOLD14"),
        "the glyph atlas must decode (its source is a GIF)"
    );
    let size = store.size_of(&image).expect("the atlas has a size");
    assert!(size.0 > 0 && size.1 > 0, "decoded {size:?}");

    // the packet cost font shares the path and must work the same way
    assert!(store.ensure_font_decoded("FONT_PICO129"));
}
