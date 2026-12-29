//! Logging de crashes — port del `Program.ProcessException` (2.8.0).
//!
//! Upstream (Windows/.NET Framework) ante una excepción no manejada:
//!
//! 1. Construye `errorText` ("NBTExplorer encountered the following
//!    exception while trying to run: {Tipo}" + "Message: {msg}" + cadena de
//!    inner exceptions).
//! 2. **Append** a `%APPDATA%/NBTExplorer/error.log` un informe:
//!    `"NBTExplorer Error Report"` + `DateTime.Now` + `-------` +
//!    `errorText` + `-------` + stack traces + `-------` + línea vacía
//!    (`StreamWriter.WriteLine` → CRLF en Windows).
//! 3. Muestra un `MessageBox` ("NBTExplorer failed to run") con el detalle y
//!    avisa que se escribió el log.
//!
//! Aquí: hook de panic que appenda el mismo informe (CRLF, byte-fiel
//! menos el timestamp — ver [`dotnet_now`]) a
//! `$XDG_STATE_HOME/nbtexplorer/error.log` (fallback
//! `$HOME/.local/state/nbtexplorer/error.log`).
//!
//! **Divergencias** (documentadas en PLAN §9):
//! - No hay `MessageBox` posterior al panic (el hook corre antes del
//!   `abort`; el stdout/stderr conserva el mensaje por el hook encadenado).
//! - El timestamp de upstream es `DateTime.Now.ToString()` con la **cultura
//!   actual** (en-US: `12/28/2026 2:30:00 PM`; es-ES: `28/12/2026 14:30:00`)
//!   — no hay un formato único "exacto". Aquí se usa `DD/MM/YYYY HH:MM:SS`
//!   (24 h, inequívoco).
//! - Rust no tiene inner exceptions: el informe lleva una sola sección
//!   (equivalente a la cadena de un solo nivel).
//! - No se añade un log general (`tracing` → archivo): la app no habilita
//!   la feature `tracing` de Tauri ni tiene emissores propios, y upstream
//!   2.8.0 **no** produciría ningún fichero de log además de `error.log`
//!   (anti-paridad); el informe de crash cubre el equivalente.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ruta del `error.log`: `$XDG_STATE_HOME/nbtexplorer/error.log`, fallback
/// `$HOME/.local/state/nbtexplorer/error.log`. `None` sin home utilizable
/// (el hook entonces sólo imprime por stderr).
pub fn error_log_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
        if !xdg.is_empty() {
            return Some(Path::new(&xdg).join("nbtexplorer").join("error.log"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .map(|h| {
            Path::new(&h)
                .join(".local")
                .join("state")
                .join("nbtexplorer")
                .join("error.log")
        })
}

/// `DateTime.Now.ToString()` aproximado: `DD/MM/YYYY HH:MM:SS` (24 h).
/// Ver divergencias de módulo (la cultura de upstream no es determinista).
pub fn dotnet_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let sod = secs.rem_euclid(86_400);
    format!(
        "{d:02}/{m:02}/{y:04} {:02}:{:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// Días desde 1970-01-01 → (año, mes, día) — algoritmo civil de Hinnant
/// (equivalente al `DateTime` de .NET para fechas positivas).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Informe de error en el formato de `Program.ProcessException` (CRLF como
/// `StreamWriter.WriteLine` en Windows). `stack` vacío ⇒ línea en blanco
/// (equivalente a `WriteLine(null)` upstream cuando no hay stack trace).
pub fn format_error_report(now: &str, message: &str, stack: &str) -> String {
    let mut s = String::new();
    s.push_str("NBTExplorer Error Report\r\n");
    s.push_str(now);
    s.push_str("\r\n-------\r\n");
    s.push_str("NBTExplorer encountered the following exception while trying to run: Panic\r\n");
    s.push_str("Message: ");
    s.push_str(message);
    s.push_str("\r\n-------\r\n");
    s.push_str(stack);
    s.push_str("\r\n-------\r\n\r\n");
    s
}

/// Append del informe a `path` (crea el directorio padre). Best-effort:
/// un fallo de logging no debe ocultar el panic.
pub fn append_report(path: &Path, report: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(report.as_bytes());
    }
}

/// Instala el hook de panic: appenda el informe upstream a `error.log` y
/// encadena el hook anterior (conserva el mensaje por stderr).
pub fn init() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Hook anterior: "thread 'main' panicked at src/…:…" por stderr.
        prev(info);

        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "boxed panic".to_string());
        let where_ = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let stack = std::backtrace::Backtrace::capture();
        let stack = if matches!(stack.status(), std::backtrace::BacktraceStatus::Captured) {
            format!("{stack}")
        } else {
            String::new()
        };

        let message = format!("{payload} (at {where_})");
        if let Some(path) = error_log_path() {
            append_report(&path, &format_error_report(&dotnet_now(), &message, &stack));
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El informe replica el formato de `Program.ProcessException`
    /// (líneas CRLF, separadores `-------`, línea final vacía).
    #[test]
    fn report_format_matches_upstream() {
        let r = format_error_report("28/12/2026 14:30:00", "boom (at main.rs:1)", "STACK");
        assert_eq!(
            r,
            "NBTExplorer Error Report\r\n28/12/2026 14:30:00\r\n-------\r\n\
             NBTExplorer encountered the following exception while trying to run: Panic\r\n\
             Message: boom (at main.rs:1)\r\n-------\r\nSTACK\r\n-------\r\n\r\n"
        );
    }

    /// Stack ausente ⇒ línea en blanco (WriteLine(null) de upstream).
    #[test]
    fn report_empty_stack() {
        let r = format_error_report("N", "M", "");
        assert!(r.ends_with("\r\n-------\r\n\r\n"), "{r:?}");
        assert!(r.contains("\r\n\r\n-------\r\n"), "{r:?}");
    }

    #[test]
    fn civil_from_days_known_dates() {
        // Epoch.
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2000-01-01 (día 10957).
        assert_eq!(civil_from_days(10_957), (2000, 1, 1));
        // 2026-12-28 (día 20815).
        assert_eq!(civil_from_days(20_815), (2026, 12, 28));
        // Bisiesto 2024-02-29.
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn dotnet_now_shape() {
        let s = dotnet_now();
        assert_eq!(s.len(), 19, "{s}"); // DD/MM/YYYY (10) + ' ' (1) + HH:MM:SS (8)
        let parts: Vec<&str> = s.split(['/', ' ', ':']).collect();
        assert_eq!(parts.len(), 6, "{s}");
        assert!(parts[2].len() == 4 && parts[..2].iter().all(|p| p.len() == 2));
    }

    #[test]
    fn append_report_creates_and_appends() {
        let dir = std::env::temp_dir().join("nbtexplorer-logging-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("error.log");
        append_report(&path, "A\r\n");
        append_report(&path, "B\r\n");
        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, "A\r\nB\r\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}