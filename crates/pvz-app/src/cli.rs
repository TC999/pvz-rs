//! Command-line parsing: a clean-room port of `SexyAppBase::DoParseCmdLine`
//! and `SexyAppBase::HandleCmdLineParam` (SexyAppBase.cpp:3194-3315).
//!
//! The C++ keeps the switches as **independent state**, not as one enum:
//! `mPlayingDemoBuffer`, `mRecordingDemoBuffer`, `mHasCustomDemoFile`,
//! `mDemoFileName`, `mDemoPlayIndex` and `mDemoRecordFileLimit`. That is
//! load-bearing, because `-record mine.dmo -recnum 3` must keep the explicit
//! file while `-record` with no value must fall back to a generated name.
//! The struct below mirrors those fields one for one.
//!
//! Rules reproduced from the C++:
//!
//! * a value is either inline (`-play=x`) or the next argv entry, but the next
//!   entry is only taken when the switch is in the value-taking set
//!   (`ParamTakesValue`) **and** the entry does not itself start with `-`,
//!   so `-resdir -save` leaves `-resdir` without a value and then reports
//!   `-save` as the invalid parameter;
//! * `-play`/`-playnum` re-define the whole play request on every occurrence
//!   (custom file cleared, index reset), so the last one wins;
//! * `-playnum n` is 1-based and clamps to 1, i.e. the stored index is
//!   `max(n, 1) - 1`;
//! * `-recnum n` defaults to 5 when `n <= 0` and only ever writes the limit;
//! * an empty path value is kept as "no override", which is what the C++ `
//!   mCustomSaveDir.empty()` checks end up doing;
//! * an unknown parameter is fatal, which also means a negative number must be
//!   written inline (`-playnum=-4`): as a bare `-4` entry it starts with '-' and
//!   is rejected as an unknown switch, exactly like the C++.
//!
//! The port also accepts a bare `*.pak` path (this repository launches the
//! binary from a checkout, where the C++ expects `-resdir`).

use std::path::PathBuf;

/// The set of switches that take a value (ref: ParamTakesValue, 3194-3200).
const VALUE_PARAMS: [&str; 8] = [
    "-play", "-playnum", "-record", "-recnum", "-resdir", "-savedir", "-level", "-mode",
];

/// The parsed command line. Field-for-field the C++ demo state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// ref: -resdir — where `main.pak` and `properties/` live
    pub resource_dir: Option<PathBuf>,
    /// ref: -savedir — overrides the OS app-data folder
    pub save_dir: Option<PathBuf>,
    /// ref: mPlayingDemoBuffer
    pub playing_demo: bool,
    /// ref: mRecordingDemoBuffer
    pub recording_demo: bool,
    /// ref: mHasCustomDemoFile — an explicit file argument
    pub custom_demo_file: bool,
    /// ref: mDemoFileName
    pub demo_file: String,
    /// ref: mDemoPlayIndex — 0-based into the timestamp/name-ordered list
    pub play_index: usize,
    /// ref: mDemoRecordFileLimit — 0 keeps every recording
    pub record_limit: u32,
    /// A bare `*.pak` path (this port's shortcut for the resource file).
    pub pak: Option<PathBuf>,
    /// -debug: enable the developer hotkeys
    pub debug: bool,
    /// -level N: jump to adventure level N (needs -debug)
    pub level: Option<i32>,
    /// -mode N: GameMode number to jump to (needs -debug)
    pub mode: Option<i32>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CliError {
    #[error("invalid command line parameter: {0}")]
    InvalidParameter(String),
}

/// ref: ParamTakesValue (3194-3200)
pub fn param_takes_value(name: &str) -> bool {
    VALUE_PARAMS.contains(&name)
}

/// ref: `std::from_chars` on an integer — a malformed value is 0.
fn atoi(value: &str) -> i32 {
    value.trim().parse::<i32>().unwrap_or(0)
}

