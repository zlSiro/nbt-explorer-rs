//! Comandos IPC (invoke) del desktop — port de la seam UI↔modelo
//! (`NodeTreeController` + `MainForm` + `FormRegistry`).
//!
//! Fase 3a: abrir, árbol (children/expand/collapse), guardar, texto, recents.
//! 3b: edición (rename/value/create/delete/move/copy/cut/paste).

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use nbt_core::tags::node::TagNodeCompound;
use nbt_core::tags::tag_type::TagType;
use nbt_core::tree::node::{parse_value, DataNode, DataNodeKind, NodeData, NodeTree};
use nbt_core::tree::NbtClipboard;
use tauri::State;

use crate::meta::{meta_of, metas_of, NodeMeta};
use crate::state::AppState;

/// Result de `open_paths`: nodos top-level creados + fallos.
#[derive(Debug, Clone, serde::Serialize)]
pub struct OpenResult {
    pub nodes: Vec<NodeMeta>,
    pub failures: Vec<String>,
}

/// Lote de hijos paginado.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChildPage {
    pub total: usize,
    pub items: Vec<NodeMeta>,
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

/// Snapshot del árbol (clone barato: los `RegionFile` son `Arc<Mutex<..>>`
/// compartidos). Patrón Tauri habitual: clonar el estado managed, Operar.
///
/// Solo para comandos de **lectura** (no mutan). Los comandos de mutación
/// usan [`tree_mut`], que opera **in situ** sobre el árbol persistido.
pub(crate) fn tree(state: &State<'_, Mutex<AppState>>) -> Result<NodeTree, String> {
    state
        .lock()
        .unwrap()
        .tree
        .clone()
        .ok_or_else(|| "No tree (open a file or folder first)".to_string())
}

/// Guard sobre [`AppState`] que derefencia al árbol **in situ** (sin clonar).
///
/// Bug latente 3a→3c (encontrado en 3d): `tree_mut` devolvía un *clone* del
/// `NodeTree` y los comandos mutaban el clon que se descartaba — **nada
/// persistía** (expand/collapse, rename, set_value, create/delete/move,
/// cut/paste, save de modificaciones). El síntoma ya estaba anotado en 3a
/// ("Enter (toggle expand) sobre `data` no mostró children") pero se atribuyó
/// a la regresión uinput/KWin y nunca se diagnosticó.
///
/// [`TreeMut`] sostiene el `MutexGuard` y derefencia a `&mut NodeTree` real,
/// así los cuerpos de los comandos **no cambian** (`t.expand(..)`,
/// `meta_of(&t, ..)` coerciona por `Deref`) y las mutaciones quedan en el
/// estado managed. El lock se libera al caer el guard.
pub struct TreeMut<'a> {
    guard: MutexGuard<'a, AppState>,
}

impl Deref for TreeMut<'_> {
    type Target = NodeTree;
    fn deref(&self) -> &NodeTree {
        // Invariante: `tree_mut` solo construye el guard con `tree == Some`.
        self.guard.tree.as_ref().expect("tree present")
    }
}

impl DerefMut for TreeMut<'_> {
    fn deref_mut(&mut self) -> &mut NodeTree {
        self.guard.tree.as_mut().expect("tree present")
    }
}

/// Bloquea el estado y devuelve un [`TreeMut`] sobre el árbol persistido.
/// Las mutaciones a través de él **persisten** (a diferencia del clone viejo).
///
/// Recibe `&Mutex<AppState>` (no `&State`) para ser testeable sin runtime
/// Tauri; los comandos pasan `&state` (`State<Mutex<..>>`) y la coerción
/// `Deref` lo adapta.
pub(crate) fn tree_mut(state: &Mutex<AppState>) -> Result<TreeMut<'_>, String> {
    let guard = state.lock().unwrap();
    if guard.tree.is_none() {
        return Err("No tree (open a file or folder first)".to_string());
    }
    Ok(TreeMut { guard })
}

