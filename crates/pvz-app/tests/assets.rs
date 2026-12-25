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
    // localized packs ship different metrics for the same font id (the Chinese
    // BrianneTod16 is 15/12 rather than the English 19/16), so only the parse
    // outcome is pinned here
    assert!(layer.ascent > 0);
    assert!(layer.point_size > 0);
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

/// The localized pak stores `properties/LawnStrings.txt` as UTF-16LE and the
/// font descriptors start with a UTF-8 BOM plus backslash-escaped quote
/// glyphs. Decoding the table through `Buffer::ToUTF8String` semantics and
/// handling the escapes is what keeps the Chinese UI from drawing nothing.
#[test]
fn the_string_table_and_fonts_survive_the_chinese_data_encoding() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));

    // The table has to resolve keys, not become mojibake: without the UTF-16
    // decode every lookup misses and the screens draw `<Missing ...>`.
    assert!(
        store.strings().len() > 100,
        "string table entries: {}",
        store.strings().len()
    );
    let label = store.strings().translate("[CLICK_TO_START]");
    assert!(
        !label.starts_with('<') && !label.contains('\0'),
        "the string table decoded: {label:?}"
    );

    // The BOM + escaped-quote descriptors must parse and keep the glyphs.
    let font = store
        .font("FONT_HOUSEOFTERROR28")
        .expect("the main font parses");
    assert!(
        font.layers.iter().any(|layer| !layer.chars.is_empty()),
        "the font carries glyph metrics"
    );
}

/// The back-to-main confirmation uses the LEAVE_GAME keys, which the pak
/// actually carries.
///
/// // ref: LawnApp::DoConfirmBackToMain (593-608) -- the box is built with
/// `GetString("LEAVE_GAME_HEADER")` and `GetString("LEAVE_GAME")`. The port
/// used [QUIT_HEADER]/[QUIT_BODY], and the body key is absent from the pak, so
/// the box drew a `<Missing ...>` placeholder.
#[test]
fn the_back_to_main_box_keys_resolve() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));
    let t = store.strings();

    let header = t.translate("[LEAVE_GAME_HEADER]");
    assert!(!header.contains("Missing"), "header resolves, got {header}");
    let body = t.translate("[LEAVE_GAME]");
    assert!(!body.contains("Missing"), "body resolves, got {body}");
    let yes = t.translate("[LEAVE_BUTTON]");
    assert!(!yes.contains("Missing"), "leave label resolves, got {yes}");
    // the old key the port used is genuinely absent
    assert!(t.translate("[QUIT_BODY]").contains("Missing"));
}

/// Two peashooters get independent reanimation instances, so the head layer
/// of one never corrupts the other's body.
///
/// // ref: Plant.cpp:227-284 -- each plant owns a body reanimation and one per
/// head (`mBodyReanimID` / `mHeadReanimID`). The port used to share one
/// reanimation across every plant of a type; the head-layer switch left the
/// shared current layer on `anim_head_idle`, so the next peashooter drew only
/// its head and lost its base.
#[test]
fn two_peashooters_keep_separate_body_and_head_instances() {
    use pvz_core::enums::SeedType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(
        SeedType::SeedPeashooter,
    ))
    .expect("the peashooter reanimation");

    // two plants in adjacent columns, each with a body and a head layer
    for (idx, col) in [(0usize, 0i32), (1usize, 1i32)] {
        let body_tag = format!("plant:{idx}");
        let body = store
            .reanim_instance(
                path,
                &body_tag,
                "anim_idle",
                pvz_reanim::ReanimLoopType::Loop,
                12.0,
            )
            .expect("body instance");
        let body_commands = body.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
        let body_images: Vec<&str> = body_commands
            .iter()
            .filter_map(|c| c.image.as_deref())
            .collect();
        let _ = col;

        let head_tag = format!("plant:{idx}:head:anim_head_idle");
        let head = store
            .reanim_instance(
                path,
                &head_tag,
                "anim_head_idle",
                pvz_reanim::ReanimLoopType::Loop,
                12.0,
            )
            .expect("head instance");
        let head_commands = head.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
        let head_images: Vec<&str> = head_commands
            .iter()
            .filter_map(|c| c.image.as_deref())
            .collect();

        // the body draws the stalk/leaves art the head does not
        assert!(
            body_images
                .iter()
                .any(|i| i.contains("STALK") || i.contains("LEAF")),
            "plant {idx} body keeps its base: {body_images:?}"
        );
        assert!(!head_images.is_empty(), "plant {idx} head draws");
    }

    // the two bodies are distinct instances, not the same shared one
    let b0 = store
        .reanim_instance_by_key(&format!("{path}#plant:0"))
        .map(|r| r.overlay_matrix);
    let b1 = store
        .reanim_instance_by_key(&format!("{path}#plant:1"))
        .map(|r| r.overlay_matrix);
    assert!(b0.is_some() && b1.is_some(), "both body instances exist");
}

