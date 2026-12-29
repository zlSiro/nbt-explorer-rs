//! Port del estado del `MainForm` (NBTExplorer 2.8.0): árbol único +
//! clipboard + recents + sesiones de búsqueda (Fase 3d).
//!
//! En C# el `MainForm` tiene **un** `NodeTreeController` con un `NodeTree`
//! (árbol único) y `Nodes` (la colección top-level visible). Aquí:
//!
//! - `tree: Option<NodeTree>` — el árbol (arena). `None` hasta abrir algo.
//! - `clipboard: Option<NbtClipboard>` — cut/copy.
//! - `recent_files` / `recent_dirs` — máx 5 (C#: `while (list.Count >= 5)
//!   RemoveAt(last); Insert(0, entry)`).
//! - `nv_session` / `rule_session` — Find Next continuity (3d): el
//!   `SearchWorker` C# persiste un `IEnumerator` en `_searchState` entre
//!   clicks; aquí se persiste la lista de matches + cursor (ver [`SearchSession`]).
//!   Dos sesiones separadas como en C#: `MainForm._searchState`
//!   (`NameValueSearchState`) vs `FindReplace._searchState`
//!   (`ContainerRuleSearchStateWin`).

use std::path::PathBuf;

use nbt_core::tree::{NbtClipboard, NodeTree};

/// Máximo de entradas de recents (NBTExplorer 2.8.0: 5).
pub const MAX_RECENTS: usize = 5;

/// Sesión de búsqueda persistida (Find Next entre llamadas).
///
/// El `SearchWorker` C# (`SearchWorker.Run`) hace **un** `MoveNext` por
/// click sobre un `IEnumerator<DataNode>` perezoso guardado en
/// `ISearchState.State`. Aquí el recorrido es perezoso-difícil de persistir
/// (el árbol se clona/bloquea por comando), así que se materializan **todos**
/// los matches (DFS, [`nbt_core::search::find_nodes`] con
/// `terminate_on_discover=false`) y el cursor avanza uno por click. El orden
/// de matches es idéntico al del iterador C# (mismo DFS pre-order); la única
/// diferencia observable es que un árbol enorme se recorre entero al iniciar
/// (vs perezoso) — mismo resultado, ver [`SearchSession::next`].
#[derive(Debug, Clone)]
pub struct SearchSession {
    /// Nodo raíz de la búsqueda (`ISearchState.RootNode`), índice de arena.
    pub root: usize,
    /// Todos los matches en orden DFS (índices de arena estables).
    pub matches: Vec<usize>,
    /// Matches ya devueltos (`matches[..cursor]`); el próximo es
    /// `matches[cursor]`.
    pub cursor: usize,
    /// `ISearchState.IsTerminated` — cursor agotó los matches.
    pub done: bool,
    /// Último match devueltos (`_currentFindNode` en FindReplace), para
    /// `replace_current`.
    pub last_found: Option<usize>,
}

impl SearchSession {
    /// Crea una sesión con los matches dados (cursor en 0, sin devolver).
    pub fn new(root: usize, matches: Vec<usize>) -> Self {
        Self {
            root,
            matches,
            cursor: 0,
            done: false,
            last_found: None,
        }
    }

    /// `SearchWorker.Run` + `MoveNext`: devuelve el siguiente match o `None`
    /// si se agotaron (→ `SearchEndCallback` / "End of results").
    ///
    /// (No se llama `next` para no confundirse con `Iterator::next`.)
    pub fn next_match(&mut self) -> Option<usize> {
        if self.done || self.cursor >= self.matches.len() {
            self.done = true;
            return None;
        }
        let m = self.matches[self.cursor];
        self.cursor += 1;
        self.last_found = Some(m);
        Some(m)
    }
}

pub struct AppState {
    /// El árbol único (como el `NodeTreeController` del MainForm).
    pub tree: Option<NodeTree>,
    /// Portapapeles NBT (cut/copy).
    pub clipboard: Option<NbtClipboard>,
    /// Ficheros abiertos recientemente (más nuevo primero).
    pub recent_files: Vec<PathBuf>,
    /// Directorios abiertos recientemente (más nuevo primero).
    pub recent_dirs: Vec<PathBuf>,
    /// Paths pasados en la línea de comandos (asociación de ficheros / CLI);
    /// el frontend los abre al montar.
    pub startup_paths: Vec<PathBuf>,
    /// Sesión de búsqueda name/value (MainForm `_searchState`).
    pub nv_session: Option<SearchSession>,
    /// Sesión de búsqueda por reglas (FindReplace `_searchState`).
    pub rule_session: Option<SearchSession>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            tree: None,
            clipboard: None,
            recent_files: Vec::new(),
            recent_dirs: Vec::new(),
            startup_paths: Vec::new(),
            nv_session: None,
            rule_session: None,
        }
    }

    /// `AddRecent(path, isFile)` — inserta al frente, trunca a [`MAX_RECENTS`].
    /// (función libre: evitar borrow solapado `&mut st.recent_*` + `&st`).
    pub fn push_recent(list: &mut Vec<PathBuf>, path: PathBuf) {
        list.retain(|p| p != &path);
        list.insert(0, path);
        list.truncate(MAX_RECENTS);
    }
}