/// `NodeTreeComparer.Compare(a, b)` — orden visual del árbol (GUI):
/// - no-tag vs tag: Directory=0 / otros=1, luego natural compare de NodeDisplay.
/// - tag vs tag: si algún padre es LIST → 0 (orden modelo estable); si no,
///   `OrderForTag` (compound 0, list 1, escalares 2, arrays 3) + natural compare.
fn compare_nodes(t: &NodeTree, a: usize, b: usize) -> std::cmp::Ordering {
    use nbt_core::util::NaturalComparer;
    let nc = NaturalComparer;

    let a_tag = t.kind(a).is_tag_type();
    let b_tag = t.kind(b).is_tag_type();

    // al menos uno no-tag (nodos de fichero): `OrderForNode`
    // (Directory=0, otros=1) + natural compare de NodeDisplay.
    if !a_tag || !b_tag {
        let rank = |k: DataNodeKind| if k == DataNodeKind::Directory { 0u8 } else { 1u8 };
        return rank(t.kind(a))
            .cmp(&rank(t.kind(b)))
            .then_with(|| nc.compare(&t.node_display(a), &t.node_display(b)))
            .then_with(|| a.cmp(&b));
    }
    // ambos tag: ¿algún padre es lista?
    let in_list = |i: usize| {
        t.get(i).parent.is_some_and(|p| t.kind(p) == DataNodeKind::List)
    };
    if in_list(a) || in_list(b) {
        return std::cmp::Ordering::Equal; // orden modelo (estable)
    }
    // OrderForTag
    let order = |k: DataNodeKind| match k {
        DataNodeKind::Compound => 0u8,
        DataNodeKind::List => 1,
        DataNodeKind::Byte
        | DataNodeKind::Short
        | DataNodeKind::Int
        | DataNodeKind::Long
        | DataNodeKind::Float
        | DataNodeKind::Double
        | DataNodeKind::Str => 2,
        DataNodeKind::ByteArray
        | DataNodeKind::IntArray
        | DataNodeKind::ShortArray
        | DataNodeKind::LongArray => 3,
        _ => 4,
    };
    order(t.kind(a))
        .cmp(&order(t.kind(b)))
        .then_with(|| nc.compare(&t.node_display(a), &t.node_display(b)))
        .then_with(|| a.cmp(&b))
}

/// Expande + ordena los hijos de `i` según el comparer (re-sort post-expand).
pub(crate) fn sort_children(t: &mut NodeTree, i: usize) {
    let children = t.children(i).to_vec();
    if children.len() > 1 {
        let mut sorted = children;
        sorted.sort_by(|&a, &b| compare_nodes(t, a, b));
        t.get_mut(i).children = sorted;
    }
}

/// Crea el árbol sintético (root `DataNode::Root` vacío) + añade un path
/// abierto como hijo top-level. `NodeTreeController.OpenPaths`.
fn open_one(t: &mut NodeTree, root: usize, path: &Path) -> Result<usize, String> {
    let path = path.to_path_buf();
    let node = if path.is_dir() {
        DataNode::new(
            DataNodeKind::Directory,
            NodeData::Directory { path: path.clone() },
        )
    } else {
        let registry = nbt_core::tree::FileTypeRegistry::new();
        match registry.node_create(&path) {
            Some(data) => DataNode::from_node_data(data),
            None => {
                // fallback NbtFileDataNode.TryCreateFrom (2.7.6: cualquier fichero)
                DataNode::new(
                    DataNodeKind::NbtFile,
                    NodeData::NbtFile {
                        path: path.clone(),
                        compression: nbt_core::sources::CompressionType::GZip,
                        tree: None,
                    },
                )
            }
        }
    };
    let idx = t.push(node);
    t.add_child(root, idx);
    // primer nodo auto-expand (MainForm: primero expandido)
    if t.expand(idx).is_ok() {
        sort_children(t, idx);
    }
    Ok(idx)
}

