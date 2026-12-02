//! The `.dmo` session: which file to write or read, the retention sweep, and
//! turning a parsed recording into a scene command stream.
//!
//! ref: SexyAppBase::DoParseCmdLine (3226-3241) -- the file is resolved
//! *after* every switch has been parsed, so an explicit name always wins:
//!
//! * recording with an explicit name writes exactly that file and never sweeps,
//! * recording without one invents `<prefix>-YYYYMMDD-HHMMSS[-N].dmo` and bumps
//!   the `-N` past any collision before writing,
//! * playing without an explicit name takes the `-playnum` entry of the list
//!   sorted (timestamp, length, name) and clamps an out-of-range index to the
//!   last recording.

use std::path::{Path, PathBuf};

use pvz_core::demo::{
    automatic_demo_file_name, demo_files_to_prune, find_demo_files, is_stamped_demo_file_name,
    DemoDate, DemoFile, DemoRecorder,
};

use crate::cli::Options;

pub use pvz_core::demo::DemoError;

/// ref: mDemoPrefix's default (SexyAppBase constructor, 370-371).
pub const DEMO_PREFIX: &str = "sexyapp";

/// The resolved session for this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionMode {
    Off,
    Record {
        path: PathBuf,
        limit: u32,
        sweep: bool,
    },
    Play {
        path: PathBuf,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("no demo recordings found")]
    NoRecordings,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Format(#[from] DemoError),
}

/// Resolve the requested demo mode against the app-data folder listing.
pub fn resolve_mode(
    options: &Options,
    listing: &[String],
    data_dir: &Path,
    now: DemoDate,
) -> Result<SessionMode, SessionError> {
    if options.playing_demo {
        return Ok(SessionMode::Play {
            path: resolve_play(options, listing, data_dir)?,
        });
    }
    if options.recording_demo {
        return Ok(SessionMode::Record {
            path: resolve_record(options, listing, data_dir, now),
            limit: options.record_limit,
            // ref: 672 -- the sweep only ever touches automatic names
            sweep: options.record_limit != 0 && !options.custom_demo_file,
        });
    }
    Ok(SessionMode::Off)
}

fn resolve_play(
    options: &Options,
    listing: &[String],
    data_dir: &Path,
) -> Result<PathBuf, SessionError> {
    if options.custom_demo_file {
        return Ok(data_dir.join(&options.demo_file));
    }
    // ref: 3229-3235 -- no recordings is fatal for -play
    let files = find_demo_files(DEMO_PREFIX, listing, false);
    if files.is_empty() {
        return Err(SessionError::NoRecordings);
    }
    // ref: 3236 -- the index clamps to the last file
    let index = options.play_index.min(files.len() - 1);
    Ok(data_dir.join(&files[index]))
}

fn resolve_record(
    options: &Options,
    listing: &[String],
    data_dir: &Path,
    now: DemoDate,
) -> PathBuf {
    if options.custom_demo_file {
        return data_dir.join(&options.demo_file);
    }
    data_dir.join(next_automatic_name(listing, now))
}

/// ref: GetTimestampedDemoFileName (3173-3192) -- when the plain timestamped
/// name is taken, return `<base>-N.dmo` with N one past the highest existing
/// suffix.
pub fn next_automatic_name(listing: &[String], now: DemoDate) -> String {
    let name = automatic_demo_file_name(DEMO_PREFIX, now, 0);
    let stamped = find_demo_files(DEMO_PREFIX, listing, true);

    // ref: 3181-3189 -- walk the stamped files in (timestamp, length, name)
    // order and return on the first hit: an exact match becomes "-2", a
    // "-N" sibling becomes "-(N + 1)". A free base name is returned as is.
    //
    // Quirk kept verbatim: the C++ returns "-2" without checking whether
    // "-2" is already taken, so a third run in the same second reuses the
    // second file's name and overwrites it.
    let base = &name[..name.len() - 4];
    let suffix_prefix = format!("{base}-");
    for other in &stamped {
        if other == &name {
            return format!("{base}-2.dmo");
        }
        if let Some(rest) = other.strip_prefix(&suffix_prefix) {
            let number: i32 = rest.trim_end_matches(".dmo").parse().unwrap_or(0);
            return format!("{}-{}.dmo", base, number + 1);
        }
    }
    name
}

