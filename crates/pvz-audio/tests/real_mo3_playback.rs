//! Headless playback of the real PvZ tracker music in main.pak.
//!
//! main.pak is a user asset and is never committed, so these tests skip when
//! it is absent (PVZ_MAIN_PAK overrides the path). They drive the same
//! `Mo3Player` the app feeds into kira, checking the note/effect stream that
//! reaches the audio backend; no audio device is opened.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pvz_audio::{tune_plan, Mo3Event, Mo3Player, MusicFile, MusicTune};
use pvz_mo3::{parse_module, Module};

const XOR: u8 = 0xF7;
const ENC_MO3: [u8; 3] = [b'M' ^ XOR, b'O' ^ XOR, b'3' ^ XOR];

fn pak_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PVZ_MAIN_PAK") {
        let p = PathBuf::from(p);
        return p.exists().then_some(p);
    }
    ["main.pak", "../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(Path::to_path_buf)
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn find_mo3_starts(raw: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = find_sub(&raw[i..], &ENC_MO3) {
        let off = i + rel;
        let ver = raw[off + 3] ^ XOR;
        if ver <= 5 {
            let ms = u32::from_le_bytes([
                raw[off + 4] ^ XOR,
                raw[off + 5] ^ XOR,
                raw[off + 6] ^ XOR,
                raw[off + 7] ^ XOR,
            ]);
            if ms > 422 && ms < 0x2000_0000 {
                out.push(off);
            }
        }
        i = off + 1;
    }
    out.sort_unstable();
    out
}

fn mo3_sizes(raw: &[u8]) -> Vec<(String, usize)> {
    let pre = raw.len().min(4 * 1024 * 1024);
    let mut d: Vec<u8> = raw[..pre].to_vec();
    for b in d.iter_mut() {
        *b ^= XOR;
    }
    let mut off = 8usize;
    let mut sizes = Vec::new();
    for _ in 0..100_000 {
        if off + 2 > d.len() {
            break;
        }
        let flags = d[off];
        let nw = d[off + 1] as usize;
        off += 2;
        let name = String::from_utf8_lossy(&d[off..off + nw]).into_owned();
        off += nw;
        let size = i32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]]) as usize;
        off += 12;
        if name.to_ascii_lowercase().ends_with(".mo3") {
            sizes.push((name, size));
        }
        if flags & 0x80 != 0 {
            break;
        }
    }
    sizes
}

fn extract(raw: &[u8], start: usize, size: usize) -> Vec<u8> {
    let mut out = raw[start..start + size].to_vec();
    for b in out.iter_mut() {
        *b ^= XOR;
    }
    out
}

struct PakMusic {
    main: Vec<u8>,
    hihats: Vec<u8>,
}

fn pak_music() -> Option<PakMusic> {
    let raw = fs::read(pak_path()?).ok()?;
    let starts = find_mo3_starts(&raw);
    let sizes = mo3_sizes(&raw);
    let main = sizes
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().ends_with("mainmusic.mo3"))?;
    let hihats = sizes
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().ends_with("mainmusic_hihats.mo3"))?;
    let main_start = *starts.first()?;
    Some(PakMusic {
        main: extract(&raw, main_start, main.1),
        hihats: extract(&raw, main_start + main.1, hihats.1),
    })
}

#[derive(Debug, Default)]
struct Stats {
    plays: usize,
    stops: usize,
    rates: usize,
    volumes: usize,
    orders_seen: BTreeSet<usize>,
    samples_played: BTreeSet<u32>,
    min_rate: f32,
    max_rate: f32,
}