// ---------------------------------------------------------------------------
// app
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn app_info() -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "target": "NBTExplorer 2.8.0",
    })
}

// ---------------------------------------------------------------------------
// open
// ---------------------------------------------------------------------------

/// `NodeTreeController.OpenPaths(paths)` — limpia el árbol, abre cada path
/// como hijo top-level del root sintético, expande el primero.
#[tauri::command]
pub fn open_paths(paths: Vec<String>, state: State<'_, Mutex<AppState>>) -> Result<OpenResult, String> {
    let mut st = state.lock().unwrap();
    let mut failures = Vec::new();
    let mut opened = Vec::new();

    // árbol nuevo con root sintético
    let root_node = DataNode::new(
        DataNodeKind::Root,
        NodeData::Root {
            name: String::new(),
            display: String::new(),
            tag: TagNodeCompound::new(),
        },
    );
    let mut t = NodeTree::new(root_node);
    let root = t.root();

    for p in &paths {
        let path = PathBuf::from(p);
        match open_one(&mut t, root, &path) {
            Ok(idx) => opened.push(idx),
            Err(e) => failures.push(format!("{p}: {e}")),
        }
    }

    // `MainForm.OpenPaths`: el historial registra **todo path existente**
    // (`Directory.Exists` → RecentDirectories; `File.Exists` → RecentFiles),
    // abriese o no el fichero — fiel (el port 3a sólo registraba los que
    // abrían con éxito; divergencia corregida en 3e).
    for p in &paths {
        let path = PathBuf::from(p);
        if path.is_dir() {
            AppState::push_recent(&mut st.recent_dirs, path);
        } else if path.is_file() {
            AppState::push_recent(&mut st.recent_files, path);
        }
    }

    st.tree = Some(t);
    // Los índices de arena de una búsqueda previa ya no son válidos (árbol
    // nuevo) → descartar las sesiones (equivalente a no tener Find/Replace
    // abierto sobre un árbol distinto).
    st.nv_session = None;
    st.rule_session = None;
    let t = st.tree.as_ref().unwrap();
    let nodes = metas_of(t, &opened);
    Ok(OpenResult { nodes, failures })
}

/// Candidatos del directorio de saves de Minecraft en Linux (más fiable
/// primero). Upstream (Windows): `%APPDATA%/.minecraft/saves` →
/// `SpecialFolder.ApplicationData/.minecraft/saves`; el equivalente XDG es
/// `$HOME/.minecraft/saves` con fallback a los datos de XDG.
pub fn save_dir_candidates(home: &Path, xdg_data: Option<&Path>) -> Vec<PathBuf> {
    let mut v = Vec::new();
    v.push(home.join(".minecraft").join("saves"));
    if let Some(d) = xdg_data {
        v.push(d.join("minecraft").join("saves"));
    }
    v
}

/// `MainForm.OpenMinecraftDirectory` — resuelve el directorio de saves.
///
/// Upstream: si `%APPDATA%/.minecraft/saves` no existe cae a
/// `SpecialFolder.MyComputer` (que tampoco es un directorio → `OpenPaths`
/// falla y se muestra "One or more selected files failed to open."). Aquí:
/// primer candidato que sea directorio existente, o `None` — el frontend
/// reproduce el camino de fallo upstream (árbol vacío + mensaje).
///
/// (El comando viejo `open_minecraft_save(path)` —picker de directorio
/// plano— se retira: 2.8.0 no tiene ese flow; el menú resuelve solo.)
#[tauri::command]
pub fn minecraft_save_dir() -> Option<String> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let home = PathBuf::from(home);
    let xdg_data = match std::env::var("XDG_DATA_HOME") {
        Ok(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => Some(home.join(".local").join("share")),
    };
    save_dir_candidates(&home, xdg_data.as_deref())
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| p.display().to_string())
}

