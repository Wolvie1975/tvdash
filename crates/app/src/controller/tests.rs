use super::playback::{decoder_hint, should_prompt_credits};
use super::server::graph_path;
use super::sites::safe_to_delete;
use tvdash_media::plex::Marker;

#[test]
fn credits_prompt_triggers_once_at_marker_start() {
    let m = vec![
        Marker { kind: "intro".into(), start_time_offset: 10_000, end_time_offset: 50_000 },
        Marker { kind: "credits".into(), start_time_offset: 1_200_000, end_time_offset: 1_260_000 },
    ];
    assert!(!should_prompt_credits(0, &[], false));
    assert!(!should_prompt_credits(1_199_999, &m, false));
    assert!(should_prompt_credits(1_200_000, &m, false));
    assert!(should_prompt_credits(1_230_000, &m, false));
    assert!(!should_prompt_credits(1_230_000, &m, true));
}

#[test]
fn graph_paths_map_samples_to_the_viewbox() {
    assert_eq!(graph_path(&[], 100.0), "");
    assert_eq!(graph_path(&[0.0, 100.0], 100.0), "M 0.0 100.0 L 300.0 0.0");
    assert_eq!(graph_path(&[5.0], 10.0), "M 0.0 50.0");
}

#[test]
fn decoder_failure_hint() {
    let h = decoder_hint("vd", "Failed to initialize a decoder for codec 'hevc'.").unwrap();
    assert!(h.starts_with("mpv can't decode hevc video, so there's no picture."), "{h}");
    assert!(h.contains("ffmpeg-free"));
    // OpenH264 starts, then fails on each frame of a High-profile file.
    let h = decoder_hint("ffmpeg/video", "libopenh264: DecodeFrame failed").unwrap();
    assert!(h.starts_with("mpv can't decode this video"), "{h}");
    assert!(decoder_hint("vd", "Error while decoding frame (hardware decoding)!").is_some());
    assert!(decoder_hint("ad", "Failed to initialize a decoder for codec 'eac3'.").unwrap().contains("no sound"));
    assert_eq!(decoder_hint("vd", "Something else"), None);
    assert_eq!(decoder_hint("cplayer", "Error while decoding frame"), None);
}
use std::path::Path;

#[test]
#[cfg(unix)]
fn profile_delete_guard() {
    let home = Some(Path::new("/home/me"));
    assert!(safe_to_delete(Path::new("/home/me/.local/share/tvdash/browser"), home));
    assert!(safe_to_delete(Path::new("/tmp/tvdash-e2e/x/profile"), home));
    for bad in ["/", "/tmp", "/home", "/home/me", "relative/path/that/is/deep"] {
        assert!(!safe_to_delete(Path::new(bad), home), "{bad}");
    }
}

#[test]
#[cfg(windows)]
fn profile_delete_guard() {
    let home = Some(Path::new(r"C:\Users\me"));
    assert!(safe_to_delete(Path::new(r"C:\Users\me\AppData\Local\tvdash\browser"), home));
    for bad in [r"C:\", r"C:\Users", r"C:\Users\me", r"relative\path\that\is\deep", "/home/me/x/y"] {
        assert!(!safe_to_delete(Path::new(bad), home), "{bad}");
    }
}
