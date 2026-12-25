//! The plugin window of a hosted plugin that starts at other values than the defaults it reports, as Surge XT does (#2691).

use craft_audio::AudioBuffer;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use soundcraft_model::{ChannelFormat, Clip, FileFormat, TrackId, TrackKind};
use soundcraft_ui_egui::{Services, SoundApp};

/// The window of the test plugin, whose gain starts at 1 and reports a default of 0, on a track with a tone at 0.25.
fn plugin_window() -> (Harness<'static, SoundApp>, TrackId) {
    crate::track_preset_state::install_clap_fixture();
    let mut e = soundcraft_engine::Engine::default();
    let s = e.session_mut();
    let t = s.add_track(TrackKind::Audio, ChannelFormat::Mono, Some("Vox"));
    let tone = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 9_600]] };
    let src = soundcraft_engine::io::add_source(s, "Vox", tone, None, FileFormat::Wav);
    let id = s.new_clip_id();
    s.track_mut(t).unwrap().playlist_mut().unwrap().clips.push(Clip::audio(id, "Vox", src, 0, 0, 9_600));
    e.execute("mix.insert", &json!({"track": t.0, "slot": 0, "plugin": "clap:org.soundcraft.test.own_start"})).unwrap();
    let player = soundcraft_playback::Player::with_generations(e.session_arc(), e.state_generations(), &Default::default());
    let mut app = SoundApp::new(e, Some(player), Services::default());
    app.ui.plugin_windows = vec![(t, 0)];
    let mut h =
        Harness::builder().with_context_setup(soundcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(4);
    (h, t)
}

/// The level of the track's tone through its plugin.
fn level(h: &mut Harness<'_, SoundApp>, track: TrackId) -> f32 {
    let app = h.state_mut();
    app.run("track.commit", json!({"tracks": [track.0]})).unwrap();
    let s = app.engine.session();
    s.pool.get(s.sources.last().unwrap().id).unwrap().buffer.channels[0][4_800]
}

#[test]
fn the_grid_shows_the_value_a_hosted_plugin_runs_with() {
    let (h, _) = plugin_window();
    assert_eq!(h.get_by_role_and_label(Role::Slider, "Gain").accesskit_node().numeric_value(), Some(1.0));
}

#[test]
fn a_hosted_plugin_sounds_as_it_was_made_until_changed() {
    let (mut h, track) = plugin_window();
    let level = level(&mut h, track);
    assert!((level - 0.25).abs() < 0.01, "{level}");
}

#[test]
fn factory_default_brings_back_the_values_a_hosted_plugin_starts_with() {
    let (mut h, track) = plugin_window();
    // Half the gain, in the session and in the running plugin.
    let half: Vec<u8> = [0.5, 0.0].into_iter().flat_map(f64::to_le_bytes).collect();
    let state = soundcraft_model::b64::encode(&half);
    h.state_mut().run("mix.insert_state", json!({"track": track.0, "slot": 0, "state": state, "params": {"7": 0.5}})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().player().unwrap().capture_states()[0].2, half);
    h.get_by_label("Presets v").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "<factory default>").click();
    h.run_steps(3);
    let level = level(&mut h, track);
    assert!((level - 0.25).abs() < 0.01, "{level}");
}