/// `MainForm._menuItemOpenInExplorer_Click` — abre el directorio de la
/// selección en el explorador de ficheros. Upstream: `Process.Start`
/// (`"file://" + NodeDirPath` en no-Windows); `Win32Exception` → MessageBox
/// **"Can't open directory"**. Aquí: `xdg-open <dir>` (el proceso hijo queda
/// detached: sin pipes y sobrevive a este comando). El gate de UI es
/// "selección simple = Directory" (divergencia documentada: upstream deja el
/// ítem *enabled* pegajoso con multi-selección o selección vacía).
#[tauri::command]
pub fn open_in_explorer(id: usize, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let path = {
        let t = tree(&state)?;
        match &t.get(id).data {
            NodeData::Directory { path } => path.clone(),
            _ => return Err("Not a directory".to_string()),
        }
    };
    std::process::Command::new("xdg-open")
        .arg(&path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Can't open directory: {e}"))?;
    Ok(())
}

/// `About.linkLabel1_LinkClicked` — abre la URL del proyecto en el navegador
/// por defecto (upstream `Process.Start("https://…")`). Validación: sólo
/// `https://` sin whitespace/controles (xdg-open no recibe input arbitrario).
#[tauri::command]
pub fn open_external(target: String) -> Result<(), String> {
    if !target.starts_with("https://") || target.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Invalid target".to_string());
    }
    std::process::Command::new("xdg-open")
        .arg(&target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Can't open link: {e}"))?;
    Ok(())
}

/// `MainForm.MainForm_Closing` — persiste los recents en XDG. Upstream llama
/// a `Settings.Default.Save()` **antes** de `ConfirmExit()`, así los recents
/// se guardan incluso si el usuario cancela el cierre (quirk fiel: el
/// frontend invoca esto desde `onCloseRequested` antes de confirmar).
/// Sin home utilizable no hay dónde persistir → `Ok(())` (upstream: el
/// `catch` de `GetRecent*` devuelve `null` y el menú queda vacío).
#[tauri::command]
pub fn save_settings(state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let Some(path) = crate::settings::config_path() else {
        return Ok(());
    };
    let st = state.lock().unwrap();
    let file = crate::settings::SettingsFile {
        recent_files: st
            .recent_files
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
        recent_dirs: st
            .recent_dirs
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
    };
    crate::settings::save(&path, &file)
}

// ---------------------------------------------------------------------------
// tree navigation
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<NodeMeta, String> {
    let t = tree(&state)?;
    Ok(meta_of(&t, id))
}

#[tauri::command]
pub fn node_display(id: usize, state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    let t = tree(&state)?;
    Ok(t.node_display(id))
}

/// `get_children(parent, offset, limit)` — hijos (ya expandidos/ordenados).
#[tauri::command]
pub fn get_children(
    parent: usize,
    offset: usize,
    limit: usize,
    state: State<'_, Mutex<AppState>>,
) -> Result<ChildPage, String> {
    let t = tree(&state)?;
    let children = t.children(parent);
    let total = children.len();
    let items = if limit == 0 {
        metas_of(&t, children)
    } else {
        let slice: Vec<usize> = children
            .iter()
            .skip(offset)
            .take(limit)
            .copied()
            .collect();
        metas_of(&t, &slice)
    };
    Ok(ChildPage { total, items })
}

/// `NodeTreeController.ExpandNode`.
#[tauri::command]
pub fn expand_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<Vec<NodeMeta>, String> {
    let mut t = tree_mut(&state)?;
    t.expand(id).map_err(|e| e.to_string())?;
    sort_children(&mut t, id);
    let children = t.children(id).to_vec();
    Ok(metas_of(&t, &children))
}

/// `NodeTreeController.CollapseNode` (bloqueado si IsModified).
#[tauri::command]
pub fn collapse_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let mut t = tree_mut(&state)?;
    if t.get(id).is_modified() {
        return Ok(false); // bloqueado
    }
    t.collapse(id);
    Ok(true)
}

