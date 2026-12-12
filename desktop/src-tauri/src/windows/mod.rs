use tauri::{AppHandle, Manager};

/// Transitions smoothly from Main Window to Floating Mini Player without touching the Audio Engine.
pub fn show_mini_player(app: &AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }
    if let Some(mini) = app.get_webview_window("mini") {
        let _ = mini.set_always_on_top(true);
        let _ = mini.set_skip_taskbar(true);
        let _ = mini.show();
        let _ = mini.set_focus();
    }
    Ok(())
}

/// Restores Main Window and hides Floating Mini Player, keeping Playback State intact.
pub fn restore_main_window(app: &AppHandle) -> Result<(), String> {
    if let Some(mini) = app.get_webview_window("mini") {
        let _ = mini.hide();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
    Ok(())
}