/// Parse `args`, i.e. argv without argv[0].
pub fn parse_args<I, S>(args: I) -> Result<Options, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let args: Vec<String> = args.into_iter().map(Into::into).collect();
    let mut options = Options::default();
    let mut index = 0usize;

    while index < args.len() {
        let raw = args[index].clone();
        index += 1;

        // ref: 3211-3216 — the value is split on the first '='
        let (name, inline) = match raw.split_once('=') {
            Some((name, value)) => (name.to_string(), Some(value.to_string())),
            None => (raw.clone(), None),
        };

        // ref: 3217-3220 — take the next entry only when it does not start with '-'
        let mut value = inline;
        if value.is_none() && param_takes_value(&name) && index < args.len() {
            let next = &args[index];
            if !next.starts_with('-') {
                value = Some(next.clone());
                index += 1;
            }
        }

        match name.as_str() {
            // ref: 3252-3269
            "-play" | "-playnum" => {
                options.custom_demo_file = false;
                options.play_index = 0;
                let has_value = value.as_deref().is_some_and(|v| !v.is_empty());
                if name == "-play" && has_value {
                    options.demo_file = value.clone().unwrap();
                    options.custom_demo_file = true;
                } else if name == "-playnum" {
                    let number = atoi(value.as_deref().unwrap_or(""));
                    options.play_index = number.max(1) as usize - 1;
                }
                options.playing_demo = true;
                options.recording_demo = false;
            }
            // ref: 3270-3291
            "-record" | "-recnum" => {
                if name == "-recnum" {
                    let mut number = atoi(value.as_deref().unwrap_or(""));
                    if number <= 0 {
                        number = 5;
                    }
                    options.record_limit = number as u32;
                } else {
                    options.custom_demo_file = false;
                    if let Some(file) = value.as_deref().filter(|v| !v.is_empty()) {
                        options.demo_file = file.to_string();
                        options.custom_demo_file = true;
                    }
                }
                options.recording_demo = true;
                options.playing_demo = false;
            }
            // ref: 3302-3309
            "-resdir" => {
                options.resource_dir = value.filter(|v| !v.is_empty()).map(PathBuf::from);
            }
            "-savedir" => {
                options.save_dir = value.filter(|v| !v.is_empty()).map(PathBuf::from);
            }
            "-debug" => options.debug = true,
            "-level" => options.level = value.and_then(|v| v.parse().ok()),
            "-mode" => options.mode = value.and_then(|v| v.parse().ok()),
            // this port's shortcut: a bare .pak path names the resource file
            other if other.to_ascii_lowercase().ends_with(".pak") => {
                options.pak = Some(PathBuf::from(other));
            }
            // ref: 3310-3313 — an unknown parameter pops a dialog and exits
            _ => return Err(CliError::InvalidParameter(raw)),
        }
    }

    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Options {
        parse_args(args.iter().map(|a| a.to_string())).expect("parse")
    }

    #[test]
    fn no_arguments_means_no_demo() {
        let options = parse(&[]);
        assert!(!options.playing_demo);
        assert!(!options.recording_demo);
        assert!(!options.custom_demo_file);
        assert_eq!(options.record_limit, 0);
        assert!(options.resource_dir.is_none());
        assert!(options.save_dir.is_none());
        assert!(options.pak.is_none());
    }

    #[test]
    fn inline_and_separate_values_are_equivalent() {
        assert_eq!(
            parse(&["-savedir=foo"]).save_dir,
            parse(&["-savedir", "foo"]).save_dir
        );
        assert_eq!(
            parse(&["-savedir=foo"]).save_dir,
            Some(PathBuf::from("foo"))
        );
        assert_eq!(
            parse(&["-record=custom.dmo"]).demo_file,
            parse(&["-record", "custom.dmo"]).demo_file
        );
        assert!(parse(&["-record=custom.dmo"]).custom_demo_file);
    }

    #[test]
    fn missing_and_empty_values_are_the_same_as_the_cpp() {
        // the C++ reads an empty value: -resdir leaves mResourceDir empty and
        // -savedir leaves mCustomSaveDir empty, which both mean "no override"
        let bare = parse(&["-resdir", "-savedir"]);
        assert!(bare.resource_dir.is_none());
        assert!(bare.save_dir.is_none());

        assert!(parse(&["-resdir"]).resource_dir.is_none());

        // and the switch is then reported as the unknown one
        assert_eq!(
            parse_args(["-resdir", "-nope"]),
            Err(CliError::InvalidParameter("-nope".to_string()))
        );

        // a value starting with '-' is never consumed
        let options = parse(&["-resdir", "-play"]);
        assert!(options.resource_dir.is_none());
        assert!(options.playing_demo, "-play was parsed as its own switch");
    }

    #[test]
    fn a_bare_pak_path_is_the_resource_file() {
        let options = parse(&["main.pak"]);
        assert_eq!(options.pak, Some(PathBuf::from("main.pak")));
        // the .pak test is case-insensitive on the extension
        assert_eq!(parse(&["MAIN.PAK"]).pak, Some(PathBuf::from("MAIN.PAK")));
    }

    #[test]
    fn an_unknown_switch_is_fatal() {
        assert_eq!(
            parse_args(["-bogus"]),
            Err(CliError::InvalidParameter("-bogus".to_string()))
        );
        assert_eq!(
            parse_args(["nonsense"]),
            Err(CliError::InvalidParameter("nonsense".to_string()))
        );
    }

    #[test]
    fn play_clears_a_previous_record() {
        let options = parse(&["-record=foo.dmo", "-play=bar.dmo"]);
        assert!(options.playing_demo);
        assert!(!options.recording_demo);
        assert!(options.custom_demo_file);
        assert_eq!(options.demo_file, "bar.dmo");
        assert_eq!(options.play_index, 0);
    }

    #[test]
    fn record_clears_a_previous_play() {
        let options = parse(&["-play=bar.dmo", "-record"]);
        assert!(!options.playing_demo);
        assert!(options.recording_demo);
        assert!(
            !options.custom_demo_file,
            "-record with no value falls back to a generated name"
        );
    }

    #[test]
    fn play_alone_plays_the_newest() {
        let options = parse(&["-play"]);
        assert!(options.playing_demo);
        assert!(!options.custom_demo_file);
        assert_eq!(options.demo_file, "");
        assert_eq!(options.play_index, 0);
    }

    #[test]
    fn playnum_is_one_based() {
        let options = parse(&["-playnum", "1"]);
        assert!(options.playing_demo);
        assert_eq!(options.play_index, 0);

        assert_eq!(parse(&["-playnum", "3"]).play_index, 2);
        // zero, negative and absent all clamp to the newest
        assert_eq!(parse(&["-playnum", "0"]).play_index, 0);
        assert_eq!(parse(&["-playnum=-4"]).play_index, 0);
        assert_eq!(parse(&["-playnum"]).play_index, 0);
        // a bare negative entry starts with '-' so it is its own parameter
        assert_eq!(
            parse_args(["-playnum", "-4"]),
            Err(CliError::InvalidParameter("-4".to_string()))
        );
    }

    #[test]
    fn each_play_occurrence_resets_the_index() {
        let options = parse(&["-playnum", "5", "-play", "x.dmo"]);
        assert_eq!(options.play_index, 0);
        assert_eq!(options.demo_file, "x.dmo");

        let options = parse(&["-play=X.dmo", "-playnum", "2"]);
        assert_eq!(options.play_index, 1);
        assert_eq!(
            options.demo_file, "X.dmo",
            "the C++ never clears the stored name, it only drops the custom flag"
        );
        assert!(!options.custom_demo_file);
    }

    #[test]
    fn recnum_defaults_to_five_and_keep_at_all_is_not_zero() {
        assert_eq!(parse(&["-recnum", "0"]).record_limit, 5);
        // a negative value has to be inline: a bare "-2" starts with '-'
        assert_eq!(parse(&["-recnum=-2"]).record_limit, 5);
        assert_eq!(
            parse_args(["-recnum", "-2"]),
            Err(CliError::InvalidParameter("-2".to_string()))
        );
        assert_eq!(parse(&["-recnum"]).record_limit, 5);
        assert_eq!(parse(&["-recnum", "7"]).record_limit, 7);
    }

    #[test]
    fn recnum_after_record_keeps_the_custom_file() {
        let options = parse(&["-record", "mine.dmo", "-recnum", "3"]);
        assert!(options.recording_demo);
        assert!(options.custom_demo_file);
        assert_eq!(options.demo_file, "mine.dmo");
        assert_eq!(options.record_limit, 3);
    }

    #[test]
    fn record_after_recnum_keeps_the_limit() {
        let options = parse(&["-recnum", "9", "-record"]);
        assert_eq!(options.record_limit, 9);
        assert!(
            !options.custom_demo_file,
            "-record without a value left the automatic name"
        );
        assert!(options.recording_demo);
    }

    #[test]
    fn resource_and_save_dirs_are_pathed() {
        let options = parse(&["-resdir", "game", "-savedir=saves"]);
        assert_eq!(options.resource_dir, Some(PathBuf::from("game")));
        assert_eq!(options.save_dir, Some(PathBuf::from("saves")));
    }
}
