mod commands;
mod db;
mod error;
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
            // %AppData%\Xtra-Gme\
            let root = app.path().data_dir()?.join("Xtra-Gme");
            let paths = paths::Paths::new(root);
            paths.ensure()?;
            let db = db::Db::open(&paths.db_file())?;
            let registry = registry::Registry::load(&paths);
            app.manage(state::AppState::new(paths, db, registry));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
        .expect("error while running Xtra-Gme Emulator");
}
