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
mod state;
mod systems;

use tauri::Manager;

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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::add_dropped,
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
