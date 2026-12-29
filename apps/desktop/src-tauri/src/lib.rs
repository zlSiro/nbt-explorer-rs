//! # nbtexplorer (desktop)
//!
//! Port Tauri 2 de **NBTExplorer 2.8.0** (GUI WinForms). El backend expone el
//! modelo ([`nbt_core`]) vía comandos IPC; el frontend (Svelte) orquesta la UI
//! (menús HTML, toolbar, árbol MultiSelectTreeView, editores).
//!
//! | Módulo | Origen C# |
//! |---|---|
//! | [`state`] | `MainForm` (NodeTreeController + clipboard + recents) |
//! | [`meta`] | `DataNode` → proyección serializable + IconRegistry |
//! | [`commands`] | seam UI↔modelo (`NodeTreeController`/`MainForm`/`FormRegistry`) |
//! | [`search`] | Find/Replace + Chunk Finder (`MainForm`/`FindReplace`/`FindBlock`) |
//! | [`settings`] | `Properties.Settings` (recents → XDG config) |
//! | [`logging`] | `Program.ProcessException` (panic → error.log) |

pub mod commands;
pub mod logging;
pub mod meta;
pub mod search;
pub mod settings;
pub mod state;

use std::sync::Mutex;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(AppState::new()))
        .setup(|app| {
            // Crash report (port de `Program.ProcessException`): instalar el
            // hook de panic **antes** que nada pueda paniquear.
            logging::init();

            // Settings XDG (port de `Properties.Settings` 2.8.0: sólo
            // RecentFiles/RecentDirectories). Ausente/corrupto → vacío.
            let saved = settings::config_path()
                .map(|p| settings::load(&p))
                .unwrap_or_default();

            // Paths de la línea de comandos (asociación de ficheros / CLI):
            // sólo argumentos que existen en disco y no son flags.
            let paths: Vec<std::path::PathBuf> = std::env::args()
                .skip(1)
                .filter(|a| !a.starts_with('-'))
                .filter(|a| std::path::Path::new(a).exists())
                .map(std::path::PathBuf::from)
                .collect();
            let app_state = app.state::<Mutex<AppState>>();
            let mut st = app_state.lock().unwrap();
            st.recent_files = saved.recent_files.into_iter().map(std::path::PathBuf::from).collect();
            st.recent_dirs = saved.recent_dirs.into_iter().map(std::path::PathBuf::from).collect();
            st.startup_paths = paths;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::open_paths,
            commands::minecraft_save_dir,
            commands::open_in_explorer,
            commands::open_external,
            commands::save_settings,
            commands::get_node,
            commands::node_display,
            commands::get_children,
            commands::expand_node,
            commands::collapse_node,
            commands::expand_tree,
            commands::refresh_node,
            commands::save_all,
            commands::check_modifications,
            commands::read_text,
            commands::recent_files,
            commands::recent_dirs,
            commands::read_value,
            commands::set_name,
            commands::set_value,
            commands::set_string,
            commands::create_tag,
            commands::delete_nodes,
            commands::move_node,
            commands::copy_node,
            commands::cut_node,
            commands::paste_into,
            commands::startup_paths,
            commands::read_array,
            commands::set_array,
            commands::read_file_bytes,
            commands::write_file_bytes,
            search::search_start,
            search::search_next,
            search::rule_find,
            search::replace_current,
            search::replace_all,
            search::find_chunk,
            search::expand_ancestors,
            search::search_cancel,
            search::rule_reset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}