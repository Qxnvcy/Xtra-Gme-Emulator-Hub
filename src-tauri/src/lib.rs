mod commands;
mod covers;
mod db;
mod detect;
mod error;
mod extract;
mod installer;
mod intake;
mod launcher;
mod manifest;
mod paths;
mod registry;
mod scanner;
mod shortcut;
mod state;
mod systems;
mod updates;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager};

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Xtra-Gme-Emulator-Hub", true, None::<&str>)?;
    let library = MenuItem::with_id(app, "library", "Browse library", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &library, &exit])?;
    // Only a right-click does anything: it opens this menu. A left-click is ignored.
    let mut builder = TrayIconBuilder::new()
        .tooltip("Xtra-Gme-Emulator-Hub")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                launcher::show_main_window(app);
                let _ = app.emit("navigate", "home");
            }
            "library" => {
                launcher::show_main_window(app);
                let _ = app.emit("navigate", "library");
            }
            "exit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Portable hub: the folder the exe lives in. Falls back to
            // %AppData%\Xtra-Gme if that folder isn't writable.
            let exe_dir = std::env::current_exe()?
                .parent()
                .map(|p| p.to_path_buf())
                .ok_or("could not find the folder the app is running from")?;
            let fallback = app.path().data_dir()?.join("Xtra-Gme-Emulator-Hub");
            let (root, fell_back) = paths::resolve_root(&exe_dir, fallback);
            let paths = paths::Paths::new(root);
            paths.ensure()?;
            let mut db = db::Db::open(&paths.db_file())?;
            db.ensure_hub_games_folder(&paths.games().to_string_lossy())?;
            let registry = registry::Registry::load(&paths);
            app.manage(state::AppState::new(paths, db, registry, fell_back));

            // Taskbar / title-bar icon: use the large (256px) image so Windows
            // doesn't scale up a tiny 32px one.
            if let Some(w) = app.get_webview_window("main") {
                if let Ok(img) =
                    tauri::image::Image::from_bytes(include_bytes!("../icons/128x128@2x.png"))
                {
                    let _ = w.set_icon(img);
                }
            }

            // System-tray icon (the Windows "hidden icons" area): click to open
            // the hub, right-click for Open / Quit. It lets the hub keep running
            // in the background while its window is hidden during a game.
            match build_tray(app) {
                Ok(()) => app
                    .state::<state::AppState>()
                    .tray_ok
                    .store(true, std::sync::atomic::Ordering::SeqCst),
                Err(e) => eprintln!("tray icon unavailable: {e}"),
            }

            // If the Start-menu shortcut exists, keep it pointing at wherever
            // this copy of the hub now lives (the zip can be moved around).
            if shortcut::exists() {
                if let Ok(exe) = std::env::current_exe() {
                    std::thread::spawn(move || {
                        let _ = shortcut::create(&exe);
                    });
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::add_dropped,
            commands::set_game_pinned,
            commands::set_library_order,
            commands::set_pinned_order,
            commands::remove_game,
            commands::restore_game,
            commands::list_removed_games,
            commands::get_cover,
            commands::list_cover_info,
            commands::set_custom_cover,
            commands::reset_cover,
            commands::set_cover_hidden,
            commands::get_covers_auto,
            commands::set_covers_auto,
            commands::start_cover_job,
            commands::retry_covers,
            commands::get_ui_prefs,
            commands::set_ui_prefs,
            commands::get_start_menu,
            commands::set_start_menu,
            commands::get_close_on_launch,
            commands::set_close_on_launch,
            commands::open_emulator_folder,
            commands::check_emulator_updates,
            commands::open_release_page,
            commands::get_update_check,
            commands::set_update_check,
            commands::get_app_info,
            commands::open_bug_report,
            commands::open_issues_page,
            commands::open_emulator_page,
            commands::get_setup_done,
            commands::set_setup_done,
            commands::hub_info,
            commands::open_folder,
            commands::install_emulator,
            commands::uninstall_emulator,
            commands::list_emulators,
            commands::preview_manifest,
            commands::import_manifest,
            commands::remove_user_manifest,
            commands::list_folders,
            commands::add_folder,
            commands::remove_folder,
            commands::rescan,
            commands::list_games,
            commands::set_game_emulator,
            commands::get_system_defaults,
            commands::set_system_default,
            commands::launch_game,
            commands::read_game_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Xtra-Gme-Emulator-Hub");
}
