//! Port de `NBTUtil.ConsoleRunner` (CIL 0x0600007c-0x0600007e + fuente
//! master).
//!
//! `Run(args)`:
//! 1. `Parse` → `Help` → `PrintHelp` (copyright + usage).
//! 2. `Path == null` → `PrintUsage("Error: You must specify a path")`.
//! 3. `!_commandTable.ContainsKey(Command)` → `PrintUsage("Error: No command specified")`.
//! 4. `!op.OptionsValid` → `PrintError("Error: Invalid options specified for the given command")` (¡sin usage!).
//! 5. `foreach (targetNode in new NbtPathEnumerator(Path))`:
//!    - `!CanProcess` → `NodePath + ": ERROR (invalid command)"`, fail++
//!    - `!Process` (evaluado **independientemente**, sin `else`) → `": ERROR (apply)"`, fail++
//!    - `targetNode.Root.Save()` + `": OK"`, success++
//! 6. `"Operation complete.  Nodes succeeded: {0}  Nodes failed: {1}"` (dos espacios).
//!
//! `OpenFile`/`ExpandDataNode` son **dead code** shipped (el enumerador hace
//! todo) — se documentan, no se portan.
//!
//! Raíz del enumerador: `Path.GetPathRoot(path)` vacío →
//! `Directory.GetCurrentDirectory()` (fallback verificado Fase 1: path
//! relativo → CWD). El `NodePath` de la status line arranca en el basename
//! del CWD (`/nbt-probe/...` en probes).

use std::path::PathBuf;

use nbt_core::nbt_path::NbtPathEnumerator;
use nbt_core::tree::node::NodeTree;

use crate::ops::{
    ConsoleOperation, EditOperation, JsonOperation, PrintOperation, PrintTreeOperation,
    SetListOperation,
};
use crate::options::{ConsoleCommand, ConsoleOptions};

/// Tabla de comandos (`_commandTable`, ConsoleRunner.cs 14-20).
fn command_table(command: ConsoleCommand) -> Option<&'static dyn ConsoleOperation> {
    match command {
        ConsoleCommand::SetValue => Some(&EditOperation),
        ConsoleCommand::SetList => Some(&SetListOperation),
        ConsoleCommand::Print => Some(&PrintOperation),
        ConsoleCommand::PrintTree => Some(&PrintTreeOperation),
        ConsoleCommand::Json => Some(&JsonOperation),
        _ => None,
    }
}

pub struct ConsoleRunner {
    options: ConsoleOptions,
}

impl ConsoleRunner {
    pub fn new() -> Self {
        Self {
            options: ConsoleOptions::new(),
        }
    }

    /// `ConsoleRunner.Run(string[] args)`.
    pub fn run(&mut self, args: &[String]) -> bool {
        self.options.parse(args);

        if self.options.command == ConsoleCommand::Help {
            return self.print_help();
        }

        let path = match self.options.path.as_deref() {
            None => return self.print_usage("Error: You must specify a path"),
            Some(p) => p.to_string(),
        };

        let op = match command_table(self.options.command) {
            None => return self.print_usage("Error: No command specified"),
            Some(op) => op,
        };

        if !op.options_valid(&self.options) {
            return self.print_error("Error: Invalid options specified for the given command");
        }

        let mut success = 0usize;
        let mut fail = 0usize;

        // `new NbtPathEnumerator(Path)`: raíz = DirectoryDataNode(pathRoot);
        // pathRoot vacío → CWD (fallback verificado con probes).
        let cwd = std::env::current_dir().expect("Directory.GetCurrentDirectory");
        let root_dir = path_root_dir(&path, &cwd);
        let mut tree = NodeTree::open_dir(&root_dir).expect("DirectoryDataNode");
        let root = tree.root();
        let targets = NbtPathEnumerator::new(&mut tree, root, &path)
            .enumerate()
            .expect("NbtPathEnumerator.Enumerate");

        for &i in &targets {
            // Sin `else` (CIL shipped): ambas comprobaciones se evalúan.
            if !op.can_process(&tree, i) {
                println!("{}: ERROR (invalid command)", tree.node_path(i));
                fail += 1;
            }
            if !op.process(&mut tree, i, &self.options) {
                println!("{}: ERROR (apply)", tree.node_path(i));
                fail += 1;
            }

            // `targetNode.Root.Save()` — Root = la raíz del directorio;
            // `DataNode.Save` es recursivo (hijos modified → SaveCore).
            tree.save(root).expect("Root.Save");

            println!("{}: OK", tree.node_path(i));
            success += 1;
        }

        println!(
            "Operation complete.  Nodes succeeded: {success}  Nodes failed: {fail}"
        );

        true
    }

    /// `PrintHelp`: copyright + usage.
    fn print_help(&self) -> bool {
        println!("NBTUtil - Copyright 2014 Justin Aquadro");
        self.options.print_usage();
        true
    }

    /// `PrintUsage(error)`: error + usage.
    fn print_usage(&self, error: &str) -> bool {
        println!("{error}");
        self.options.print_usage();
        false
    }

    /// `PrintError(error)`: solo el error (sin usage).
    fn print_error(&self, error: &str) -> bool {
        println!("{error}");
        false
    }
}

/// `Path.GetPathRoot(path)` → directorio raíz del enumerador:
/// - `/...` o `\...` → el propio separador (raíz);
/// - `C:\...`/`C:/...` → la unidad;
/// - relativo → **CWD** (fallback `Directory.GetCurrentDirectory()`);
/// - **vacío** → `Path.GetPathRoot("")` → `ArgumentException: The specified
///   path is not of a legal form` unhandled (probe wine: exit 1, 0 líneas
///   stdout — ni siquiera el summary) → panic fiel.
///
/// (wine con path absoluto: `GetPathRoot` → `\` → `DirectoryDataNode("\")`
/// → 0 nodos, probe Fase 1; aquí `/` enumera `/` — divergencia documentada,
/// el corpus usa paths relativos.)
fn path_root_dir(path: &str, cwd: &std::path::Path) -> PathBuf {
    let bytes = path.as_bytes();
    if bytes.is_empty() {
        panic!(
            "ArgumentException: Path.GetPathRoot(\"\") — The specified path is \
             not of a legal form"
        );
    }
    if bytes.first() == Some(&b'/') || bytes.first() == Some(&b'\\') {
        return PathBuf::from("/");
    }
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        // `C:\...` → unidad Windows; en Linux no hay equivalente → CWD.
        return cwd.to_path_buf();
    }
    cwd.to_path_buf()
}