// =====================================================================
// Layer visibility: a plain zombie wears nothing, a peashooter has a head
// =====================================================================

/// A plain zombie must not draw the cone / bucket / door / flag layers.
///
/// // ref: `Zombie::SetupReanimLayers` (Zombie.cpp:927-966) -- the zombie
/// reanimation ships every accessory as its own track group, and the C++ hides
/// all of them before enabling the one its type uses. The port never ran that
/// setup, so a plain zombie walked in wearing a bucket and carrying a door.
#[test]
fn a_plain_zombie_hides_every_optional_layer() {
    use pvz_core::enums::ZombieType;
    use pvz_reanim::RENDER_GROUP_NORMAL;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("the zombie reanimation");
    let Some(reanim) = store.reanim_mut(path) else {
        return;
    };
    let zombie = pvz_core::zombie::Zombie::default();
    // no damage art is passed here: this test only pins the accessory groups
    pvz_app::render::apply_zombie_layers(reanim, &zombie, &[], false);

    // every optional part is in the hidden group now
    for prefix in [
        "anim_cone",
        "anim_bucket",
        "anim_screendoor",
        "Zombie_flaghand",
        "Zombie_duckytube",
        "Zombie_mustache",
    ] {
        let lowered = prefix.to_ascii_lowercase();
        for (idx, track) in reanim.definition.tracks.iter().enumerate() {
            if !track.name.to_ascii_lowercase().starts_with(&lowered) {
                continue;
            }
            assert_ne!(
                reanim.track_render_group(idx),
                RENDER_GROUP_NORMAL,
                "{} must be hidden on a plain zombie",
                track.name
            );
        }
    }

    // and the body itself still draws
    let commands = reanim.draw_commands(RENDER_GROUP_NORMAL);
    assert!(
        commands.iter().any(|c| c.image.is_some()),
        "the body still draws"
    );
}

/// The cone zombie keeps its cone, exactly like the C++.
#[test]
fn a_cone_zombie_shows_its_cone() {
    use pvz_core::enums::ZombieType;
    use pvz_reanim::RENDER_GROUP_NORMAL;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieTrafficCone,
    ))
    .expect("the zombie reanimation");
    let Some(reanim) = store.reanim_mut(path) else {
        return;
    };
    let mut zombie = pvz_core::zombie::Zombie::default();
    zombie.zombie_type = ZombieType::ZombieTrafficCone;
    zombie.helm_type = pvz_core::enums::HelmType::HelmtypeTrafficCone;
    zombie.helm_health = 370;
    zombie.helm_max_health = 370;
    pvz_app::render::apply_zombie_layers(reanim, &zombie, &[], false);

    let mut any_visible = false;
    for (idx, track) in reanim.definition.tracks.iter().enumerate() {
        if track.name.to_ascii_lowercase().starts_with("anim_cone")
            && reanim.track_render_group(idx) == RENDER_GROUP_NORMAL
        {
            any_visible = true;
        }
    }
    assert!(any_visible, "the cone draws on a cone zombie");
}

/// The pea family's head is a second animation layer, not part of the body.
#[test]
fn the_pea_family_has_a_head_layer() {
    // ref: Plant.cpp:219-237
    use pvz_core::enums::SeedType;
    for seed in [
        SeedType::SeedPeashooter,
        SeedType::SeedSnowpea,
        SeedType::SeedRepeater,
        SeedType::SeedLeftpeater,
        SeedType::SeedGatlingpea,
    ] {
        assert_eq!(
            pvz_ui::entity_draw::plant_head_layers(seed),
            &["anim_head_idle"],
            "{seed:?} needs its head layer"
        );
    }
    assert_eq!(
        pvz_ui::entity_draw::plant_head_layers(SeedType::SeedSplitpea),
        &["anim_head_idle", "anim_splitpea_idle"]
    );
    assert_eq!(
        pvz_ui::entity_draw::plant_head_layers(SeedType::SeedThreepeater),
        &["anim_head_idle1", "anim_head_idle3", "anim_head_idle2"]
    );
    // a sunflower has no separate head
    assert!(pvz_ui::entity_draw::plant_head_layers(SeedType::SeedSunflower).is_empty());
}

