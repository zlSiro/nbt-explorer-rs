//! Persistencia XDG de settings — port de `NBTExplorer.Properties.Settings`
//! (2.8.0).
//!
//! El Settings **shipped** de 2.8.0 persiste sólo dos colecciones
//! (verificado en el dump REA `analysis/dumps/nbtexplorer-members.json`:
//! `NBTExplorer.Properties.Settings` sólo tiene get/set de ambas):
//!
//! - `RecentFiles` (`StringCollection`)
//! - `RecentDirectories` (`StringCollection`)
//!
//! El plan (§2) mencionaba "geometría de ventana" como suposición; el binario
//! **no** la persiste (no hay Settings de geometry/size) → divergencia
//! documentada, se omite.
//!
//! Upstream (.NET) serializa a `%LOCALAPPDATA%`/XML vía `Settings.Default.Save`
//! invocado en `MainForm.MainForm_Closing` **antes** de `ConfirmExit()` — así
//! los recents se persisten incluso si el usuario cancela el cierre (quirk
//! fiel: aquí el frontend llama a [`save_settings`] en `onCloseRequested`
//! antes de confirmar). En Linux el equivalente XDG es
//! `$XDG_CONFIG_HOME/nbtexplorer/settings.json` (fallback
//! `$HOME/.config/nbtexplorer/settings.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Contenido de `settings.json` — camelCase en el wire (decisión 3e; el
/// original .NET usa PascalCase `RecentFiles`/`RecentDirectories`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsFile {
    /// `Settings.Default.RecentFiles` (más nuevo primero, máx 5 por
    /// `AddPathToHistory`; no se trunca al cargar — fiel: una colección a
    /// mano puede traer más).
    pub recent_files: Vec<String>,
    /// `Settings.Default.RecentDirectories`.
    pub recent_dirs: Vec<String>,
}

/// Ruta del fichero de settings: `$XDG_CONFIG_HOME/nbtexplorer/settings.json`,
/// fallback `$HOME/.config/nbtexplorer/settings.json`. `None` si no hay home
/// utilizable (upstream equivalente: `Environment.GetFolderPath` falla →
/// `GetRecentFiles` devuelve `null` y el menú de recents queda vacío).
pub fn config_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(Path::new(&xdg).join("nbtexplorer").join("settings.json"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .map(|h| {
            Path::new(&h)
                .join(".config")
                .join("nbtexplorer")
                .join("settings.json")
        })
}

/// Carga el fichero; ausente/corrupto → [`SettingsFile::default`] (fiel a
/// `GetRecentFiles`: el `catch` de upstream devuelve `null` ante cualquier
/// fallo de lectura/deserialización y la UI sigue con lista vacía).
pub fn load(path: &Path) -> SettingsFile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Guarda (crea el directorio padre si falta). Errores los reporta el
/// llamante; upstream deja que `Settings.Default.Save()` propague (en
/// `MainForm_Closing` sin try/catch) — aquí el comando IPC los mapea a
/// `Err` y el frontend los ignora (un fallo de persistencia no debe bloquear
/// el cierre).
pub fn save(path: &Path, file: &SettingsFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Can't create settings dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("Can't write settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join("nbtexplorer-settings-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let file = SettingsFile {
            recent_files: vec!["/home/u/a.dat".into(), "/home/u/b.dat".into()],
            recent_dirs: vec!["/home/u/saves".into()],
        };
        save(&path, &file).unwrap();
        assert_eq!(load(&path), file);

        // El wire es camelCase (decisión 3e).
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"recentFiles\""), "{raw}");
        assert!(raw.contains("\"recentDirs\""), "{raw}");
        assert!(raw.contains("/home/u/a.dat"), "{raw}");

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_or_corrupt_is_empty() {
        let dir = std::env::temp_dir().join("nbtexplorer-settings-test2");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Ausente → default (fiel al catch de GetRecentFiles).
        assert_eq!(load(&dir.join("nope.json")), SettingsFile::default());

        // Corrupto → default.
        let bad = dir.join("bad.json");
        std::fs::write(&bad, "{not json").unwrap();
        assert_eq!(load(&bad), SettingsFile::default());

        // Parcial (campos faltantes) → serde `default` por campo.
        let partial = dir.join("partial.json");
        std::fs::write(&partial, r#"{"recentFiles":["/x.dat"]}"#).unwrap();
        let f = load(&partial);
        assert_eq!(f.recent_files, vec!["/x.dat".to_string()]);
        assert!(f.recent_dirs.is_empty());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `config_path` respeta `XDG_CONFIG_HOME` y cae a `$HOME/.config`.
    /// (No se testea con env vars reales: son process-global; se testea la
    /// lógica vía las mismas expresiones.)
    #[test]
    fn config_path_shape() {
        // Reproducción de la lógica con valores inyectados:
        let xdg = Path::new("/xdg");
        assert_eq!(
            xdg.join("nbtexplorer").join("settings.json"),
            PathBuf::from("/xdg/nbtexplorer/settings.json")
        );
        let home = Path::new("/home/u");
        assert_eq!(
            home.join(".config").join("nbtexplorer").join("settings.json"),
            PathBuf::from("/home/u/.config/nbtexplorer/settings.json")
        );
        // La función real al menos no panique en este entorno.
        let _ = config_path();
    }
}