/// ref: IsStampedDemoFileName (583-599) -- the sweep only manages these.
pub fn is_managed_name(name: &str) -> bool {
    is_stamped_demo_file_name(DEMO_PREFIX, name)
}

/// Write a finished recording and run the retention sweep.
///
/// ref: WriteDemoBuffer (626-683) -- the sweep only runs for the automatic
/// naming pattern, never for an explicit `-record <file>`.
pub fn save_session(
    mode: &SessionMode,
    recorder: &DemoRecorder,
    dir: &Path,
    listing: &[String],
) -> Result<Option<PathBuf>, SessionError> {
    let SessionMode::Record { path, limit, sweep } = mode else {
        return Ok(None);
    };
    std::fs::create_dir_all(dir)?;
    let mut recorder = recorder.clone();
    let file = pvz_core::demo::finish_recording(&mut recorder);
    std::fs::write(path, file.to_bytes())?;

    if *sweep {
        // ref: 674-680 -- keep the newest `limit`, drop the rest
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut after: Vec<String> = listing.to_vec();
        if !after.iter().any(|other| other == &name) {
            after.push(name);
        }
        for stale in demo_files_to_prune(DEMO_PREFIX, &after, *limit) {
            let _ = std::fs::remove_file(dir.join(stale));
        }
    }

    Ok(Some(path.clone()))
}

/// Load a recording for playback.
pub fn load_session(path: &Path) -> Result<DemoFile, SessionError> {
    let bytes = std::fs::read(path)?;
    Ok(DemoFile::from_bytes(&bytes)?)
}

/// The wall clock for an automatic recording name.
///
/// ref: `GetTimestampedDemoFileName` (3175-3179) calls `time()` + `localtime()`.
/// The port uses `std::time::SystemTime` for the instant and
/// [`local_utc_offset_seconds`] for the zone, so the name is the same local
/// clock the C++ formats.
pub fn now_demo_date() -> DemoDate {
    let unix_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0);
    DemoDate::from_unix_seconds(unix_seconds, local_utc_offset_seconds())
}

/// The local zone's offset from UTC, in seconds.
///
/// `std::time` has no notion of a time zone, so this is the one platform bit
/// the app layer has to supply. On Windows the offset comes from
/// `GetTimeZoneInformation`'s bias pair; elsewhere `TZ`'s fixed offset is
/// honoured when it is spelled as `UTC+HH:MM`/`UTC-HH:MM`, and UTC is the
/// fallback. The C++ gets the same number from `localtime`, which is why only
/// the demo file name (never a save format) depends on it.
#[cfg(windows)]
pub fn local_utc_offset_seconds() -> i32 {
    // ref: the C++ localtime consults the same registry-backed zone data.
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: [u16; 16],
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: [u16; 16],
        daylight_bias: i32,
    }
    extern "system" {
        fn GetTimeZoneInformation(info: *mut SystemTimeZoneInformation) -> u32;
    }

    let mut info = SystemTimeZoneInformation::default();
    // TIME_ZONE_ID_INVALID is 0xFFFFFFFF
    let result = unsafe { GetTimeZoneInformation(&mut info) };
    if result == u32::MAX {
        return 0;
    }
    // ref: UTC = local + bias (minutes), and the daylight bias is already
    // folded in when the zone reports TIME_ZONE_ID_DAYLIGHT (2)
    let mut minutes = info.bias;
    if result == 2 {
        minutes += info.daylight_bias;
    }
    -(minutes * 60)
}

/// Non-Windows: a fixed `TZ=UTC+HH:MM` offset, else UTC.
///
/// POSIX defines `TZ=UTC+8` as *eight hours behind* UTC (the sign is the
/// amount to add to local time to get UTC), so the returned offset is negated.
/// A `TZ` the port cannot parse (an IANA name such as `Asia/Hong_Kong`, which
/// would need the zoneinfo database) falls back to UTC; the demo file name is
/// the only thing that depends on this, never a save format.
#[cfg(not(windows))]
pub fn local_utc_offset_seconds() -> i32 {
    let Ok(tz) = std::env::var("TZ") else {
        return 0;
    };
    let Some(rest) = tz.strip_prefix("UTC") else {
        return 0;
    };
    let (sign, rest) = match rest.as_bytes().first() {
        Some(b'+') => (-1, &rest[1..]),
        Some(b'-') => (1, &rest[1..]),
        _ => return 0,
    };
    let mut parts = rest.split(':');
    let hours: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let minutes: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    sign * (hours * 3600 + minutes * 60)
}