/// `ExpandTree` — expande recursivamente un contenedor.
#[tauri::command]
pub fn expand_tree(id: usize, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    fn rec(t: &mut NodeTree, i: usize) -> Result<(), String> {
        if !t.kind(i).is_container_type() {
            return Ok(());
        }
        t.expand(i).map_err(|e| e.to_string())?;
        sort_children(t, i);
        let children = t.children(i).to_vec();
        for c in children {
            rec(t, c)?;
        }
        Ok(())
    }
    let mut t = tree_mut(&state)?;
    rec(&mut t, id)
}

/// `NodeTreeController.RefreshNode`.
#[tauri::command]
pub fn refresh_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let mut t = tree_mut(&state)?;
    t.refresh_node(id).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// save
// ---------------------------------------------------------------------------

/// `MainForm.Save` — itera top-level nodes → `dataNode.Save()`.
#[tauri::command]
pub fn save_all(state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let mut t = tree_mut(&state)?;
    let root = t.root();
    let children = t.children(root).to_vec();
    for c in children {
        t.save(c).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `MainForm.CheckModifications` — cualquier top-level IsModified.
#[tauri::command]
pub fn check_modifications(state: State<'_, Mutex<AppState>>) -> bool {
    state
        .lock()
        .unwrap()
        .tree
        .as_ref()
        .is_some_and(|t| {
            let root = t.root();
            t.children(root).iter().any(|c| t.get(*c).is_modified())
        })
}

// ---------------------------------------------------------------------------
// text
// ---------------------------------------------------------------------------

/// `read_text(id)` — TextView del nodo (print_node).
#[tauri::command]
pub fn read_text(id: usize, state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    let t = tree(&state)?;
    Ok(nbt_core::text::print_node(&t, id, false))
}

// ---------------------------------------------------------------------------
// recents
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn recent_files(state: State<'_, Mutex<AppState>>) -> Vec<String> {
    state
        .lock()
        .unwrap()
        .recent_files
        .iter()
        .map(|p| p.display().to_string())
        .collect()
}

#[tauri::command]
pub fn recent_dirs(state: State<'_, Mutex<AppState>>) -> Vec<String> {
    state
        .lock()
        .unwrap()
        .recent_dirs
        .iter()
        .map(|p| p.display().to_string())
        .collect()
}

// ---------------------------------------------------------------------------
// editing (3b)
// ---------------------------------------------------------------------------

/// Texto inicial de `EditValue`/`EditString`: `Tag.ToString()` del nodo
/// (escalares/string) o el nombre del árbol raíz del fichero
/// (`NbtFileDataNode.RenameNode` → `_tree.Name ?? ""`).
#[tauri::command]
pub fn read_value(id: usize, state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    let t = tree(&state)?;
    match &t.get(id).data {
        NodeData::Scalar { tag } => Ok(tag.to_string_display()),
        NodeData::NbtFile { tree: Some(tr), .. } | NodeData::Schematic { tree: Some(tr), .. } => {
            Ok(tr.name().to_string())
        }
        NodeData::NbtFile { .. } | NodeData::Schematic { .. } => Ok(String::new()),
        _ => Err("Node has no editable value".to_string()),
    }
}

/// `TagDataNode.RenameNode` (nombre de tag, form EditName) o
/// `NbtFileDataNode.RenameNode` (nombre del árbol raíz, form EditString).
#[tauri::command]
pub fn set_name(id: usize, name: String, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let kind = {
        let t = tree(&state)?;
        t.kind(id)
    };
    let mut t = tree_mut(&state)?;
    match kind {
        DataNodeKind::NbtFile | DataNodeKind::Schematic => {
            t.rename_nbt_file_root(id, name).map_err(|e| e.to_string())
        }
        _ => t.rename_tag_node(id, name).map_err(|e| e.to_string()),
    }
}

/// `TagDataNode.EditScalarValue` — parsea `value` según el kind del nodo.
#[tauri::command]
pub fn set_value(id: usize, value: String, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let kind = {
        let t = tree(&state)?;
        t.kind(id)
    };
    let tag = parse_value(kind, &value)
        .ok_or_else(|| "Invalid value for this tag type".to_string())?;
    let mut t = tree_mut(&state)?;
    t.set_scalar_value(id, tag).map_err(|e| e.to_string())
}

/// `EditStringValue` (nodo String).
#[tauri::command]
pub fn set_string(id: usize, value: String, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let mut t = tree_mut(&state)?;
    t.set_string_value(id, value).map_err(|e| e.to_string())
}

/// `Tag*DataNode.CreateNode(tagType)`:
/// - **Listas**: `TagListDataNode.CreateNode` — sin form upstream (nombre
///   vacío, sin size; tag default).
/// - **Contenedores nombrados** (Compound/Root/NbtFile/Schematic):
///   `CreateNodeForm` — `name` (nonempty + no duplicado, validado en la UI;
///   el backend gardea duplicados) + `size` para arrays (`new T[size]`,
///   clamped ≥ 0; ignorado en no-arrays).
///
/// Devuelve la meta del hijo creado o, si el padre no está expandido (no se
/// crea child node), la del padre (su display cambió).
#[tauri::command]
pub fn create_tag(
    parent: usize,
    tag_type: u8,
    name: Option<String>,
    size: Option<i32>,
    state: State<'_, Mutex<AppState>>,
) -> Result<NodeMeta, String> {
    let tt = TagType::from_u8(tag_type).ok_or_else(|| "Invalid tag type".to_string())?;
    let mut t = tree_mut(&state)?;
    let kind = t.kind(parent);
    let idx = if kind == DataNodeKind::List {
        t.create_tag(parent, tt).map_err(|e| e.to_string())?
    } else {
        t.create_tag_named(parent, name.unwrap_or_default(), tt, size)
            .map_err(|e| e.to_string())?
    };
    if t.get(idx).parent == Some(parent) {
        sort_children(&mut t, parent);
        Ok(meta_of(&t, idx))
    } else {
        Ok(meta_of(&t, parent))
    }
}

/// `DeleteNode` (uno o varios; ElideChildren para delete).
#[tauri::command]
pub fn delete_nodes(ids: Vec<usize>, state: State<'_, Mutex<AppState>>) -> Result<usize, String> {
    let mut t = tree_mut(&state)?;
    let mut deleted = 0;
    for id in ids {
        let kind = t.kind(id);
        let ok = match kind {
            DataNodeKind::RegionChunk => t.delete_chunk_node(id),
            _ => t.delete_tag_node(id),
        };
        if ok.map_err(|e| e.to_string())? {
            deleted += 1;
        }
    }
    Ok(deleted)
}

/// `TagDataNode.ChangeRelativePosition(offset)`.
#[tauri::command]
pub fn move_node(id: usize, offset: i32, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let mut t = tree_mut(&state)?;
    t.move_node(id, offset).map_err(|e| e.to_string())
}

/// `CopyNode` → clipboard.
#[tauri::command]
pub fn copy_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let name = {
        let t = tree(&state)?;
        t.node_name(id).unwrap_or_default()
    };
    let tag = {
        let t = tree(&state)?;
        t.tag_of(id).ok_or_else(|| "Node has no tag".to_string())?
    };
    let mut st = state.lock().unwrap();
    st.clipboard = Some(NbtClipboard::new(name, tag));
    Ok(())
}

/// `TagDataNode.CutNode()` — CopyToClipboard + TagParent.DeleteTag + remove.
/// (Los nodos de fichero no tienen cap Cut; solo tag nodes.)
#[tauri::command]
pub fn cut_node(id: usize, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    // CopyToClipboard
    let name = {
        let t = tree(&state)?;
        t.node_name(id).unwrap_or_default()
    };
    let tag = {
        let t = tree(&state)?;
        t.tag_of(id).ok_or_else(|| "Node has no tag".to_string())?
    };
    {
        let mut st = state.lock().unwrap();
        st.clipboard = Some(NbtClipboard::new(name, tag));
    }
    // DeleteTag + remove del árbol
    let mut t = tree_mut(&state)?;
    if !t.kind(id).is_tag_type() {
        return Err("Node has no tag".to_string());
    }
    t.delete_tag_node(id).map_err(|e| e.to_string())?;
    Ok(())
}

/// `PasteNode(parent)` → clipboard.
#[tauri::command]
pub fn paste_into(parent: usize, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let clip = {
        let st = state.lock().unwrap();
        st.clipboard.clone()
    };
    let clip = clip.ok_or_else(|| "Clipboard is empty".to_string())?;
    let mut t = tree_mut(&state)?;
    t.paste_into(parent, &clip).map_err(|e| e.to_string())
}

/// Paths de la CLI (asociación de ficheros); el frontend los abre al montar.
#[tauri::command]
pub fn startup_paths(state: State<'_, Mutex<AppState>>) -> Vec<String> {
    state
        .lock()
        .unwrap()
        .startup_paths
        .iter()
        .map(|p| p.display().to_string())
        .collect()
}

// ---------------------------------------------------------------------------
// hex editor (3c) — `Tag*DataNode.Edit*HexValue` + Import/Export del form
// ---------------------------------------------------------------------------

/// Datos del array para el HexEditor: `ByteArrayFormData`
/// (`Data` little-endian + `BytesPerElement`).
///
/// `rename_all = "camelCase"` por el mismo motivo que [`crate::meta::NodeMeta`]
/// (Tauri no convierte respuestas; test: `tests::array_data_serializes_camel_case`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrayData {
    pub bytes: Vec<u8>,
    pub bytes_per_elem: u8,
}

