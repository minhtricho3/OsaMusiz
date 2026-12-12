pub mod audio;
pub mod commands;
pub mod database;
pub mod discord;
pub mod models;
pub mod providers;
pub mod windows;

use crate::audio::AudioEngine;
use crate::commands::AppState;
use crate::database::Database;
use crate::discord::DiscordRpc;
use crate::providers::local::LocalMusicProvider;
use crate::providers::soundcloud::SoundCloudProvider;
use crate::providers::youtube::YouTubeMusicProvider;
use std::sync::Arc;
use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db = Arc::new(Database::open().expect("Failed to initialize OsaMusiz database"));
    let audio = AudioEngine::new();
    let local_provider = LocalMusicProvider::new(Arc::clone(&db));
    let soundcloud_provider = SoundCloudProvider::new(Arc::clone(&db));
    let youtube_provider = YouTubeMusicProvider::new(Arc::clone(&db));

    // Apply persisted audio settings on startup
    let settings = db.get_settings();
    audio.set_eq(settings.eq_enabled, settings.eq_bands, settings.bass_boost);
    audio.set_crossfade(settings.crossfade_secs);
    audio.set_visualizer(settings.visualizer_enabled);
    audio.set_output_device(settings.output_device.clone());
    if let Some((_track_id, _pos, vol)) = db.get_resume_state() {
        audio.set_volume(vol);
    }

    let discord = Arc::new(DiscordRpc::new(settings.discord_rpc_enabled));

    let app_state = Arc::new(AppState {
        db: Arc::clone(&db),
        audio: Arc::clone(&audio),
        local_provider: Arc::clone(&local_provider),
        soundcloud_provider: Arc::clone(&soundcloud_provider),
        youtube_provider: Arc::clone(&youtube_provider),
        discord,
    });

    // Auto-advance to next track when current track finishes
    let state_for_end = Arc::clone(&app_state);
    audio.set_on_track_ended(move || {
        let st = Arc::clone(&state_for_end);
        tauri::async_runtime::spawn(async move {
            if let Some((_idx, next)) = st.audio.next_track_candidate(false) {
                let _ = st.resolve_and_play(next, 0).await;
            }
        });
    });

    let state_for_window = Arc::clone(&app_state);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            audio.attach_app(handle.clone());
            local_provider.start_watching(handle);
            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Resized(_) => {
                        if let Ok(true) = window.is_minimized() {
                            let settings = state_for_window.db.get_settings();
                            if settings.minimize_to_mini {
                                let _ = windows::show_mini_player(window.app_handle());
                            }
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        let snap = state_for_window.audio.snapshot();
                        state_for_window.db.save_resume_state(
                            snap.current_track.as_ref().map(|t| t.id.as_str()),
                            snap.current_position_ms,
                            snap.volume,
                        );
                        state_for_window.audio.stop();
                        // Close mini player too if open
                        if let Some(mini) = window.app_handle().get_webview_window("mini") {
                            let _ = mini.close();
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_playback_state,
            commands::play_track,
            commands::play_queue_index,
            commands::pause_playback,
            commands::resume_playback,
            commands::toggle_play_pause,
            commands::stop_playback,
            commands::seek_playback,
            commands::next_track,
            commands::previous_track,
            commands::set_volume,
            commands::set_shuffle,
            commands::set_repeat_mode,
            commands::add_to_queue,
            commands::remove_from_queue,
            commands::clear_queue,
            commands::set_crossfade,
            commands::set_eq,
            commands::set_visualizer,
            commands::list_audio_devices,
            commands::set_output_device,
            commands::get_home_data,
            commands::get_tracks,
            commands::get_albums,
            commands::get_artists,
            commands::get_favorites,
            commands::toggle_favorite,
            commands::get_recently_played,
            commands::import_folder,
            commands::rescan_all_folders,
            commands::get_watched_folders,
            commands::remove_watched_folder,
            commands::get_playlists,
            commands::create_playlist,
            commands::delete_playlist,
            commands::get_playlist_tracks,
            commands::add_track_to_playlist,
            commands::remove_track_from_playlist,
            commands::search_music,
            commands::search_soundcloud_next,
            commands::get_recent_searches,
            commands::clear_recent_searches,
            commands::get_track_lyrics,
            commands::get_soundcloud_auth_status,
            commands::start_soundcloud_login,
            commands::disconnect_soundcloud,
            commands::test_server_connection,
            commands::get_server_status,
            commands::server_register,
            commands::server_login,
            commands::server_logout,
            commands::server_start_google_login,
            commands::server_poll_google_login,
            commands::server_change_username,
            commands::server_change_password,
            commands::server_request_email_change,
            commands::server_confirm_email_change,
            commands::server_setup_2fa,
            commands::server_enable_2fa,
            commands::server_disable_2fa,
            commands::server_sync_push,
            commands::server_sync_pull,
            commands::get_settings,
            commands::save_settings,
            commands::update_discord_presence,
            commands::clear_artwork_cache,
            commands::get_cache_stats,
            commands::enter_mini_player,
            commands::exit_mini_player,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OsaMusiz");
}
