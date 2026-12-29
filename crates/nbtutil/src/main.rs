//! # nbtutil
//!
//! Port del CLI **NBTUtil.exe** (NBTExplorer 2.8.0) sobre [`nbt_core`].
//!
//! | Módulo | Origen C# |
//! |---|---|
//! | [`main`] | `NBTUtil.Program.Main` (void → exit 0 siempre) |
//! | [`options`] | `NBTUtil.ConsoleOptions` + `ConsoleCommand` + NDesk.Options (parse) |
//! | [`runner`] | `NBTUtil.ConsoleRunner` (Run/OpenFile/PrintHelp/PrintUsage/PrintError) |
//! | [`ops`] | `NBTUtil.Ops.*` (5 operaciones + `TypePrinter` vía `nbt_core::text`) |
//! | [`help`] | `OptionSet.WriteOptionDescriptions` (bytes exactos del oráculo) |
//!
//! Especificación: CIL shipped (dumps REA `analysis/dumps/nbtutil-members.json`,
//! TypeRef table `analysis/dumps/nbtutil-typeref-table.md`) > fuente master
//! (`analysis/src/NBTUtil/`) > probes wine. Paridad dura: `tests/cli_oracle.rs`.
//!
//! ## Quirks shipped verificados (CIL + probes wine 11.23)
//!
//! - `Run`: **sin `else`** entre `CanProcess` y `Process` — un nodo puede
//!   emitir `ERROR (invalid command)` Y `ERROR (apply)` (fail +2, success +1)
//!   y aún así `Root.Save()` + `: OK`.
//! - `Process` de Edit/SetList hace `dataNode as Tag*Node` **sin null-check**
//!   → NRE (unhandled): stdout termina tras la línea `ERROR (invalid
//!   command)`, traza a stderr, wine exit 1. Aquí: `panic!` + exit 1.
//! - `--json`/`--path` Required sin valor al final de los args → NDesk
//!   `OptionValues[0]` out of range → unhandled → exit 1, 0 líneas stdout.
//! - `EditOperation.CanProcess` shipped excluye **3** arrays (CIL: 0x5a/0x5b/
//!   0x5c); `TagLongArrayDataNode` NO está excluido (master fuente tiene 4)
//!   → `--setvalue` sobre LongArray: CanProcess ✓, Parse → base `false`
//!   → `ERROR (apply)` + OK.
//! - `Command` lo fija la **última** opción que lo asigna (last-wins).
//! - `Main` es void → **exit 0** incluso en errores de uso.
//! - Status line: `NodePath` con raíz = `DirectoryDataNode(CWD)` →
//!   `/<cwd-basename>/...` (wine: `Directory.GetCurrentDirectory()` fallback).
//! - Wine emite CRLF; Rust LF. El gate compara stdout normalizado.

mod help;
mod ndesk;
mod ops;
mod options;
mod runner;

use std::panic::{catch_unwind, AssertUnwindSafe};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // C#: `Program.Main` es void → exit 0 siempre (aunque `Run` devuelva
    // false en los errores de uso). Las excepciones unhandled (NRE de
    // EditOperation/SetListOperation, OptionValues[0] de NDesk) las captura
    // wine y salen con exit 1: aquí `catch_unwind` + exit 1 (la traza queda
    // en stderr vía el panic hook; el gate de paridad es stdout).
    let result = catch_unwind(AssertUnwindSafe(|| runner::ConsoleRunner::new().run(&args)));
    if result.is_err() {
        std::process::exit(1);
    }
}