/// `EditByteHexValue`/`EditShortHexValue`/`EditIntHexValue`/
/// `EditLongHexValue` — extracción de los bytes del tag (BitConverter LE).
#[tauri::command]
pub fn read_array(id: usize, state: State<'_, Mutex<AppState>>) -> Result<ArrayData, String> {
    let t = tree(&state)?;
    let tag = t.tag_of(id).ok_or_else(|| "Node has no tag".to_string())?;
    let (bytes, bytes_per_elem) = nbt_core::tree::node::array_to_bytes(&tag)
        .ok_or_else(|| "Node is not an array tag".to_string())?;
    Ok(ArrayData {
        bytes,
        bytes_per_elem,
    })
}

/// Mitad de aplicación de `Edit*HexValue` (`tag.ToTag*Array().Data = ...`,
/// reemplazo completo con descarte de bytes parciales) + `IsDataModified`.
#[tauri::command]
pub fn set_array(id: usize, bytes: Vec<u8>, state: State<'_, Mutex<AppState>>) -> Result<bool, String> {
    let kind = {
        let t = tree(&state)?;
        t.kind(id)
    };
    let tag = nbt_core::tree::node::bytes_to_array(kind, &bytes)
        .ok_or_else(|| "Node is not an array tag".to_string())?;
    let mut t = tree_mut(&state)?;
    t.set_scalar_value(id, tag).map_err(|e| e.to_string())
}