/// A peashooter's head layer really contributes art the body lacks.
#[test]
fn a_peashooter_head_layer_draws_extra_art() {
    use pvz_core::enums::SeedType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(
        SeedType::SeedPeashooter,
    ))
    .expect("the peashooter reanimation");

    let body = store
        .reanim_mut_with(path, "anim_idle", pvz_reanim::ReanimLoopType::Loop, 12.0)
        .map(|r| r.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL))
        .expect("the body");
    let head = store
        .reanim_mut_with(
            path,
            "anim_head_idle",
            pvz_reanim::ReanimLoopType::Loop,
            12.0,
        )
        .map(|r| r.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL))
        .expect("the head layer");

    assert!(!body.is_empty(), "the body draws something");
    assert!(!head.is_empty(), "the head layer draws something");
    let body_images: Vec<&str> = body.iter().filter_map(|c| c.image.as_deref()).collect();
    let head_images: Vec<&str> = head.iter().filter_map(|c| c.image.as_deref()).collect();
    assert!(
        head_images.iter().any(|h| !body_images.contains(h)),
        "the head layer contributes art the body lacks"
    );
}

#[test]
fn projectile_sprites_resolve_against_the_pak() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    // ref: Projectile::Draw -- the straight-flying projectiles are static
    // sprites, not reanimations. Each id must resolve so the renderer can
    // paint the pea the peashooter fires.
    for id in [
        "IMAGE_PROJECTILEPEA",
        "IMAGE_PROJECTILESNOWPEA",
        "IMAGE_PROJECTILE_STAR",
        "IMAGE_PROJECTILECACTUS",
        "IMAGE_PUFFSHROOM_PUFF1",
        "IMAGE_REANIM_CABBAGEPULT_CABBAGE",
        "IMAGE_REANIM_MELONPULT_MELON",
        "IMAGE_REANIM_WINTERMELON_PROJECTILE",
    ] {
        assert!(store.ensure_resolved(id).is_some(), "{id} did not resolve");
    }
}

/// ref: GameSelector.cpp:1162-1168 -- a pressed mode door spawns the zombie
/// hand as its own reanimation instance, and every *later* press has to raise
/// it all over again.
///
/// The port used to keep the first instance around, so after one adventure run
/// the hand sat on its last frame: the next press to the adventure door showed
/// an already-raised hand with no rise animation.
#[test]
fn spawn_zombie_hand_restarts_the_rise_every_time() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    store.spawn_zombie_hand();

    let key = "reanim/Zombie_hand.reanim#zombie_hand";
    {
        let hand = store
            .reanim_instance_by_key(key)
            .expect("the zombie hand instance exists");
        assert_eq!(
            hand.loop_type,
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            "the hand rises once and holds"
        );
        // the rock track draws outside the clip rect // ref: 1166-1168
        let rock_ignores_clip = hand.definition.tracks.iter().enumerate().any(|(i, t)| {
            t.name.len() >= 4
                && t.name[..4].eq_ignore_ascii_case("rock")
                && hand.track_instances[i].ignore_clip_rect
        });
        assert!(rock_ignores_clip, "the rock track ignores the clip rect");
        // let the first rise finish (the animation is once-and-hold)
        hand.anim_time = 0.75;
    }

    // a second press raises a fresh hand instead of holding the old one
    store.spawn_zombie_hand();
    let hand = store
        .reanim_instance_by_key(key)
        .expect("the hand instance is rebuilt");
    assert_eq!(hand.anim_time, 0.0, "the rise restarts from the ground");
    assert_eq!(hand.loop_count, 0, "the hold counter restarts too");
    assert_eq!(hand.loop_type, pvz_reanim::ReanimLoopType::PlayOnceAndHold);
    let keys = store.reanim_instance_keys("reanim/Zombie_hand.reanim");
    assert_eq!(keys.len(), 1, "still exactly one zombie-hand instance");
}
#[test]
fn the_sod_roll_plays_its_whole_definition_and_the_cap_travels() {
    // ref: ReanimationInitialize (Reanimator.cpp:397-420) -- the intro adds
    // `reanim/SodRoll.reanim` with a bare AddReanimation, so nothing calls
    // `SetFramesForLayer`: the frame span is the definition's own, and the
    // cap's rightward travel *is* that frame animation. Playing the roll
    // through the layer name `anim_idle` (which this definition does not have)
    // collapsed the span to one frame, so the cap stood still while the sod
    // scrolled out from under it.
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = "reanim/SodRoll.reanim";

    {
        let reanim = store.reanim_whole(path).expect("the sod roll loads");
        assert!(
            reanim.frame_count > 10,
            "the whole definition is the frame span (got {})",
            reanim.frame_count
        );
        assert_eq!(reanim.current_layer(), None, "no layer was selected");
    }

    let cap_x = |store: &mut AssetStore| -> f32 {
        let reanim = store.reanim_whole(path).expect("the sod roll loads");
        let index = reanim.find_track_index("SodRollCap").expect("cap track");
        let frame_time = reanim.frame_time();
        reanim.current_transform(index, &frame_time).trans_x
    };
    let start = cap_x(&mut store);
    for _ in 0..60 {
        if let Some(reanim) = store.reanim_whole(path) {
            reanim.update();
        }
    }
    let after = cap_x(&mut store);
    assert!(
        after > start + 100.0,
        "the cap rolls right with the animation: {start} -> {after}"
    );
}