/// Play until the order list wraps around once, checking every event against
/// the module (sample exists and decodes, sane rate/volume/pan, legal loop).
fn play_one_song(module: &Module, label: &str) -> Stats {
    assert!(module.num_channels > 0, "{label}: no channels");
    assert!(!module.orders.is_empty(), "{label}: no orders");
    let max_ticks = (module.orders.len() as u64 + 2) * 64 * 60;
    let mut player = Mo3Player::new(module);
    let mut stats = Stats {
        min_rate: f32::MAX,
        max_rate: f32::MIN,
        ..Stats::default()
    };
    let mut wrapped = false;
    for _ in 0..max_ticks {
        let order_before = player.current_order();
        stats.orders_seen.insert(order_before);
        for ev in player.tick() {
            match ev {
                Mo3Event::Play {
                    channel,
                    sample,
                    playback_rate,
                    volume,
                    pan,
                    loop_start,
                    loop_end,
                } => {
                    stats.plays += 1;
                    stats.samples_played.insert(sample);
                    assert!(
                        channel < module.num_channels as usize,
                        "{label}: bad channel"
                    );
                    let Some(s) = module.samples.get(sample as usize) else {
                        panic!("{label}: play references missing sample {sample}");
                    };
                    let pcm = s.data.as_ref().expect("played sample has PCM");
                    assert!(!pcm.is_empty(), "{label}: sample {sample} has no waveform");
                    assert!(s.c5_speed > 0, "{label}: sample {sample} has no C5 speed");
                    assert!(
                        playback_rate.is_finite() && playback_rate > 0.0,
                        "{label}: bad rate {playback_rate}"
                    );
                    stats.min_rate = stats.min_rate.min(playback_rate);
                    stats.max_rate = stats.max_rate.max(playback_rate);
                    assert!(
                        (0.0..=1.0).contains(&volume),
                        "{label}: volume {volume} out of range"
                    );
                    assert!(
                        (-1.0..=1.0).contains(&pan),
                        "{label}: pan {pan} out of range"
                    );
                    if loop_end > loop_start {
                        assert!(
                            loop_end <= s.length,
                            "{label}: sample {sample} loop end {loop_end} past length {}",
                            s.length
                        );
                    }
                }
                Mo3Event::Rate {
                    channel,
                    playback_rate,
                } => {
                    assert!(
                        channel < module.num_channels as usize,
                        "{label}: bad channel"
                    );
                    assert!(playback_rate.is_finite() && playback_rate > 0.0);
                    stats.rates += 1;
                }
                Mo3Event::Volume { channel, volume } => {
                    assert!(
                        channel < module.num_channels as usize,
                        "{label}: bad channel"
                    );
                    assert!(
                        (0.0..=1.0).contains(&volume),
                        "{label}: volume {volume} out of range"
                    );
                    stats.volumes += 1;
                }
                Mo3Event::Stop { channel } => {
                    assert!(
                        channel < module.num_channels as usize,
                        "{label}: bad channel"
                    );
                    stats.stops += 1;
                }
            }
        }
        let order_after = player.current_order();
        if order_after < order_before {
            wrapped = true;
            break;
        }
    }
    assert!(
        wrapped,
        "{label}: the song did not wrap back to its restart position"
    );
    stats
}

/// The XM samples name their recorded pitch; a C5-named sample must report a
/// C-5 speed close to its 44.1 kHz recording rate after the finetune and
/// transpose are folded in (the raw MO3 fields are 228 and 28 for this sample).
#[test]
fn real_main_music_sample_rates_are_hertz() {
    let Some(pak) = pak_music() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let module = parse_module(&pak.main).expect("parse mainmusic.mo3");
    let piano_c5 = module
        .samples
        .iter()
        .find(|s| s.name.contains("pianoc5"))
        .expect("pianoc5 sample");
    assert!(
        (43_000..=45_000).contains(&piano_c5.c5_speed),
        "pianoc5 C5 speed is {}, expected about 44.1 kHz",
        piano_c5.c5_speed
    );
    for (i, s) in module.samples.iter().enumerate().skip(1) {
        if s.data.as_ref().is_some_and(|d| !d.is_empty()) {
            assert!(
                (1_000..=400_000).contains(&s.c5_speed),
                "sample {i} ({:?}) has an implausible C5 speed {}",
                s.name,
                s.c5_speed
            );
        }
    }
}

#[test]
fn real_main_music_playback_is_sane() {
    let Some(pak) = pak_music() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let module = parse_module(&pak.main).expect("parse mainmusic.mo3");
    let stats = play_one_song(&module, "mainmusic");
    eprintln!(
        "mainmusic: orders={} plays={} stops={} rates={} volumes={} samples_played={} rate_range=[{:.4},{:.4}]",
        module.orders.len(),
        stats.plays,
        stats.stops,
        stats.rates,
        stats.volumes,
        stats.samples_played.len(),
        stats.min_rate,
        stats.max_rate,
    );
    assert!(stats.plays > 0, "mainmusic produced no notes");
    // The module loops through PositionJump well before the end of the
    // order list (the tail holds the other tunes), so only require a real
    // stretch of orders, not all of them.
    assert!(
        stats.orders_seen.len() >= 8,
        "mainmusic played only {} orders before looping",
        stats.orders_seen.len()
    );
    assert!(
        stats.samples_played.len() > 10,
        "mainmusic only played {} distinct samples",
        stats.samples_played.len()
    );
    // Real notes span several octaves; rates outside this band mean the pitch
    // reference or the note map is wrong.
    assert!(stats.min_rate >= 0.2, "min rate {} too low", stats.min_rate);
    assert!(
        stats.max_rate <= 20.0,
        "max rate {} too high",
        stats.max_rate
    );
}