/// `HexEditor.ImportRaw` — `File.OpenRead(path)` + lectura completa.
#[tauri::command]
pub fn read_file_bytes(path: String) -> Result<Vec<u8>, String> {
    std::fs::read(&path).map_err(|e| e.to_string())
}

/// `HexEditor.ExportRaw`/`ExportText` — `File.Open(path, Create, Write, None)`
/// (crea/trunca).
#[tauri::command]
pub fn write_file_bytes(path: String, bytes: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nbt_core::tags::node::TagNode;

    /// Mismo wire format que [`super::super::meta::tests::node_meta_serializes_camel_case`]:
    /// `ByteArrayFormData.BytesPerElement` → `bytesPerElem` en el frontend.
    #[test]
    fn array_data_serializes_camel_case() {
        let v = serde_json::to_value(ArrayData {
            bytes: vec![1, 2, 3],
            bytes_per_elem: 2,
        })
        .unwrap();
        assert_eq!(v["bytes"], serde_json::json!([1, 2, 3]));
        assert_eq!(v["bytesPerElem"], serde_json::json!(2));
        assert!(v.get("bytes_per_elem").is_none());
    }

    /// Regresión del bug latente 3a→3c (encontrado en 3d): `tree_mut`
    /// devolvía un **clone** del `NodeTree` y los comandos de mutación
    /// (expand/collapse, rename, set_value, create/delete/move, cut/paste,
    /// save) mutaban el clon que se descartaba → **nada persistía**. El
    /// síntoma ya estaba anotado en 3a ("Enter (toggle expand) sobre `data`
    /// no mostró children") pero se atribuyó a la regresión uinput/KWin y
    /// nunca se diagnosticó.
    ///
    /// [`tree_mut`] ahora devuelve un [`TreeMut`] que derefencia **in situ**
    /// al árbol de `AppState`: las mutaciones deben sobrevivir al drop del
    /// guard.
    #[test]
    fn tree_mut_persists_in_place() {
        let state = Mutex::new(AppState::new());
        // Árbol mínimo: root sintético + un hijo Int.
        let mut t = NodeTree::new(DataNode::new(
            DataNodeKind::Root,
            NodeData::Root {
                name: String::new(),
                display: String::new(),
                tag: TagNodeCompound::new(),
            },
        ));
        let root = t.root();
        let child = t.push(DataNode::new(
            DataNodeKind::Int,
            NodeData::Scalar {
                tag: TagNode::Int(7),
            },
        ));
        t.add_child(root, child);
        state.lock().unwrap().tree = Some(t);

        // Mutar vía tree_mut (expand + cambiar el valor).
        {
            let mut tm = tree_mut(&state).unwrap();
            tm.get_mut(child).is_expanded = true;
            assert!(tm.set_scalar_value(child, TagNode::Int(99)).unwrap());
        } // drop TreeMut → libera el Mutex

        // Las mutaciones deben estar en el árbol persistido.
        let st = state.lock().unwrap();
        let t = st.tree.as_ref().unwrap();
        assert!(t.get(child).is_expanded, "expand debe persistir");
        let tag = t.tag_of(child).unwrap();
        assert_eq!(
            tag.to_tag_long().unwrap(),
            99,
            "set_scalar_value debe persistir"
        );
        assert!(t.get(child).is_modified(), "la edición marca modified");
    }

    /// `tree_mut` sobre un estado sin árbol conserva el contrato de error.
    #[test]
    fn tree_mut_errors_without_tree() {
        let state = Mutex::new(AppState::new());
        assert!(tree_mut(&state).is_err());
    }

    /// `minecraft_save_dir`: candidatos = `$HOME/.minecraft/saves` primero y
    /// el fallback XDG data después (orden de `OpenMinecraftDirectory`).
    #[test]
    fn save_dir_candidates_order() {
        let home = Path::new("/home/u");
        let c = save_dir_candidates(home, Some(Path::new("/home/u/.local/share")));
        assert_eq!(
            c,
            vec![
                PathBuf::from("/home/u/.minecraft/saves"),
                PathBuf::from("/home/u/.local/share/minecraft/saves"),
            ]
        );
        // Sin fallback XDG (Xdg_data None) sólo el candidato home.
        let c2 = save_dir_candidates(home, None);
        assert_eq!(c2, vec![PathBuf::from("/home/u/.minecraft/saves")]);
    }
}