/// A plain zombie standing on a pool row wears the ducky tube.
///
/// // ref: Zombie::LoadPlainZombieReanim (Zombie.cpp:1023-1030) -- the pool-row
/// zombies of an adventure pool level are ordinary normal/cone/pail types;
/// the tube is shown by the row, not only by the dedicated DUCKY_TUBE type.
#[test]
fn a_plain_zombie_on_a_pool_row_wears_its_ducky_tube() {
    use pvz_core::enums::ZombieType;
    use pvz_reanim::RENDER_GROUP_NORMAL;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("the zombie reanimation");
    let Some(reanim) = store.reanim_mut(path) else {
        return;
    };
    let zombie = pvz_core::zombie::Zombie::default();
    let draws_tube = |reanim: &mut pvz_reanim::Reanimation| {
        reanim
            .draw_commands(RENDER_GROUP_NORMAL)
            .iter()
            .any(|command| command.image.as_deref() == Some("IMAGE_REANIM_ZOMBIE_DUCKYTUBE"))
    };

    pvz_app::render::apply_zombie_layers(reanim, &zombie, &[], true);
    assert!(draws_tube(reanim), "a pool-row zombie wears the ducky tube");
    pvz_app::render::apply_zombie_layers(reanim, &zombie, &[], false);
    assert!(!draws_tube(reanim), "a lawn zombie stays without the tube");

    // an explicit DUCKY_TUBE type shows it even off the pool row
    let ducky = pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombieDuckyTube,
        ..Default::default()
    };
    pvz_app::render::apply_zombie_layers(reanim, &ducky, &[], false);
    assert!(draws_tube(reanim), "the DUCKY_TUBE type wears the tube");
}
/// The water tracks ignore the chill/flash colour override and the clip rect.
/// // ref: Zombie::SetupWaterTrack (Zombie.cpp:10699-10706) + ZombieInitialize
/// 409-410 / 490-491
#[test]
fn the_snorkel_and_dolphin_water_tracks_ignore_colour_and_clip() {
    use pvz_core::enums::ZombieType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    for (zombie_type, track) in [
        (ZombieType::ZombieSnorkel, "Zombie_snorkle_whitewater"),
        (
            ZombieType::ZombieDolphinRider,
            "Zombie_dolphinrider_dolphininwater",
        ),
    ] {
        let path =
            pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(zombie_type))
                .expect("the zombie reanimation");
        let Some(reanim) = store.reanim_mut(path) else {
            return;
        };
        let mut zombie = pvz_core::zombie::Zombie::default();
        zombie.zombie_type = zombie_type;
        pvz_app::render::apply_zombie_layers(reanim, &zombie, &[], false);
        let (_, instance) = reanim
            .definition
            .tracks
            .iter()
            .zip(reanim.track_instances.iter())
            .find(|(definition, _)| definition.name.eq_ignore_ascii_case(track))
            .expect("the water track exists");
        assert!(instance.ignore_color_override, "{track} ignores the colour override");
        assert!(
            instance.ignore_extra_additive_color,
            "{track} ignores the additive flash"
        );
        assert!(instance.ignore_clip_rect, "{track} ignores the clip rect");
    }
}