#[test]
fn real_hihats_playback_is_sane() {
    let Some(pak) = pak_music() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let module = parse_module(&pak.hihats).expect("parse mainmusic_hihats.mo3");
    let stats = play_one_song(&module, "hihats");
    eprintln!(
        "hihats: orders={} plays={} stops={} rates={} volumes={} samples_played={} rate_range=[{:.4},{:.4}]",
        module.orders.len(),
        stats.plays,
        stats.stops,
        stats.rates,
        stats.volumes,
        stats.samples_played.len(),
        stats.min_rate,
        stats.max_rate,
    );
    assert!(stats.plays > 0, "hihats produced no notes");
    assert!(
        stats.orders_seen.len() >= 8,
        "hihats played only {} orders before looping",
        stats.orders_seen.len()
    );
    // The hihats samples carry their own transpose/finetune; every real
    // sample still has to land on a plausible C-5 rate in Hz.
    for (i, s) in module.samples.iter().enumerate().skip(1) {
        if s.data.as_ref().is_some_and(|d| !d.is_empty()) {
            assert!(
                (1_000..=100_000).contains(&s.c5_speed),
                "hihats sample {i} ({:?}) has an implausible C5 speed {}",
                s.name,
                s.c5_speed
            );
        }
    }
}

#[test]
fn start_order_picks_the_tune_segment() {
    let Some(pak) = pak_music() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let module = parse_module(&pak.main).expect("parse mainmusic.mo3");
    // ref: tune_plan(MusicTune::NightMist) main_start_order = 0x30, drums = 0x5C
    assert_eq!(Mo3Player::new_at(&module, 0x30).current_order(), 0x30);
    assert_eq!(Mo3Player::new_at(&module, 0x5C).current_order(), 0x5C);
}

/// Every level tune's `tune_plan` start order is a segment with playable notes
/// in the real mainmusic.mo3 (ref: Music::PlayMusic, Music.cpp:265-377).
#[test]
fn every_level_tune_starts_with_playable_notes() {
    let Some(pak) = pak_music() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let module = parse_module(&pak.main).expect("parse mainmusic.mo3");
    let tunes = [
        MusicTune::DayGrasswalk,
        MusicTune::NightMoongrains,
        MusicTune::PoolWateryGraves,
        MusicTune::FogRigorMormist,
        MusicTune::RoofGrazeTheRoof,
        MusicTune::ChooseYourSeeds,
        MusicTune::TitleCrazyDaveMainTheme,
        MusicTune::ZenGarden,
        MusicTune::PuzzleCerebrawl,
        MusicTune::MinigameLoonboon,
        MusicTune::Conveyer,
        MusicTune::FinalBossBrainiacManiac,
    ];
    for tune in tunes {
        let plan = tune_plan(tune, -1, -1);
        assert_eq!(plan.main_file, MusicFile::MainMusic, "{tune:?}");
        let mut p = Mo3Player::new_at(&module, plan.main_start_order as usize);
        let mut plays = 0usize;
        for _ in 0..4000 {
            for e in p.tick() {
                if matches!(e, Mo3Event::Play { .. }) {
                    plays += 1;
                }
            }
        }
        assert!(
            plays > 0,
            "{tune:?} has no notes at order {:#x}",
            plan.main_start_order
        );
    }
    // The night drum stream starts at 0x5C with nothing to play; the burst
    // jumps it to order 76 or 77 (Music.cpp:523), which carry the drum content.
    for order in [76usize, 77] {
        let mut drums = Mo3Player::new_at(&module, order);
        let mut plays = 0usize;
        for _ in 0..4000 {
            for e in drums.tick() {
                if matches!(e, Mo3Event::Play { .. }) {
                    plays += 1;
                }
            }
        }
        assert!(plays > 0, "night drum content at order {order} is silent");
    }
}

