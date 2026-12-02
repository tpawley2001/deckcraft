//! The listener's level for a playing voice: the Mute button and volume slider of the media bar
//! (issue #2533). It multiplies the clip's own volume and fades, changes the sound at once, and
//! never moves the clock.

use std::sync::Arc;
use std::time::Duration;

use deckcraft_media::{Bytes, ClipParams, Player, VoiceSpec};

use super::decode::{sine, wav};

/// RMS of the 440 Hz sine at amplitude 1/8 (0.125 / sqrt 2).
const FULL_RMS: f32 = 0.088_388;

fn playing(clip_volume: f32) -> Player {
    let b: Bytes = Arc::new(wav(48_000, 1, &sine(48_000, 0.5)));
    let mut p = Player::new(None);
    let spec = VoiceSpec { clip: ClipParams { volume: clip_volume, ..Default::default() }, looping: false, duration: 0.5, audio: true };
    p.play(1, 1, &b, spec, None);
    assert!(p.wait_loaded(1, Duration::from_secs(5)));
    p
}

/// RMS of the next 0.1 s (4800 stereo frames at 48 kHz).
fn next_rms(p: &mut Player) -> f32 {
    let mut buf = vec![0.0f32; 4800 * 2];
    p.render(&mut buf, 2, 48_000);
    (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
}

#[test]
fn a_new_voice_starts_at_full_level_unmuted() {
    let p = playing(0.5);
    assert_eq!(p.volume(1), Some((1.0, false)));
    assert_eq!(p.volume(2), None);
}

#[test]
fn the_level_multiplies_the_clip_volume() {
    let mut p = playing(0.5);
    p.set_volume(1, 0.5);
    assert_eq!(p.volume(1), Some((0.5, false)));
    let rms = next_rms(&mut p);
    assert!((rms - FULL_RMS * 0.25).abs() < 0.003, "{rms}");
}

#[test]
fn mute_silences_without_stopping_the_clock_and_unmute_restores_the_level() {
    let mut p = playing(1.0);
    p.set_volume(1, 0.5);
    p.set_muted(1, true);
    assert_eq!(p.volume(1), Some((0.5, true)));
    let rms = next_rms(&mut p);
    assert!(rms < 1e-6, "muted: {rms}");
    let pos = p.status(1).map(|s| s.position).unwrap_or(0.0);
    assert!((pos - 0.1).abs() < 1e-6, "clock kept running while muted: {pos}");
    p.set_muted(1, false);
    assert_eq!(p.volume(1), Some((0.5, false)));
    let rms = next_rms(&mut p);
    assert!((rms - FULL_RMS * 0.5).abs() < 0.003, "unmuted: {rms}");
}

#[test]
fn levels_clamp_and_unknown_voices_are_ignored() {
    let mut p = playing(1.0);
    p.set_volume(1, 1.7);
    assert_eq!(p.volume(1), Some((1.0, false)));
    p.set_volume(1, -0.3);
    assert_eq!(p.volume(1), Some((0.0, false)));
    p.set_volume(9, 0.5);
    p.set_muted(9, true);
    assert_eq!(p.volume(9), None);
}

#[test]
fn the_level_survives_pause_seek_and_resume_but_not_stop() {
    let b: Bytes = Arc::new(wav(48_000, 1, &sine(48_000, 0.5)));
    let mut p = playing(1.0);
    p.set_volume(1, 0.25);
    p.set_muted(1, true);
    p.pause(1);
    p.seek(1, 0.2);
    let spec = VoiceSpec { clip: ClipParams::default(), looping: false, duration: 0.5, audio: true };
    p.play(1, 1, &b, spec, None);
    assert_eq!(p.volume(1), Some((0.25, true)));
    p.stop(1);
    assert_eq!(p.volume(1), None);
}