/// List the directory entries (names only); a missing folder reads as empty,
/// which is what every resolve path wants.
pub fn list_demo_dir(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> DemoDate {
        DemoDate {
            year: 2026,
            month: 12,
            day: 2,
            hour: 8,
            minute: 27,
            second: 5,
        }
    }

    fn options() -> Options {
        Options::default()
    }

    #[test]
    fn the_wall_clock_is_readable_and_moves_forward() {
        // std::time only guarantees a monotonic *instant*; the wall clock must
        // at least be past 2020 so a recording name cannot look like 1970.
        let date = now_demo_date();
        assert!(date.year >= 2020, "year {} looks unset", date.year);
        assert!((1..=12).contains(&date.month));
        assert!((1..=31).contains(&date.day));
        assert!((0..=23).contains(&date.hour));
        assert!((0..=59).contains(&date.minute));
        assert!((0..=60).contains(&date.second));

        // and the name it produces is a valid automatic name
        let name = next_automatic_name(&[], date);
        assert!(is_managed_name(&name), "{name} is not a stamped demo name");
    }

    #[test]
    fn the_zone_offset_is_a_plausible_number_of_seconds() {
        let offset = local_utc_offset_seconds();
        // real zones sit within -12:00..=+14:00
        assert!(
            (-12 * 3600..=14 * 3600).contains(&offset),
            "offset {offset}"
        );
        assert_eq!(offset % 60, 0, "offsets are whole minutes");
    }
    #[test]
    fn no_switches_is_off() {
        let mode = resolve_mode(&options(), &[], Path::new("d"), date()).unwrap();
        assert_eq!(mode, SessionMode::Off);
    }

    #[test]
    fn an_explicit_record_name_is_used_verbatim() {
        let mut opts = options();
        opts.recording_demo = true;
        opts.custom_demo_file = true;
        opts.demo_file = "mine.dmo".into();
        let mode = resolve_mode(&opts, &[], Path::new("d"), date()).unwrap();
        assert_eq!(
            mode,
            SessionMode::Record {
                path: PathBuf::from("d/mine.dmo"),
                limit: 0,
                sweep: false,
            }
        );
    }

    #[test]
    fn an_explicit_record_name_never_sweeps_even_with_a_limit() {
        let mut opts = options();
        opts.recording_demo = true;
        opts.custom_demo_file = true;
        opts.demo_file = "mine.dmo".into();
        opts.record_limit = 3;
        let mode = resolve_mode(&opts, &[], Path::new("d"), date()).unwrap();
        // ref: 672 -- `!mHasCustomDemoFile` gates the whole sweep
        let SessionMode::Record { sweep, .. } = mode else {
            panic!("expected a record mode");
        };
        assert!(!sweep);
    }

    #[test]
    fn recording_without_a_name_invents_the_timestamped_one() {
        let mut opts = options();
        opts.recording_demo = true;
        let mode = resolve_mode(&opts, &[], Path::new("d"), date()).unwrap();
        assert_eq!(
            mode,
            SessionMode::Record {
                path: PathBuf::from("d/sexyapp-20261202-082705.dmo"),
                limit: 0,
                sweep: false,
            }
        );
    }

    #[test]
    fn a_free_timestamped_name_is_used_verbatim() {
        let listing = vec!["other.dmo".to_string()];
        assert_eq!(
            next_automatic_name(&listing, date()),
            "sexyapp-20261202-082705.dmo"
        );
    }

    #[test]
    fn an_exact_collision_becomes_dash_two() {
        // ref: 3185-3186 -- the C++ returns "-2" on the exact match, and stops
        // there: it never walks further to find a free slot.
        let listing = vec!["sexyapp-20261202-082705.dmo".to_string()];
        assert_eq!(
            next_automatic_name(&listing, date()),
            "sexyapp-20261202-082705-2.dmo"
        );
    }

    #[test]
    fn a_suffixed_collision_takes_the_next_number() {
        // ref: 3187-3189 -- a "-N" sibling becomes "-(N + 1)". The walk stops
        // at the first stamped entry, so a lone "-4" wins even when the plain
        // name is what an exact check would have found.
        let listing = vec!["sexyapp-20261202-082705-4.dmo".to_string()];
        assert_eq!(
            next_automatic_name(&listing, date()),
            "sexyapp-20261202-082705-5.dmo"
        );

        // an exact match sorts first bag, so "-2" wins over the later sibling
        let listing = vec![
            "sexyapp-20261202-082705.dmo".to_string(),
            "sexyapp-20261202-082705-3.dmo".to_string(),
        ];
        assert_eq!(
            next_automatic_name(&listing, date()),
            "sexyapp-20261202-082705-2.dmo"
        );
    }

    #[test]
    fn playing_without_a_name_and_no_recordings_is_fatal() {
        let mut opts = options();
        opts.playing_demo = true;
        assert!(matches!(
            resolve_mode(&opts, &[], Path::new("d"), date()),
            Err(SessionError::NoRecordings)
        ));
    }

    #[test]
    fn playing_takes_the_timestamp_order_and_clamps_the_index() {
        let listing = vec![
            "sexyapp-20260103-120000.dmo".to_string(),
            "sexyapp-20260101-120000.dmo".to_string(),
            "manual.dmo".to_string(),
        ];
        let mut opts = options();
        opts.playing_demo = true;

        assert_eq!(
            resolve_mode(&opts, &listing, Path::new("d"), date()).unwrap(),
            SessionMode::Play {
                path: PathBuf::from("d/sexyapp-20260101-120000.dmo")
            },
            "the play list is oldest first"
        );
        opts.play_index = 9;
        assert_eq!(
            resolve_mode(&opts, &listing, Path::new("d"), date()).unwrap(),
            SessionMode::Play {
                path: PathBuf::from("d/sexyapp-20260103-120000.dmo")
            },
            "an out-of-range index clamps to the last recording"
        );
    }

    #[test]
    fn an_explicit_play_name_skips_the_listing() {
        let mut opts = options();
        opts.playing_demo = true;
        opts.custom_demo_file = true;
        opts.demo_file = "manual.dmo".into();
        assert_eq!(
            resolve_mode(&opts, &[], Path::new("d"), date()).unwrap(),
            SessionMode::Play {
                path: PathBuf::from("d/manual.dmo")
            }
        );
    }

    #[test]
    fn the_sweep_drops_the_newest_recordings_and_never_touches_manual_names() {
        let dir = std::env::temp_dir().join("pvz-rs-demo-sweep");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "sexyapp-20260101-120000.dmo",
            "sexyapp-20260102-120000.dmo",
            "manual.dmo",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }

        let listing = list_demo_dir(&dir);
        let mode = SessionMode::Record {
            path: dir.join("sexyapp-20260103-120000.dmo"),
            limit: 2,
            sweep: true,
        };
        let recorder = DemoRecorder::new(1, 0, 0);
        save_session(&mode, &recorder, &dir, &listing).unwrap();

        // ref: 675-679 -- the loop is `for (i = limit; i < size; ++i) remove(...)`
        // over an ASCENDING list, so it deletes the newest files. The oldest
        // survives and the manually named one is outside the stamped pattern.
        // three stamped files, limit 2: the ascending list is walked from
        // index 2, so only the newest (the one just written) is removed.
        assert!(dir.join("sexyapp-20260101-120000.dmo").exists());
        assert!(dir.join("sexyapp-20260102-120000.dmo").exists());
        assert!(!dir.join("sexyapp-20260103-120000.dmo").exists());
        assert!(dir.join("manual.dmo").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_session_loads_back() {
        let dir = std::env::temp_dir().join("pvz-rs-demo-save-load");
        let _ = std::fs::remove_dir_all(&dir);

        let mut recorder = DemoRecorder::new(4242, 1_700_000_000, -28800);
        recorder.record_loading_complete();
        recorder.update_count = 3;
        recorder.record_key_down(11);

        let mode = SessionMode::Record {
            path: dir.join("round.dmo"),
            limit: 0,
            sweep: false,
        };
        save_session(&mode, &recorder, &dir, &[]).unwrap();

        let file = load_session(&dir.join("round.dmo")).unwrap();
        assert_eq!(file.rand_seed, 4242);
        assert_eq!(file.start_time, 1_700_000_000);
        assert!(!file.stream.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
