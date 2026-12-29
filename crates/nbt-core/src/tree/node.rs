//! Port de `NBTExplorer.Model.DataNode` y sus derivados — el árbol de nodos.
//!
//! En C# es una jerarquía de clases con `DataNodeCollection` (SnapshotList)
//! y capacidades por subclase. Aquí es una **arena** (`NodeTree`):
//!
//! - [`DataNode`] = un nodo (kind + datos + flags + caps + parent/children).
//! - [`NodeData`] = el payload por kind (árbol, región, directorio, compound,
//!   lista, escalar, raíz).
//! - Los nodos hoja de tag **poseen su `TagNode`**; los contenedores
//!   (NbtFile/RegionChunk/Root) **sincronizan** sus hijos en el compound raíz
//!   al guardar. Equivale a C# donde `CompoundTagContainer` envuelve el mismo
//!   `TagNodeCompound` que `NbtTree.Root` y lo mutea in-place.
//!
//! Orden de expansión (fiel):
//! - `NbtFileDataNode`/`TagCompoundDataNode`/`RootDataNode`: `SortedList<TagKey>`
//!   → (TagType, nombre **culture-aware** — `String.Compare(x, y, false)`).
//! - `RegionChunkDataNode`: **sin ordenar** (orden de inserción del compound).
//! - `TagListDataNode`: orden de índices.
//! - `RegionFileDataNode`/`CubicRegionDataNode`: `for x in 0..32 { for z in 0..32 }`.
//! - `DirectoryDataNode`: directorios primero, luego ficheros (registry).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::error::{NbtError, Result};
use crate::sources::nbt_file::{CompressionType, NbtFile};
use crate::sources::region_file::{NamePattern, RegionFile, SectorParams};
use crate::sources::schematic::Schematic;
use crate::tags::io::NbtTree;
use crate::tags::node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
use crate::tags::tag_type::TagType;

use super::clipboard::NbtClipboard;
use super::registry::FileTypeRegistry;

// ---------------------------------------------------------------------------
// DataNodeKind
// ---------------------------------------------------------------------------

/// Kind de un nodo de datos (las "subclases" de C#).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataNodeKind {
    /// `NbtFileDataNode` — fichero .dat/.nbt/…
    NbtFile,
    /// `SchematicDataNode` — .schematic con verificación de esquema.
    Schematic,
    /// `RegionFileDataNode` — región anvil `r.X.Y.mca|mcr`.
    RegionFile,
    /// `CubicRegionDataNode` — región cúbica `r2.X.Y.Z.mca|mcr`.
    CubicRegion,
    /// `DirectoryDataNode` — directorio del sistema de ficheros.
    Directory,
    /// `RegionChunkDataNode` — chunk dentro de una región.
    RegionChunk,
    /// `RootDataNode` — raíz de un `NbtTree` suelto (vista de árbol).
    Root,
    /// `TagCompoundDataNode`.
    Compound,
    /// `TagListDataNode`.
    List,
    /// `TagByteDataNode`.
    Byte,
    /// `TagShortDataNode`.
    Short,
    /// `TagIntDataNode`.
    Int,
    /// `TagLongDataNode`.
    Long,
    /// `TagFloatDataNode`.
    Float,
    /// `TagDoubleDataNode`.
    Double,
    /// `TagByteArrayDataNode`.
    ByteArray,
    /// `TagStringDataNode`.
    Str,
    /// `TagIntArrayDataNode`.
    IntArray,
    /// `TagLongArrayDataNode`.
    LongArray,
    /// `TagShortArrayDataNode`.
    ShortArray,
}

impl DataNodeKind {
    /// `DataNode.IsContainerType`.
    pub fn is_container_type(self) -> bool {
        matches!(
            self,
            DataNodeKind::NbtFile
                | DataNodeKind::Schematic
                | DataNodeKind::RegionFile
                | DataNodeKind::CubicRegion
                | DataNodeKind::Directory
                | DataNodeKind::RegionChunk
                | DataNodeKind::Root
                | DataNodeKind::Compound
                | DataNodeKind::List
        )
    }

    /// `node as TagDataNode` — los kinds que son nodos de tag (el cast de
    /// C# que gatea `SearchWorker.TestNode` y `NodeName`/`NodeDisplay`).
    pub fn is_tag_type(self) -> bool {
        matches!(
            self,
            DataNodeKind::Compound
                | DataNodeKind::List
                | DataNodeKind::Byte
                | DataNodeKind::Short
                | DataNodeKind::Int
                | DataNodeKind::Long
                | DataNodeKind::Float
                | DataNodeKind::Double
                | DataNodeKind::ByteArray
                | DataNodeKind::Str
                | DataNodeKind::IntArray
                | DataNodeKind::LongArray
                | DataNodeKind::ShortArray
        )
    }

    /// El kind de nodo que representa un `TagNode` (para `CreateFromTag`).
    pub fn from_tag(tag: &TagNode) -> Self {
        match tag {
            TagNode::Compound(_) => DataNodeKind::Compound,
            TagNode::List(_) => DataNodeKind::List,
            TagNode::Byte(_) => DataNodeKind::Byte,
            TagNode::Short(_) => DataNodeKind::Short,
            TagNode::Int(_) => DataNodeKind::Int,
            TagNode::Long(_) => DataNodeKind::Long,
            TagNode::Float(_) => DataNodeKind::Float,
            TagNode::Double(_) => DataNodeKind::Double,
            TagNode::ByteArray(_) => DataNodeKind::ByteArray,
            TagNode::Str(_) => DataNodeKind::Str,
            TagNode::IntArray(_) => DataNodeKind::IntArray,
            TagNode::LongArray(_) => DataNodeKind::LongArray,
            TagNode::ShortArray(_) => DataNodeKind::ShortArray,
            TagNode::Null => DataNodeKind::Byte, // TagNodeNull no tiene nodo; fallback
        }
    }
}

// ---------------------------------------------------------------------------
// NodeCapabilities
// ---------------------------------------------------------------------------

/// Port de `NBTExplorer.Model.NodeCapabilities` (flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeCapabilities(u32);

impl NodeCapabilities {
    pub const NONE: Self = Self(0);
    pub const CUT: Self = Self(0x1);
    pub const COPY: Self = Self(0x2);
    pub const PASTE_INTO: Self = Self(0x4);
    pub const RENAME: Self = Self(0x8);
    pub const EDIT: Self = Self(0x10);
    pub const DELETE: Self = Self(0x20);
    pub const CREATE_TAG: Self = Self(0x40);
    pub const SEARCH: Self = Self(0x80);
    pub const REORDER: Self = Self(0x100);
    pub const REFRESH: Self = Self(0x200);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for NodeCapabilities {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for NodeCapabilities {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Caps de un nodo contenedor de tags (`TagDataNode.Container`).
fn container_caps(named: bool, ordered: bool) -> NodeCapabilities {
    let mut c = NodeCapabilities::COPY
        | NodeCapabilities::CREATE_TAG
        | NodeCapabilities::CUT
        | NodeCapabilities::DELETE
        | NodeCapabilities::PASTE_INTO
        | NodeCapabilities::SEARCH;
    if named {
        c |= NodeCapabilities::RENAME;
    }
    if ordered {
        c |= NodeCapabilities::REORDER;
    }
    c
}

/// Caps de un nodo escalar (`TagDataNode`).
fn scalar_caps(named: bool, ordered: bool) -> NodeCapabilities {
    let mut c = NodeCapabilities::COPY
        | NodeCapabilities::CUT
        | NodeCapabilities::DELETE
        | NodeCapabilities::EDIT;
    if named {
        c |= NodeCapabilities::RENAME;
    }
    if ordered {
        c |= NodeCapabilities::REORDER;
    }
    c
}

/// Caps de un nodo de fichero/directorio/rising.
fn kind_caps(kind: DataNodeKind) -> NodeCapabilities {
    match kind {
        DataNodeKind::NbtFile | DataNodeKind::Schematic => {
            NodeCapabilities::CREATE_TAG
                | NodeCapabilities::PASTE_INTO
                | NodeCapabilities::SEARCH
                | NodeCapabilities::REFRESH
                | NodeCapabilities::RENAME
        }
        DataNodeKind::RegionFile
        | DataNodeKind::CubicRegion
        | DataNodeKind::Directory => {
            NodeCapabilities::SEARCH | NodeCapabilities::REFRESH
        }
        DataNodeKind::RegionChunk => {
            NodeCapabilities::CREATE_TAG
                | NodeCapabilities::PASTE_INTO
                | NodeCapabilities::SEARCH
                | NodeCapabilities::DELETE
        }
        DataNodeKind::Root => container_caps(false, false),
        DataNodeKind::Compound => container_caps(true, false),
        DataNodeKind::List => container_caps(false, true),
        _ => NodeCapabilities::NONE,
    }
}

// ---------------------------------------------------------------------------
// TagKey
// ---------------------------------------------------------------------------

/// Port de `NBTExplorer.Model.TagKey` — clave de ordenación de hijos:
/// primero `TagType` (numérico), luego nombre (`String.Compare(name, other,
/// false)` — **culture-aware**, ver [`culture_cmp`]).
///
/// CIL verificado (NBTModel 2.8.0, `TagKey::Compare` 0x0600018e):
/// `typeDiff = (int)x.TagType - (int)y.TagType; if (typeDiff != 0) return
/// typeDiff; return String.Compare(x.Name, y.Name, false);`
#[derive(Debug, Clone)]
pub struct TagKey {
    pub name: String,
    pub tag_type: TagType,
}

impl TagKey {
    pub fn new(name: impl Into<String>, tag_type: TagType) -> Self {
        Self { name: name.into(), tag_type }
    }
}

impl Ord for TagKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let type_diff = self.tag_type as i32 - other.tag_type as i32;
        if type_diff != 0 {
            return type_diff.cmp(&0);
        }
        culture_cmp(&self.name, &other.name)
    }
}

impl PartialOrd for TagKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for TagKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for TagKey {}

/// `String.Compare(x, y, false)` — comparación **cultural** (wine + `LANG=C`
/// → cultura invariante): en el nivel primario se ignoran los caracteres
/// "variables" (puntuación, símbolos, espacios, controles, marcas); solo
/// cuentan los alfanuméricos, case-insensitive. Desempate: ordinal (nivel
/// secundario/terciario ≈ ordinal para ASCII).
///
/// Evidencia (oráculo Mineshaft 1.12.2): `"[27,-17]"` vs `"[-6,-24]"` →
/// primarias `"2717"` vs `"624"` → `"[27,-17]"` primero (el oráculo lo
/// muestra así; ordinal daría `"-"(0x2D) < "2"(0x32)` → orden inverso).
fn culture_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ka = primary_key(a);
    let kb = primary_key(b);
    ka.cmp(&kb).then_with(|| a.cmp(b))
}

/// Clave primaria: solo alfanuméricos, en minúsculas (resto ignorable).
fn primary_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

// ---------------------------------------------------------------------------
// NodeData
// ---------------------------------------------------------------------------

/// Payload de un nodo según su kind.
#[derive(Debug, Clone)]
pub enum NodeData {
    /// `NbtFileDataNode`: path + compresión + árbol (lazy en expand).
    NbtFile {
        path: PathBuf,
        compression: CompressionType,
        tree: Option<NbtTree>,
    },
    /// `SchematicDataNode`: idem + verificación de esquema en expand.
    Schematic {
        path: PathBuf,
        tree: Option<NbtTree>,
    },
    /// `RegionFileDataNode` (anvil): path + región compartida + cola de
    /// borrados. El path se conserva tras `Release` para reabrir (fiel a
    /// `RegionFileDataNode._path`).
    RegionFile {
        path: PathBuf,
        region: Option<Arc<Mutex<RegionFile>>>,
        delete_queue: Vec<(i32, i32)>,
    },
    /// `CubicRegionDataNode`: región cúbica (sector 256) + cola.
    CubicRegion {
        path: PathBuf,
        region: Option<Arc<Mutex<RegionFile>>>,
        delete_queue: Vec<(i32, i32)>,
    },
    /// `DirectoryDataNode`: path del directorio.
    Directory { path: PathBuf },
    /// `RegionChunkDataNode`: región compartida + coords + árbol (lazy).
    RegionChunk {
        region: Arc<Mutex<RegionFile>>,
        x: i32,
        z: i32,
        tree: Option<NbtTree>,
    },
    /// `TagCompoundDataNode` / raíz de `NbtTree`: el compound en sí.
    Container { tag: TagNodeCompound },
    /// `TagListDataNode`: la lista en sí.
    List { tag: TagNodeList },
    /// `RootDataNode`: nombre + display + compound.
    Root {
        name: String,
        display: String,
        tag: TagNodeCompound,
    },
    /// Nodo escalar (`TagByteDataNode`…`TagShortArrayDataNode`).
    Scalar { tag: TagNode },
}

// ---------------------------------------------------------------------------
// DataNode
// ---------------------------------------------------------------------------

/// Un nodo del árbol de datos.
#[derive(Debug, Clone)]
pub struct DataNode {
    pub kind: DataNodeKind,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub data: NodeData,
    /// Nombre del tag dentro del contenedor padre (`None` en nodos de
    /// fichero/directorio/rising y en hijos de lista — estos se indexan).
    pub tag_name: Option<String>,
    pub is_expanded: bool,
    pub is_data_modified: bool,
    pub is_child_modified: bool,
    pub caps: NodeCapabilities,
    /// Marca de borrado (la arena conserva el slot; `remove_child` lo mata).
    pub dead: bool,
}

impl DataNode {
    /// Nodo nuevo con los caps default de su kind.
    pub fn new(kind: DataNodeKind, data: NodeData) -> Self {
        Self {
            kind,
            parent: None,
            children: Vec::new(),
            data,
            tag_name: None,
            is_expanded: false,
            is_data_modified: false,
            is_child_modified: false,
            caps: kind_caps(kind),
            dead: false,
        }
    }

    /// `DataNode.IsModified` = `_dataModified || _childModified`.
    pub fn is_modified(&self) -> bool {
        self.is_data_modified || self.is_child_modified
    }

    /// Construye un nodo a partir de un `NodeData` del registry (caps por kind).
    pub fn from_node_data(data: NodeData) -> Self {
        let kind = match &data {
            NodeData::NbtFile { .. } => DataNodeKind::NbtFile,
            NodeData::Schematic { .. } => DataNodeKind::Schematic,
            NodeData::RegionFile { .. } => DataNodeKind::RegionFile,
            NodeData::CubicRegion { .. } => DataNodeKind::CubicRegion,
            NodeData::Directory { .. } => DataNodeKind::Directory,
            NodeData::RegionChunk { .. } => DataNodeKind::RegionChunk,
            NodeData::Root { .. } => DataNodeKind::Root,
            NodeData::Container { .. } => DataNodeKind::Compound,
            NodeData::List { .. } => DataNodeKind::List,
            NodeData::Scalar { tag } => DataNodeKind::from_tag(tag),
        };
        Self::new(kind, data)
    }
}

// ---------------------------------------------------------------------------
// NodeTree (arena)
// ---------------------------------------------------------------------------

/// Conjunto de expansión记 (BuildExpandSet): `NodePathName → subconjunto`.
/// (struct en vez de type alias: los aliases no pueden ser recursivos.)
#[derive(Debug, Clone, Default)]
pub struct ExpandSet(BTreeMap<String, ExpandSet>);

impl ExpandSet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, key: String, value: ExpandSet) {
        self.0.insert(key, value);
    }
    pub fn get(&self, key: &str) -> Option<&ExpandSet> {
        self.0.get(key)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Arena de nodos: `nodes: Vec<DataNode>` con `root` como índice 0.
#[derive(Debug, Clone)]
pub struct NodeTree {
    nodes: Vec<DataNode>,
    root: usize,
}

impl NodeTree {
    /// Árbol nuevo con un nodo raíz.
    pub fn new(root: DataNode) -> Self {
        Self { nodes: vec![root], root: 0 }
    }

    /// Abre un fichero como raíz (FileTypeRegistry: último match gana).
    ///
    /// Port de `NBTUtil.Program.OpenFile` / `MainForm.OpenFile`:
    /// `NamePatternTest` → `NodeCreate`.
    pub fn open_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let registry = FileTypeRegistry::new();
        let data = registry
            .node_create(path)
            .ok_or_else(|| NbtError::msg("Unsupported file type"))?;
        Ok(Self::new(DataNode::from_node_data(data)))
    }

    /// Abre un directorio como raíz (`DirectoryDataNode`).
    pub fn open_dir(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if !path.is_dir() {
            return Err(NbtError::msg("Not a directory"));
        }
        let node = DataNode::new(
            DataNodeKind::Directory,
            NodeData::Directory { path: path.to_path_buf() },
        );
        Ok(Self::new(node))
    }

    pub fn root(&self) -> usize {
        self.root
    }

    pub fn get(&self, i: usize) -> &DataNode {
        &self.nodes[i]
    }

    pub fn get_mut(&mut self, i: usize) -> &mut DataNode {
        &mut self.nodes[i]
    }

    pub fn kind(&self, i: usize) -> DataNodeKind {
        self.nodes[i].kind
    }

    pub fn children(&self, i: usize) -> &[usize] {
        &self.nodes[i].children
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_alive(&self, i: usize) -> bool {
        !self.nodes[i].dead
    }

    /// Añade un nodo suelto a la arena (devuelve su índice).
    pub fn push(&mut self, node: DataNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// `DataNodeCollection.Add(item)`: asigna parent + push a children.
    pub fn add_child(&mut self, parent: usize, child: usize) {
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
    }

    /// `DataNodeCollection.Insert(index, item)`.
    pub fn insert_child(&mut self, parent: usize, index: usize, child: usize) {
        self.nodes[child].parent = Some(parent);
        let idx = index.min(self.nodes[parent].children.len());
        self.nodes[parent].children.insert(idx, child);
    }

    /// `DataNodeCollection.Remove(item)`: detach + dead.
    pub fn remove_child(&mut self, parent: usize, child: usize) {
        if let Some(pos) = self.nodes[parent]
            .children
            .iter()
            .position(|c| *c == child)
        {
            self.nodes[parent].children.remove(pos);
        }
        self.nodes[child].parent = None;
        self.nodes[child].dead = true;
    }

    /// `DataNodeCollection.RemoveAt(index)`.
    pub fn remove_child_at(&mut self, parent: usize, index: usize) -> Option<usize> {
        if index >= self.nodes[parent].children.len() {
            return None;
        }
        let child = self.nodes[parent].children.remove(index);
        self.nodes[child].parent = None;
        self.nodes[child].dead = true;
        Some(child)
    }

    /// `DataNodeCollection.Clear()`: detach de todos + dead.
    pub fn clear_children(&mut self, parent: usize) {
        for c in self.nodes[parent].children.clone() {
            self.nodes[c].parent = None;
            self.nodes[c].dead = true;
        }
        self.nodes[parent].children.clear();
    }

    // -- names ---------------------------------------------------------------

    /// `DataNode.NodeName` (None si no tiene nombre).
    pub fn node_name(&self, i: usize) -> Option<String> {
        match self.nodes[i].kind {
            DataNodeKind::NbtFile | DataNodeKind::Schematic => {
                self.file_name_of(i).map(|s| s.to_string())
            }
            DataNodeKind::RegionFile | DataNodeKind::CubicRegion => {
                self.file_name_of(i).map(|s| s.to_string())
            }
            DataNodeKind::Directory => {
                self.file_name_of(i).map(|s| s.to_string())
            }
            DataNodeKind::RegionChunk => None,
            DataNodeKind::Root => match &self.nodes[i].data {
                NodeData::Root { name, .. } => Some(name.clone()),
                _ => None,
            },
            _ => {
                // TagDataNode.NodeName: solo si el padre es contenedor
                // nombrado (Compound, NbtFile, Schematic, RegionChunk, Root).
                let parent = self.nodes[i].parent?;
                if matches!(
                    self.nodes[parent].kind,
                    DataNodeKind::Compound
                        | DataNodeKind::NbtFile
                        | DataNodeKind::Schematic
                        | DataNodeKind::RegionChunk
                        | DataNodeKind::Root
                ) {
                    self.nodes[i].tag_name.clone()
                } else {
                    None
                }
            }
        }
    }

    /// `DataNode.NodePathName`.
    pub fn node_path_name(&self, i: usize) -> String {
        match self.nodes[i].kind {
            DataNodeKind::NbtFile
            | DataNodeKind::Schematic
            | DataNodeKind::RegionFile
            | DataNodeKind::CubicRegion => {
                self.file_name_of(i).unwrap_or_default().to_string()
            }
            DataNodeKind::Directory => dir_path_name(self.dir_path(i)),
            DataNodeKind::RegionChunk => match &self.nodes[i].data {
                NodeData::RegionChunk { x, z, .. } => format!("{x}.{z}"),
                _ => String::new(),
            },
            DataNodeKind::Root => match &self.nodes[i].data {
                NodeData::Root { name, .. } => name.clone(),
                _ => String::new(),
            },
            _ => {
                // TagDataNode.NodePathName: contenedor ordenado → índice
                if let Some(parent) = self.nodes[i].parent {
                    if self.nodes[parent].kind == DataNodeKind::List {
                        if let Some(pos) =
                            self.nodes[parent].children.iter().position(|c| *c == i)
                        {
                            return pos.to_string();
                        }
                    }
                }
                self.nodes[i].tag_name.clone().unwrap_or_default()
            }
        }
    }

    /// `DataNode.NodeDisplay`.
    pub fn node_display(&self, i: usize) -> String {
        let node = &self.nodes[i];
        match node.kind {
            DataNodeKind::NbtFile | DataNodeKind::Schematic => {
                let name = self.file_name_of(i).unwrap_or_default();
                match &node.data {
                    NodeData::NbtFile { tree: Some(tree), .. }
                    | NodeData::Schematic { tree: Some(tree), .. } => {
                        match tree.root() {
                            Some(root) => {
                                let count = root.len();
                                if !tree.name().is_empty() {
                                    format!("{name} [{}: {count} entries]", tree.name())
                                } else {
                                    format!("{name} [{count} entries]")
                                }
                            }
                            None => name.to_string(),
                        }
                    }
                    _ => name.to_string(),
                }
            }
            DataNodeKind::RegionFile | DataNodeKind::CubicRegion => {
                self.file_name_of(i).unwrap_or_default().to_string()
            }
            DataNodeKind::Directory => {
                self.file_name_of(i).unwrap_or_default().to_string()
            }
            DataNodeKind::RegionChunk => {
                let (region, x, z) = match &node.data {
                    NodeData::RegionChunk { region, x, z, .. } => (region.clone(), *x, *z),
                    _ => return String::new(),
                };
                let key = lock(&region).parse_coordinates_from_name();
                let mut display = format!("Chunk [{x}, {z}]");
                if !key.is_invalid() {
                    display.push_str(&format!(
                        "        in world at ({}, {})",
                        key.x() * 32 + x,
                        key.z() * 32 + z
                    ));
                }
                display
            }
            DataNodeKind::Root => match &node.data {
                NodeData::Root { display, .. } => display.clone(),
                _ => String::new(),
            },
            DataNodeKind::Compound | DataNodeKind::List => {
                let count = self.tag_count(i);
                let prefix = self.display_prefix(i);
                let entry = if count == 1 { " entry" } else { " entries" };
                format!("{prefix}{count}{entry}")
            }
            DataNodeKind::ByteArray
            | DataNodeKind::IntArray
            | DataNodeKind::ShortArray
            | DataNodeKind::LongArray => {
                // Tag*ArrayDataNode.NodeDisplay: `NodeDisplayPrefix + Data.Length + " <unit>"`
                // (units: "bytes" / "integers" / "shorts" / "long integers").
                let prefix = self.display_prefix(i);
                let (count, unit) = match &node.data {
                    NodeData::Scalar { tag } => match tag {
                        TagNode::ByteArray(b) => (b.len(), "bytes"),
                        TagNode::IntArray(a) => (a.len(), "integers"),
                        TagNode::ShortArray(a) => (a.len(), "shorts"),
                        TagNode::LongArray(a) => (a.len(), "long integers"),
                        _ => (0, ""),
                    },
                    _ => (0, ""),
                };
                format!("{prefix}{count} {unit}")
            }
            _ => {
                // escalar: prefix + Tag.ToString()
                let prefix = self.display_prefix(i);
                let tag = match &node.data {
                    NodeData::Scalar { tag } => tag.to_string_display(),
                    _ => String::new(),
                };
                format!("{prefix}{tag}")
            }
        }
    }

    /// `DataNode.NodePath` — `/name/.../name` (`*` si el nombre es vacío).
    pub fn node_path(&self, i: usize) -> String {
        let mut name = self.node_path_name(i);
        if name.is_empty() {
            name = "*".to_string();
        }
        match self.nodes[i].parent {
            Some(p) => format!("{}/{}", self.node_path(p), name),
            None => format!("/{}", name),
        }
    }

    /// `TagDataNode.Container.TagCount`.
    pub fn tag_count(&self, i: usize) -> usize {
        match &self.nodes[i].data {
            NodeData::Container { tag } => tag.len(),
            NodeData::List { tag } => tag.len(),
            NodeData::Root { tag, .. } => tag.len(),
            NodeData::NbtFile { tree: Some(tree), .. }
            | NodeData::Schematic { tree: Some(tree), .. } => {
                tree.root().map_or(0, |r| r.len())
            }
            NodeData::RegionChunk { tree: Some(tree), .. } => {
                tree.root().map_or(0, |r| r.len())
            }
            _ => 0,
        }
    }

    /// `TagDataNode.NodeDisplayPrefix` — `"name: "` o `""`.
    fn display_prefix(&self, i: usize) -> String {
        match self.node_name(i) {
            Some(name) if !name.is_empty() => format!("{name}: "),
            _ => String::new(),
        }
    }

    fn file_name_of(&self, i: usize) -> Option<String> {
        let path = match &self.nodes[i].data {
            NodeData::NbtFile { path, .. }
            | NodeData::Schematic { path, .. }
            | NodeData::Directory { path }
            | NodeData::RegionFile { path, .. }
            | NodeData::CubicRegion { path, .. } => path.as_path(),
            _ => return None,
        };
        path.file_name().map(|s| s.to_string_lossy().to_string())
    }

    fn dir_path(&self, i: usize) -> &Path {
        match &self.nodes[i].data {
            NodeData::Directory { path } => path.as_path(),
            _ => Path::new(""),
        }
    }

    /// El compound "dueño" de un nodo contenedor, cargándolo si es lazy.
    ///
    /// Equivale a `NbtFileDataNode._container` (CompoundTagContainer sobre
    /// el árbol), `RootDataNode.Tag`, `RegionChunkDataNode` (árbol lazy),
    /// `TagCompoundDataNode.Tag`. En C# el árbol de un fichero/chunk existe
    /// desde la creación (2.8.0); aquí se carga a demanda.
    fn ensure_compound(&mut self, i: usize) -> Option<&mut TagNodeCompound> {
        // Fase 1 (read-only): ¿hace falta cargar el árbol lazy?
        let needs_load = matches!(
            &self.nodes[i].data,
            NodeData::NbtFile { tree: None, .. }
                | NodeData::Schematic { tree: None, .. }
                | NodeData::RegionChunk { tree: None, .. }
        );
        if needs_load {
            match self.nodes[i].kind {
                DataNodeKind::NbtFile | DataNodeKind::Schematic => {
                    let _ = self.load_file_tree(i);
                }
                DataNodeKind::RegionChunk => {
                    if let NodeData::RegionChunk { region, x, z, tree } = &mut self.nodes[i].data {
                        if let Ok(Some(t)) = lock(region).get_chunk(*x, *z) {
                            *tree = Some(t);
                        }
                    }
                }
                _ => {}
            }
        }
        // Fase 2: borrow del compound dueño.
        match &mut self.nodes[i].data {
            NodeData::Container { tag } => Some(tag),
            NodeData::Root { tag, .. } => Some(tag),
            NodeData::NbtFile { tree: Some(t), .. }
            | NodeData::Schematic { tree: Some(t), .. }
            | NodeData::RegionChunk { tree: Some(t), .. } => t.root_mut(),
            _ => None,
        }
    }

    /// El `TagNode` que posea el nodo (compound/lista/escalar).
    pub fn tag_of(&self, i: usize) -> Option<TagNode> {
        match &self.nodes[i].data {
            NodeData::Container { tag } => Some(TagNode::Compound(tag.clone())),
            NodeData::List { tag } => Some(TagNode::List(tag.clone())),
            NodeData::Scalar { tag } => Some(tag.clone()),
            _ => None,
        }
    }

    // -- expand ---------------------------------------------------------------

    /// `DataNode.Expand()` — lazy: expand_core + flag.
    pub fn expand(&mut self, i: usize) -> Result<()> {
        if !self.nodes[i].is_expanded {
            self.expand_core(i)?;
            self.nodes[i].is_expanded = true;
        }
        Ok(())
    }

    fn expand_core(&mut self, i: usize) -> Result<()> {
        match self.nodes[i].kind {
            DataNodeKind::NbtFile | DataNodeKind::Schematic => {
                self.load_file_tree(i)?;
                let entries = self.root_entries(i, true);
                for (name, tag) in entries {
                    self.create_tag_child(i, name, tag);
                }
            }
            DataNodeKind::RegionFile | DataNodeKind::CubicRegion => {
                self.open_region(i)?;
                let region = self.region_arc(i).clone();
                let mut children = Vec::new();
                for x in 0..32 {
                    for z in 0..32 {
                        if lock(&region).has_chunk(x, z) {
                            let node = DataNode::new(
                                DataNodeKind::RegionChunk,
                                NodeData::RegionChunk {
                                    region: region.clone(),
                                    x,
                                    z,
                                    tree: None,
                                },
                            );
                            let idx = self.push(node);
                            children.push(idx);
                        }
                    }
                }
                for c in children {
                    self.add_child(i, c);
                }
            }
            DataNodeKind::Directory => {
                let path = self.dir_path(i).to_path_buf();
                let mut dirs: Vec<PathBuf> = Vec::new();
                let mut files: Vec<PathBuf> = Vec::new();
                for entry in std::fs::read_dir(&path)? {
                    let entry = entry?;
                    let p = entry.path();
                    if p.is_dir() {
                        dirs.push(p);
                    } else {
                        files.push(p);
                    }
                }
                // C#: GetDirectories + GetFiles (orden del FS); ordenamos por
                // nombre para determinismo.
                dirs.sort();
                files.sort();
                for d in dirs {
                    let node = DataNode::new(
                        DataNodeKind::Directory,
                        NodeData::Directory { path: d },
                    );
                    let idx = self.push(node);
                    self.add_child(i, idx);
                }
                let registry = FileTypeRegistry::new();
                for f in files {
                    // C#: bucle sin break → el ÚLTIMO tipo que matchea gana.
                    if let Some(data) = registry.node_create(&f) {
                        let node = DataNode::from_node_data(data);
                        let idx = self.push(node);
                        self.add_child(i, idx);
                    }
                }
            }
            DataNodeKind::RegionChunk => {
                if let NodeData::RegionChunk { region, x, z, tree } = &mut self.nodes[i].data {
                    if tree.is_none() {
                        *tree = lock(region).get_chunk(*x, *z)?;
                    }
                }
                // RegionChunkDataNode.ExpandCore: SIN ordenar (Values)
                let entries = self.root_entries(i, false);
                for (name, tag) in entries {
                    self.create_tag_child(i, name, tag);
                }
            }
            DataNodeKind::Root | DataNodeKind::Compound => {
                let entries = self.root_entries(i, true);
                for (name, tag) in entries {
                    self.create_tag_child(i, name, tag);
                }
            }
            DataNodeKind::List => {
                let entries: Vec<(String, TagNode)> = match &self.nodes[i].data {
                    NodeData::List { tag } => tag
                        .items()
                        .iter()
                        .enumerate()
                        .map(|(n, t)| (n.to_string(), t.clone()))
                        .collect(),
                    _ => Vec::new(),
                };
                for (name, tag) in entries {
                    self.create_tag_child(i, name, tag);
                }
            }
            _ => {} // escalares: sin hijos
        }
        Ok(())
    }

    /// Carga perezosa del árbol de un fichero NBT/Schematic.
    fn load_file_tree(&mut self, i: usize) -> Result<()> {
        match &mut self.nodes[i].data {
            NodeData::NbtFile { path, compression, tree } => {
                if tree.is_none() {
                    let f = NbtFile::new(path);
                    *tree = Some(f.read_with(*compression)?);
                }
            }
            NodeData::Schematic { path, tree }
                if tree.is_none() => {
                    let f = NbtFile::new(path);
                    *tree = Some(f.read()?);
                }
            _ => {}
        }
        Ok(())
    }

    /// Abre la región (lazy) de un nodo RegionFile/CubicRegion. El path se
    /// conserva en el nodo (fiel a `_path`), así que reabrir tras Release
    /// funciona.
    fn open_region(&mut self, i: usize) -> Result<()> {
        let (path, opened) = match &self.nodes[i].data {
            NodeData::RegionFile { path, region, .. } => (path.clone(), region.is_some()),
            NodeData::CubicRegion { path, region, .. } => (path.clone(), region.is_some()),
            _ => return Ok(()),
        };
        if opened {
            return Ok(());
        }
        match &mut self.nodes[i].data {
            NodeData::RegionFile { region, .. } => {
                *region = Some(Arc::new(Mutex::new(RegionFile::new(path)?)));
            }
            NodeData::CubicRegion { region, .. } => {
                *region = Some(Arc::new(Mutex::new(RegionFile::with_params(
                    path,
                    SectorParams::cubic(),
                    NamePattern::Cubic,
                )?)));
            }
            _ => {}
        }
        Ok(())
    }

    fn region_arc(&self, i: usize) -> &Arc<Mutex<RegionFile>> {
        match &self.nodes[i].data {
            NodeData::RegionFile { region: Some(r), .. }
            | NodeData::CubicRegion { region: Some(r), .. } => r,
            _ => unreachable!(),
        }
    }

    /// Entradas (nombre, tag) del compound raíz del nodo i.
    ///
    /// `sorted`: `SortedList<TagKey>` (NbtFile/Compound/Root) o orden de
    /// inserción (RegionChunk).
    fn root_entries(&self, i: usize, sorted: bool) -> Vec<(String, TagNode)> {
        let compound: Option<&TagNodeCompound> = match &self.nodes[i].data {
            NodeData::NbtFile { tree: Some(tree), .. }
            | NodeData::Schematic { tree: Some(tree), .. } => tree.root(),
            NodeData::RegionChunk { tree: Some(tree), .. } => tree.root(),
            NodeData::Root { tag, .. } => Some(tag),
            NodeData::Container { tag } => Some(tag),
            _ => None,
        };
        let mut entries: Vec<(String, TagNode)> = match compound {
            Some(c) => c.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            None => Vec::new(),
        };
        if sorted {
            entries.sort_by(|a, b| {
                TagKey::new(a.0.clone(), a.1.tag_type())
                    .cmp(&TagKey::new(b.0.clone(), b.1.tag_type()))
            });
        }
        entries
    }

    /// `NBTUtil.Ops.JsonOperation.Process` (rama `NbtFileDataNode`, CIL
    /// 0x06000090): `Expand()` (puebla `Nodes` en orden TagKey) →
    /// `root.Add(child.NodeName, child.Tag)` por cada hijo `TagDataNode`
    /// (el tag es el **original** de Substrate → compuestos anidados en file
    /// order) → `JSONSerializer.Serialize(root)`.
    pub fn json_operation(&mut self, i: usize) -> String {
        let _ = self.expand(i);
        let children = self.children(i).to_vec();
        let mut root = TagNodeCompound::new();
        for c in children {
            let tag = match &self.nodes[c].data {
                NodeData::Container { tag } => TagNode::Compound(tag.clone()),
                NodeData::List { tag } => TagNode::List(tag.clone()),
                NodeData::Scalar { tag } => tag.clone(),
                NodeData::Root { tag, .. } => TagNode::Compound(tag.clone()),
                _ => continue,
            };
            let name = self.node_name(c).unwrap_or_default();
            root.insert(name, tag);
        }
        crate::tags::json::serialize(&TagNode::Compound(root))
    }

    /// Crea un nodo hijo a partir de un tag (CreateFromTag) y lo adjunta al
    /// padre. Devuelve su índice.
    fn create_tag_child(&mut self, parent: usize, name: String, tag: TagNode) -> usize {
        let kind = DataNodeKind::from_tag(&tag);
        let data = match &tag {
            TagNode::Compound(c) => NodeData::Container { tag: c.clone() },
            TagNode::List(l) => NodeData::List { tag: l.clone() },
            other => NodeData::Scalar { tag: other.clone() },
        };
        let mut node = DataNode::new(kind, data);
        node.tag_name = Some(name);
        // Caps según el kind del padre (named/ordered). Contenedores
        // nombrados: Compound, NbtFile, Schematic, RegionChunk, Root.
        let parent_kind = self.nodes[parent].kind;
        let named = matches!(
            parent_kind,
            DataNodeKind::Compound
                | DataNodeKind::NbtFile
                | DataNodeKind::Schematic
                | DataNodeKind::RegionChunk
                | DataNodeKind::Root
        );
        let ordered = parent_kind == DataNodeKind::List;
        node.caps = if matches!(kind, DataNodeKind::Compound | DataNodeKind::List) {
            container_caps(named, ordered)
        } else {
            scalar_caps(named, ordered)
        };
        let idx = self.push(node);
        self.add_child(parent, idx);
        idx
    }

    // -- release ---------------------------------------------------------------

    /// `DataNode.Release()` — recursivo + ReleaseCore + flags.
    pub fn release(&mut self, i: usize) {
        let children = self.nodes[i].children.clone();
        for c in children {
            self.release(c);
        }
        self.release_core(i);
        self.nodes[i].is_expanded = false;
        self.nodes[i].is_data_modified = false;
        self.recalc_modified(i);
    }

    fn release_core(&mut self, i: usize) {
        match &mut self.nodes[i].data {
            NodeData::NbtFile { tree, .. } | NodeData::Schematic { tree, .. } => {
                *tree = None;
                self.clear_children(i);
            }
            NodeData::RegionFile { region, .. } | NodeData::CubicRegion { region, .. } => {
                if let Some(r) = region {
                    lock(r).close();
                }
                *region = None;
                self.clear_children(i);
            }
            NodeData::RegionChunk { tree, .. } => {
                *tree = None;
                self.clear_children(i);
            }
            _ => {
                self.clear_children(i);
            }
        }
    }

    /// `DataNode.Collapse()` — solo si expandido y sin modificar.
    pub fn collapse(&mut self, i: usize) {
        if self.nodes[i].is_expanded && !self.nodes[i].is_modified() {
            self.release(i);
        }
    }

    // -- save ------------------------------------------------------------------

    /// `DataNode.Save()` — hijos modificados → SaveCore → flag.
    pub fn save(&mut self, i: usize) -> Result<()> {
        let children = self.nodes[i].children.clone();
        for c in children {
            if self.nodes[c].is_modified() {
                self.save(c)?;
            }
        }
        self.save_core(i)?;
        self.nodes[i].is_data_modified = false;
        self.recalc_modified(i);
        Ok(())
    }

    fn save_core(&mut self, i: usize) -> Result<()> {
        match self.nodes[i].kind {
            DataNodeKind::NbtFile | DataNodeKind::Schematic => {
                let (path, compression, name) = match &self.nodes[i].data {
                    NodeData::NbtFile { path, compression, tree } => {
                        (path.clone(), *compression, tree.as_ref().map(|t| t.name().to_string()))
                    }
                    NodeData::Schematic { path, tree } => {
                        (path.clone(), CompressionType::GZip, tree.as_ref().map(|t| t.name().to_string()))
                    }
                    _ => unreachable!(),
                };
                self.sync_container(i);
                let tree = match &self.nodes[i].data {
                    NodeData::NbtFile { tree: Some(t), .. }
                    | NodeData::Schematic { tree: Some(t), .. } => t.clone(),
                    _ => NbtTree::new(),
                };
                let tree = NbtTree::with_root(
                    tree.root().cloned().unwrap_or_default(),
                    name.unwrap_or_default(),
                );
                match self.nodes[i].kind {
                    DataNodeKind::NbtFile => {
                        NbtFile::new(&path).save_with(&tree, compression)?;
                    }
                    DataNodeKind::Schematic => {
                        Schematic::export(&path, &tree)?;
                    }
                    _ => {}
                }
            }
            DataNodeKind::RegionChunk => {
                let (region, x, z, name) = match &self.nodes[i].data {
                    NodeData::RegionChunk { region, x, z, tree } => {
                        (region.clone(), *x, *z, tree.as_ref().map(|t| t.name().to_string()))
                    }
                    _ => unreachable!(),
                };
                self.sync_container(i);
                let tree = match &self.nodes[i].data {
                    NodeData::RegionChunk { tree: Some(t), .. } => t.clone(),
                    _ => NbtTree::new(),
                };
                let tree = NbtTree::with_root(
                    tree.root().cloned().unwrap_or_default(),
                    name.unwrap_or_default(),
                );
                lock(&region).write_chunk(x, z, &tree)?;
            }
            DataNodeKind::RegionFile | DataNodeKind::CubicRegion => {
                let queue = match &self.nodes[i].data {
                    NodeData::RegionFile { delete_queue, .. }
                    | NodeData::CubicRegion { delete_queue, .. } => delete_queue.clone(),
                    _ => Vec::new(),
                };
                let region = self.region_arc(i).clone();
                {
                    let mut r = lock(&region);
                    for (x, z) in queue {
                        if r.has_chunk(x, z) {
                            r.delete_chunk(x, z)?;
                        }
                    }
                }
                if let NodeData::RegionFile { delete_queue, .. }
                | NodeData::CubicRegion { delete_queue, .. } = &mut self.nodes[i].data
                {
                    delete_queue.clear();
                }
            }
            DataNodeKind::Root | DataNodeKind::Compound => {
                self.sync_container(i);
            }
            DataNodeKind::List => {
                self.sync_list(i);
            }
            _ => {}
        }
        Ok(())
    }

    /// Sincroniza los hijos del nodo i en su compound (el `TagNode` que el
    /// nodo posee). Claves nuevas → al final; claves borradas → fuera; el
    /// orden de las existentes se conserva (fiel a `Dictionary` + rename).
    fn sync_container(&mut self, i: usize) {
        let children = self.nodes[i].children.clone();
        let pairs: Vec<(String, TagNode)> = children
            .iter()
            .filter_map(|c| {
                let name = self.nodes[*c].tag_name.clone()?;
                let tag = self.tag_of(*c)?;
                Some((name, tag))
            })
            .collect();

        // Sacar el compound, mutarlo y devolverlo (sin punteros).
        let taken: Option<TagNodeCompound> = match &mut self.nodes[i].data {
            NodeData::Container { tag } => Some(std::mem::take(tag)),
            NodeData::Root { tag, .. } => Some(std::mem::take(tag)),
            NodeData::NbtFile { tree: Some(tree), .. }
            | NodeData::Schematic { tree: Some(tree), .. }
            | NodeData::RegionChunk { tree: Some(tree), .. } => tree.root_mut().map(std::mem::take),
            _ => None,
        };
        let Some(mut compound) = taken else { return };
        for (name, tag) in &pairs {
            compound.insert(name.clone(), tag.clone());
        }
        compound.retain(|k, _| pairs.iter().any(|(n, _)| n == k));
        match &mut self.nodes[i].data {
            NodeData::Container { tag } => *tag = compound,
            NodeData::Root { tag, .. } => *tag = compound,
            NodeData::NbtFile { tree: Some(tree), .. }
            | NodeData::Schematic { tree: Some(tree), .. }
            | NodeData::RegionChunk { tree: Some(tree), .. } => {
                if let Some(r) = tree.root_mut() {
                    *r = compound;
                }
            }
            _ => {}
        }
    }

    /// Sincroniza los items de una lista desde sus hijos (orden = children).
    fn sync_list(&mut self, i: usize) {
        let children = self.nodes[i].children.clone();
        let items: Vec<TagNode> = children
            .iter()
            .filter_map(|c| self.tag_of(*c))
            .collect();
        if let NodeData::List { tag } = &mut self.nodes[i].data {
            let value_type = tag.value_type();
            let mut new_list = TagNodeList::new(value_type);
            for item in items {
                let _ = new_list.add(item);
            }
            *tag = new_list;
        }
    }

    // -- modified state ----------------------------------------------------------

    /// `DataNode.CalculateChildModifiedState` — recalcula `_childModified`
    /// hacia arriba desde i.
    /// `DataNode.IsDataModified = true` + propagación hacia el padre. Lo usa
    /// `SetListOperation.Clear` (NBTUtil), que fija el flag sin pasar por
    /// `add_tag`.
    pub fn mark_data_modified(&mut self, i: usize) {
        self.nodes[i].is_data_modified = true;
        self.recalc_modified(i);
    }

    fn recalc_modified(&mut self, i: usize) {
        let child_mod = self.nodes[i]
            .children
            .iter()
            .any(|c| self.nodes[*c].is_modified());
        self.nodes[i].is_child_modified = child_mod;
        if let Some(p) = self.nodes[i].parent {
            self.recalc_modified(p);
        }
    }

    // -- expand set (RefreshNode) -------------------------------------------------

    /// `BuildExpandSet(node)` — recursivo por NodePathName.
    pub fn build_expand_set(&self, i: usize) -> ExpandSet {
        let mut set = ExpandSet::new();
        for c in &self.nodes[i].children {
            set.insert(self.node_path_name(*c), self.build_expand_set(*c));
        }
        set
    }

    /// `RestoreExpandSet(node, set)`.
    pub fn restore_expand_set(&mut self, i: usize, set: &ExpandSet) -> Result<()> {
        self.expand(i)?;
        let children = self.nodes[i].children.clone();
        for c in children {
            if let Some(sub) = set.get(&self.node_path_name(c)) {
                self.restore_expand_set(c, sub)?;
            }
        }
        Ok(())
    }

    /// `DataNode.RefreshNode()`.
    pub fn refresh_node(&mut self, i: usize) -> Result<bool> {
        let set = self.build_expand_set(i);
        self.release(i);
        self.restore_expand_set(i, &set)?;
        Ok(true)
    }

    // -- operaciones de edición (seams FormRegistry → UI) --------------------------

    /// `TagCompoundDataNode.AddTag(tag, name)` / paste: añade al compound +
    /// hijo si está expandido. Devuelve el índice del hijo (o el existente).
    pub fn add_tag(&mut self, parent: usize, name: String, tag: TagNode) -> Result<usize> {
        // Contenedor: compound o lista.
        match &mut self.nodes[parent].data {
            NodeData::Container { tag: c } => {
                if c.contains_key(&name) {
                    return Err(NbtError::msg("The tag name is already in use"));
                }
                c.insert(name.clone(), tag.clone());
            }
            NodeData::List { tag: l } => {
                l.add(tag.clone()).map_err(NbtError::msg)?;
            }
            NodeData::NbtFile { .. }
            | NodeData::Schematic { .. }
            | NodeData::RegionChunk { .. }
            | NodeData::Root { .. } => {
                let c = self
                    .ensure_compound(parent)
                    .ok_or_else(|| NbtError::msg("Not a tag container"))?;
                if c.contains_key(&name) {
                    return Err(NbtError::msg("The tag name is already in use"));
                }
                c.insert(name.clone(), tag.clone());
            }
            _ => return Err(NbtError::msg("Not a tag container")),
        }
        self.nodes[parent].is_data_modified = true;
        self.recalc_modified(parent);

        if self.nodes[parent].is_expanded {
            let child = self.create_tag_child(parent, name, tag);
            Ok(child)
        } else {
            Ok(parent)
        }
    }

    /// `TagListDataNode.CreateNode(type)`: ChangeValueType si vacía +
    /// AppendTag(DefaultTag). **Sin form** (upstream no abre CreateNodeForm
    /// en listas → nombre vacío, sin size).
    pub fn create_tag(&mut self, parent: usize, tag_type: TagType) -> Result<usize> {
        if tag_type == TagType::TagEnd {
            return Err(NbtError::msg("Invalid tag type"));
        }
        // CanCreateTag
        match &self.nodes[parent].data {
            NodeData::List { tag } => {
                if !tag.is_empty() && tag.value_type() != tag_type {
                    return Err(NbtError::msg("Invalid tag type for this list"));
                }
            }
            // RegionChunkDataNode no sobreescribe CanCreateTag → base false.
            NodeData::RegionChunk { .. } => {
                return Err(NbtError::msg("Cannot create tags in a region chunk"));
            }
            // NbtFile/Schematic: CanCreateTag = `_tree != null` (expandido).
            NodeData::NbtFile { tree: None, .. } | NodeData::Schematic { tree: None, .. } => {
                return Err(NbtError::msg("Node is not expanded"));
            }
            NodeData::Container { .. }
            | NodeData::Root { .. }
            | NodeData::NbtFile { tree: Some(_), .. }
            | NodeData::Schematic { tree: Some(_), .. } => {}
            _ => return Err(NbtError::msg("Not a tag container")),
        }
        let default = TagNode::default_for(tag_type);
        match &mut self.nodes[parent].data {
            NodeData::List { tag }
                if tag.is_empty() => {
                    tag.change_value_type(tag_type);
                }
            _ => {}
        }
        self.add_tag(parent, String::new(), default)
    }

    /// `Tag*DataNode.CreateNode(type)` **con form** (`CreateNodeForm`):
    /// nombre (contenedores nombrados) + tamaño para arrays
    /// (`new T[size]`, `Math.Max(0, size)`; fuera de tipo → ignorado).
    ///
    /// Gate `CanCreateTag`: RegionChunk → false; NbtFile/Schematic → árbol
    /// cargado (expandido); List → tipo compatible (nombre ignorado);
    /// Compound/Root → cualquier tipo ≠ END. Duplicado → error (AddTag).
    pub fn create_tag_named(
        &mut self,
        parent: usize,
        name: String,
        tag_type: TagType,
        size: Option<i32>,
    ) -> Result<usize> {
        if tag_type == TagType::TagEnd {
            return Err(NbtError::msg("Invalid tag type"));
        }
        match &self.nodes[parent].data {
            NodeData::List { tag } => {
                if !tag.is_empty() && tag.value_type() != tag_type {
                    return Err(NbtError::msg("Invalid tag type for this list"));
                }
            }
            NodeData::RegionChunk { .. } => {
                return Err(NbtError::msg("Cannot create tags in a region chunk"));
            }
            NodeData::NbtFile { tree: None, .. } | NodeData::Schematic { tree: None, .. } => {
                return Err(NbtError::msg("Node is not expanded"));
            }
            NodeData::Container { .. }
            | NodeData::Root { .. }
            | NodeData::NbtFile { tree: Some(_), .. }
            | NodeData::Schematic { tree: Some(_), .. } => {}
            _ => return Err(NbtError::msg("Not a tag container")),
        }
        let mut default = TagNode::default_for(tag_type);
        if let Some(n) = size {
            let n = n.max(0) as usize;
            default = match tag_type {
                TagType::TagByteArray => TagNode::ByteArray(vec![0u8; n]),
                TagType::TagIntArray => TagNode::IntArray(vec![0i32; n]),
                TagType::TagShortArray => TagNode::ShortArray(vec![0i16; n]),
                TagType::TagLongArray => TagNode::LongArray(vec![0i64; n]),
                _ => default,
            };
        }
        // lista vacía: ChangeValueType (como `TagListDataNode.CreateNode`)
        match &mut self.nodes[parent].data {
            NodeData::List { tag } if tag.is_empty() => {
                tag.change_value_type(tag_type);
            }
            _ => {}
        }
        self.add_tag(parent, name, default)
    }

    /// `TagCompoundDataNode.PasteNode` / `TagListDataNode.PasteNode`.
    pub fn paste_into(&mut self, parent: usize, clip: &NbtClipboard) -> Result<bool> {
        match self.nodes[parent].kind {
            DataNodeKind::Compound
            | DataNodeKind::Root
            | DataNodeKind::NbtFile
            | DataNodeKind::Schematic
            | DataNodeKind::RegionChunk => {
                let mut name = clip.name().to_string();
                if name.is_empty() {
                    name = "UNNAMED".to_string();
                }
                let name = self.make_unique_name(parent, &name);
                self.add_tag(parent, name, clip.tag().clone())?;
                Ok(true)
            }
            DataNodeKind::List => {
                let tag = clip.tag();
                let compatible = match &self.nodes[parent].data {
                    NodeData::List { tag: l } => {
                        l.is_empty() || l.value_type() == tag.tag_type()
                    }
                    _ => false,
                };
                if !compatible {
                    return Ok(false);
                }
                if let NodeData::List { tag: l } = &mut self.nodes[parent].data {
                    if l.is_empty() {
                        l.change_value_type(tag.tag_type());
                    }
                }
                self.add_tag(parent, String::new(), tag.clone())?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// `MakeUniqueName(name)` — `"name (Copy N)"`.
    fn make_unique_name(&self, parent: usize, name: &str) -> String {
        let names: Vec<String> = match &self.nodes[parent].data {
            NodeData::Container { tag } => tag.keys_vec(),
            NodeData::Root { tag, .. } => tag.keys_vec(),
            NodeData::NbtFile { tree: Some(t), .. }
            | NodeData::Schematic { tree: Some(t), .. }
            | NodeData::RegionChunk { tree: Some(t), .. } => {
                t.root().map(|c| c.keys_vec()).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        if !names.iter().any(|n| n == name) {
            return name.to_string();
        }
        let mut index = 1;
        while names.iter().any(|n| n == &format!("{name} (Copy {index})")) {
            index += 1;
        }
        format!("{name} (Copy {index})")
    }

    /// `TagDataNode.DeleteNode()` — borra del contenedor + del arena.
    pub fn delete_tag_node(&mut self, i: usize) -> Result<bool> {
        let parent = match self.nodes[i].parent {
            Some(p) => p,
            None => return Ok(false),
        };
        let name = self.nodes[i].tag_name.clone().unwrap_or_default();
        // índice en el padre (para listas) antes del borrow mutable
        let list_pos = if self.nodes[parent].kind == DataNodeKind::List {
            self.nodes[parent].children.iter().position(|c| *c == i)
        } else {
            None
        };
        // TagParent.DeleteTag(Tag)
        match &mut self.nodes[parent].data {
            NodeData::Container { tag } => {
                tag.remove(&name);
            }
            NodeData::List { tag } => {
                if let Some(pos) = list_pos {
                    tag.remove_at(pos);
                }
            }
            NodeData::NbtFile { .. }
            | NodeData::Schematic { .. }
            | NodeData::RegionChunk { .. }
            | NodeData::Root { .. } => {
                if let Some(c) = self.ensure_compound(parent) {
                    c.remove(&name);
                }
            }
            _ => {}
        }
        self.nodes[i].is_data_modified = true; // IsParentModified = true
        self.remove_child(parent, i);
        self.recalc_modified(parent);
        Ok(true)
    }

    /// `RegionChunkDataNode.DeleteNode()` — queue delete en el padre + remove.
    pub fn delete_chunk_node(&mut self, i: usize) -> Result<bool> {
        let (x, z) = match &self.nodes[i].data {
            NodeData::RegionChunk { x, z, .. } => (*x, *z),
            _ => return Ok(false),
        };
        let parent = match self.nodes[i].parent {
            Some(p) => p,
            None => return Ok(false),
        };
        // QueueDeleteChunk en el RegionFileDataNode padre
        if let NodeData::RegionFile { delete_queue, .. }
        | NodeData::CubicRegion { delete_queue, .. } = &mut self.nodes[parent].data
        {
            if !delete_queue.contains(&(x, z)) {
                delete_queue.push((x, z));
            }
        }
        self.nodes[i].is_data_modified = true; // IsParentModified
        self.remove_child(parent, i);
        self.recalc_modified(parent);
        Ok(true)
    }

    /// `TagDataNode.RenameNode()` — RenameTag en el contenedor nombrado.
    pub fn rename_tag_node(&mut self, i: usize, new_name: String) -> Result<bool> {
        let parent = match self.nodes[i].parent {
            Some(p) => p,
            None => return Ok(false),
        };
        let old_name = match &self.nodes[i].tag_name {
            Some(n) => n.clone(),
            None => return Ok(false),
        };
        let tag = self.tag_of(i);
        match &mut self.nodes[parent].data {
            NodeData::Container { tag: c } => {
                if c.contains_key(&new_name) {
                    return Ok(false);
                }
                c.remove(&old_name);
                if let Some(tag) = tag {
                    c.insert(new_name.clone(), tag);
                }
            }
            NodeData::NbtFile { .. }
            | NodeData::Schematic { .. }
            | NodeData::RegionChunk { .. }
            | NodeData::Root { .. } => {
                let c = match self.ensure_compound(parent) {
                    Some(c) => c,
                    None => return Ok(false),
                };
                if c.contains_key(&new_name) {
                    return Ok(false);
                }
                c.remove(&old_name);
                if let Some(tag) = tag {
                    c.insert(new_name.clone(), tag);
                }
            }
            _ => return Ok(false),
        }
        self.nodes[i].tag_name = Some(new_name);
        self.nodes[i].is_data_modified = true;
        self.recalc_modified(parent);
        Ok(true)
    }

    /// `NbtFileDataNode.RenameNode()` — renombra el **nombre del árbol raíz**
    /// (`_tree.Name`, el `[nombre: N entries]` del display), no el fichero.
    ///
    /// `CanRenameNode` = `_tree != null` (cargado → nodo expandido); sin
    /// árbol → false (la UI deshabilita el botón). El form es **EditString**
    /// con `AllowEmpty = true` y **sin** chequeo de duplicados (lo aplica la
    /// UI). Solo aplica si el nombre cambia (upstream compara y solo marca
    /// modificado si difiere — la UI ya gatea, aquí se marca igualmente).
    pub fn rename_nbt_file_root(&mut self, i: usize, name: String) -> Result<bool> {
        match &mut self.nodes[i].data {
            NodeData::NbtFile { tree: Some(t), .. }
            | NodeData::Schematic { tree: Some(t), .. } => {
                if t.name() == name {
                    return Ok(false);
                }
                t.set_name(name);
                self.nodes[i].is_data_modified = true;
                self.recalc_modified(i);
                Ok(true)
            }
            // tree: None (sin cargar) o kind no-fichero → CanRenameNode false.
            _ => Ok(false),
        }
    }

    /// `TagDataNode.ChangeRelativePosition(offset)` (reorder en listas).
    pub fn move_node(&mut self, i: usize, offset: i32) -> Result<bool> {
        let parent = match self.nodes[i].parent {
            Some(p) => p,
            None => return Ok(false),
        };
        if self.nodes[parent].kind != DataNodeKind::List {
            return Ok(false);
        }
        let cur = match self.nodes[parent].children.iter().position(|c| *c == i) {
            Some(p) => p as i32,
            None => return Ok(false),
        };
        let new_index = cur + offset;
        let count = self.nodes[parent].children.len() as i32;
        if new_index < 0 || new_index >= count {
            return Ok(false);
        }
        let new_index = new_index as usize;
        // OrderedTagContainer: DeleteTag + InsertTag
        if let NodeData::List { tag } = &mut self.nodes[parent].data {
            let item = tag.remove_at(cur as usize);
            if let Some(item) = item {
                let _ = tag.insert(new_index, item);
            }
        }
        // arena: Remove + Insert
        self.nodes[parent].children.remove(cur as usize);
        self.nodes[parent].children.insert(new_index, i);
        self.nodes[i].is_data_modified = true; // IsParentModified
        self.recalc_modified(parent);
        Ok(true)
    }

    /// `TagDataNode.EditScalarValue(tag)` — reemplaza el escalar (mismo tipo).
    pub fn set_scalar_value(&mut self, i: usize, tag: TagNode) -> Result<bool> {
        let current = match &self.nodes[i].data {
            NodeData::Scalar { tag } => tag.tag_type(),
            _ => return Ok(false),
        };
        if current != tag.tag_type() {
            return Ok(false);
        }
        self.nodes[i].data = NodeData::Scalar { tag };
        self.nodes[i].is_data_modified = true;
        self.recalc_modified(i);
        Ok(true)
    }

    /// `TagDataNode.EditStringValue(value)` — `tag.ToTagString().Data = value`.
    pub fn set_string_value(&mut self, i: usize, value: String) -> Result<bool> {
        if let NodeData::Scalar { tag: TagNode::Str(s) } = &mut self.nodes[i].data {
            s.set_data(value);
            self.nodes[i].is_data_modified = true;
            self.recalc_modified(i);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// `TagDataNode.Tag` setter — reemplaza si el tipo coincide.
    pub fn set_tag(&mut self, i: usize, tag: TagNode) -> bool {
        let current = match self.tag_of(i) {
            Some(t) => t.tag_type(),
            None => return false,
        };
        if current == tag.tag_type() {
            self.nodes[i].data = match tag {
                TagNode::Compound(c) => NodeData::Container { tag: c },
                TagNode::List(l) => NodeData::List { tag: l },
                other => NodeData::Scalar { tag: other },
            };
            self.nodes[i].is_data_modified = true;
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers de path
// ---------------------------------------------------------------------------

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `TagDataNode.Parse(value)` por subclase (NBTModel `Tag*DataNode.Parse`):
/// - Byte/Short/Int/Long/Float/Double: `Xxx.TryParse(value, out data)` →
///   `Tag.Data = data; IsDataModified = true`.
/// - String: `Tag.Data = value` (siempre true, **sin trim**).
/// - Resto (ByteArray/IntArray/ShortArray/LongArray, contenedores): base
///   `TagDataNode.Parse` → `false`.
///
/// .NET `TryParse(string, out)` usa `NumberStyles.Float` → **espacios alrededor
/// permitidos**; cultura invariante (wine `LANG=C`). Overflow → false.
///
/// Portado de `NBTUtil.Ops` (necesario aquí: `EditValue`/`CreateNode` del
/// desktop lo usan para `set_scalar_value`/`setlist`).
pub fn parse_value(kind: DataNodeKind, value: &str) -> Option<TagNode> {
    let v = value.trim();
    match kind {
        DataNodeKind::Byte => v.parse::<i8>().ok().map(TagNode::Byte),
        DataNodeKind::Short => v.parse::<i16>().ok().map(TagNode::Short),
        DataNodeKind::Int => v.parse::<i32>().ok().map(TagNode::Int),
        DataNodeKind::Long => v.parse::<i64>().ok().map(TagNode::Long),
        DataNodeKind::Float => v.parse::<f32>().ok().map(TagNode::Float),
        DataNodeKind::Double => v.parse::<f64>().ok().map(TagNode::Double),
        DataNodeKind::Str => Some(TagNode::Str(TagNodeString::new(value.to_string()))),
        _ => None,
    }
}

/// `Tag*DataNode.Edit*HexValue` — extracción de `ByteArrayFormData.Data`
/// (Fase 3c, HexEditor): los bytes del array **little-endian**
/// (`BitConverter.GetBytes`, como el binario shipped en Windows x86) +
/// `BytesPerElement` (1/2/4/8). `None` si el tag no es un array.
///
/// CIL verificado (NBTModel 2.8.0): `EditByteHexValue` 0x06000173,
/// `EditShortHexValue` 0x06000174, `EditIntHexValue` 0x06000175,
/// `EditLongHexValue` 0x06000176 — `Array.Copy` de `BitConverter` por
/// elemento; los `Tag*ArrayDataNode.EditNode` despachan a su método
/// (0x060000d9 → EditLongHexValue etc.).
pub fn array_to_bytes(tag: &TagNode) -> Option<(Vec<u8>, u8)> {
    match tag {
        TagNode::ByteArray(a) => Some((a.clone(), 1)),
        TagNode::ShortArray(a) => {
            let mut v = Vec::with_capacity(a.len() * 2);
            for x in a {
                v.extend_from_slice(&x.to_le_bytes());
            }
            Some((v, 2))
        }
        TagNode::IntArray(a) => {
            let mut v = Vec::with_capacity(a.len() * 4);
            for x in a {
                v.extend_from_slice(&x.to_le_bytes());
            }
            Some((v, 4))
        }
        TagNode::LongArray(a) => {
            let mut v = Vec::with_capacity(a.len() * 8);
            for x in a {
                v.extend_from_slice(&x.to_le_bytes());
            }
            Some((v, 8))
        }
        _ => None,
    }
}

/// Mitad de aplicación de `Edit*HexValue`: `tag.ToTag*Array().Data = ...`
/// — reemplazo **completo** (la longitud puede cambiar: el HexEditor lo
/// permite vía Text View / insert). Los bytes parciales finales se
/// descartan (`data.Data.Length / n` con división entera).
///
/// `None` si el kind no es un array.
pub fn bytes_to_array(kind: DataNodeKind, bytes: &[u8]) -> Option<TagNode> {
    match kind {
        DataNodeKind::ByteArray => Some(TagNode::ByteArray(bytes.to_vec())),
        DataNodeKind::ShortArray => {
            let mut v = Vec::with_capacity(bytes.len() / 2);
            for c in bytes.as_chunks::<2>().0 {
                v.push(i16::from_le_bytes(*c));
            }
            Some(TagNode::ShortArray(v))
        }
        DataNodeKind::IntArray => {
            let mut v = Vec::with_capacity(bytes.len() / 4);
            for c in bytes.as_chunks::<4>().0 {
                v.push(i32::from_le_bytes(*c));
            }
            Some(TagNode::IntArray(v))
        }
        DataNodeKind::LongArray => {
            let mut v = Vec::with_capacity(bytes.len() / 8);
            for c in bytes.as_chunks::<8>().0 {
                v.push(i64::from_le_bytes(*c));
            }
            Some(TagNode::LongArray(v))
        }
        _ => None,
    }
}

/// `Path.GetDirectoryName` (Unix) aproximado: **todo antes del último
/// separador** — el separador final cuenta como el último (no se recorta
/// antes). `"/"` → None (C# `?? path.Substring(0, len-1)` lo cubre).
fn get_directory_name(s: &str) -> Option<String> {
    s.rfind('/').map(|i| s[..i].to_string())
}

/// `DirectoryDataNode.NodePathName` — el nombre del directorio con la lógica
/// exacta de C# (separador final + GetDirectoryName + LastIndexOf).
fn dir_path_name(path: &Path) -> String {
    let mut s = path.to_string_lossy().to_string();
    if !s.ends_with('/') && !s.ends_with('\\') {
        s.push('/');
    }
    let name = get_directory_name(&s).unwrap_or_else(|| s[..s.len() - 1].to_string());
    // Math.Max(name.LastIndexOf('/'), name.LastIndexOf('\'))
    let sep = name.rfind('/').max(name.rfind('\\'));
    match sep {
        Some(sep) if sep > 0 => name[sep + 1..].to_string(),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("nbt-core-tree").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_nbt_file(dir: &Path, name: &str, root: TagNodeCompound) -> PathBuf {
        let path = dir.join(name);
        let tree = NbtTree::with_root(root, "");
        NbtFile::new(&path).save_with(&tree, CompressionType::GZip).unwrap();
        path
    }

    #[test]
    fn tag_key_order() {
        // (type, name ignore-case)
        let mut keys = [TagKey::new("zeta", TagType::TagInt),
            TagKey::new("alpha", TagType::TagCompound),
            TagKey::new("Beta", TagType::TagInt),
            TagKey::new("alpha", TagType::TagByte)];
        keys.sort();
        let names: Vec<String> = keys
            .iter()
            .map(|k| format!("{}:{}", k.tag_type as u8, k.name))
            .collect();
        // Byte(1) < Int(3) < Compound(10); dentro de Int: Beta < zeta
        // (ignore-case: "beta" < "zeta")
        assert_eq!(names, vec!["1:alpha", "3:Beta", "3:zeta", "10:alpha"]);
    }

    #[test]
    fn open_file_and_expand() {
        let dir = tmpdir("open");
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        root.insert("i", TagNode::Int(42));
        root.insert("c", {
            let mut c = TagNodeCompound::new();
            c.insert("x", TagNode::Short(-2));
            TagNode::Compound(c)
        });
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        assert_eq!(tree.kind(r), DataNodeKind::NbtFile);
        assert_eq!(tree.node_name(r).unwrap(), "test.dat");
        // Lazy (C#: TryCreateFrom valida y devuelve constructor privado,
        // _tree=null): sin expand, NodeDisplay = nombre sin conteo.
        assert_eq!(tree.node_display(r), "test.dat");

        tree.expand(r).unwrap();
        // Con el árbol cargado, NodeDisplay incluye el conteo.
        assert_eq!(tree.node_display(r), "test.dat [3 entries]");
        assert_eq!(tree.children(r).len(), 3);
        // orden: Byte(1) < Int(3) < Compound(10)
        let kinds: Vec<DataNodeKind> = tree.children(r).iter().map(|c| tree.kind(*c)).collect();
        assert_eq!(kinds, vec![DataNodeKind::Byte, DataNodeKind::Int, DataNodeKind::Compound]);

        // expandir el compound hijo
        let comp = tree.children(r)[2];
        tree.expand(comp).unwrap();
        assert_eq!(tree.children(comp).len(), 1);
        assert_eq!(tree.node_name(tree.children(comp)[0]).unwrap(), "x");
        assert_eq!(tree.node_display(tree.children(comp)[0]), "x: -2");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_round_trip_with_edit() {
        let dir = tmpdir("save");
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        root.insert("i", TagNode::Int(42));
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();

        // editar el int
        let int_node = tree.children(r)[1];
        assert_eq!(tree.node_name(int_node).unwrap(), "i");
        tree.set_scalar_value(int_node, TagNode::Int(99)).unwrap();

        // renombrar "b" → "zz"
        let b_node = tree.children(r)[0];
        tree.rename_tag_node(b_node, "zz".to_string()).unwrap();

        // borrar "i"
        tree.delete_tag_node(int_node).unwrap();

        tree.save(r).unwrap();

        // releer
        let back = NbtFile::new(&path).read().unwrap();
        let root = back.root().unwrap();
        assert_eq!(root.len(), 1);
        assert!(root.contains_key("zz"));
        assert_eq!(root.get("zz").unwrap().as_byte(), Some(1));
        assert!(!root.contains_key("i"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_nbt_file_root_name() {
        let dir = tmpdir("rename-root");
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        // fichero con nombre de raíz "hello world" (como level.dat)
        let path = {
            let p = dir.join("level.dat");
            let tree = NbtTree::with_root(root, "hello world");
            NbtFile::new(&p).save_with(&tree, CompressionType::GZip).unwrap();
            p
        };

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        // sin expandir: CanRenameNode = _tree != null → false
        assert!(!tree.rename_nbt_file_root(r, "x".to_string()).unwrap());
        assert_eq!(tree.node_display(r), "level.dat");

        tree.expand(r).unwrap();
        assert_eq!(tree.node_display(r), "level.dat [hello world: 1 entries]");

        // renombrar el root (EditString, allow-empty)
        assert!(tree.rename_nbt_file_root(r, "new root".to_string()).unwrap());
        assert_eq!(tree.node_display(r), "level.dat [new root: 1 entries]");
        // mismo nombre → false (upstream solo marca modificado si cambia)
        assert!(!tree.rename_nbt_file_root(r, "new root".to_string()).unwrap());
        // vacío permitido (AllowEmpty = true)
        assert!(tree.rename_nbt_file_root(r, String::new()).unwrap());
        assert_eq!(tree.node_display(r), "level.dat [1 entries]");

        tree.save(r).unwrap();
        let back = NbtFile::new(&path).read().unwrap();
        assert_eq!(back.name(), "");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_tag_with_name_and_size() {
        let dir = tmpdir("create-sized");
        let mut root = TagNodeCompound::new();
        root.insert("a", TagNode::Byte(0));
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();

        // compound con nombre
        let c = tree
            .create_tag_named(r, "box".to_string(), TagType::TagCompound, None)
            .unwrap();
        assert_eq!(tree.node_name(c).unwrap(), "box");
        assert_eq!(tree.kind(c), DataNodeKind::Compound);

        // byte array de tamaño 4 (cero-relleno, como `new byte[4]`)
        let ba = tree
            .create_tag_named(r, "data".to_string(), TagType::TagByteArray, Some(4))
            .unwrap();
        match tree.tag_of(ba).unwrap() {
            TagNode::ByteArray(b) => {
                assert_eq!(b.len(), 4);
                assert!(b.iter().all(|&x| x == 0));
            }
            _ => panic!("expected byte array"),
        }

        // negativo → Math.Max(0, size) → vacío
        let ia = tree
            .create_tag_named(r, "neg".to_string(), TagType::TagIntArray, Some(-1))
            .unwrap();
        match tree.tag_of(ia).unwrap() {
            TagNode::IntArray(a) => assert_eq!(a.len(), 0),
            _ => panic!("expected int array"),
        }

        // duplicado → error (AddTag guard)
        assert!(tree
            .create_tag_named(r, "box".to_string(), TagType::TagInt, None)
            .is_err());

        // en lista: `create_tag` (sin form upstream) — nombre vacío, tipo
        // compatible; tipo incompatible → error (CanCreateTag).
        let path2 = {
            let mut r = TagNodeCompound::new();
            r.insert("l", TagNode::List(TagNodeList::new(TagType::TagByte)));
            let p = dir.join("list.dat");
            let t = NbtTree::with_root(r, "");
            NbtFile::new(&p).save_with(&t, CompressionType::GZip).unwrap();
            p
        };
        let mut tree2 = NodeTree::open_file(&path2).unwrap();
        let r2 = tree2.root();
        tree2.expand(r2).unwrap();
        let list = tree2.children(r2)[0];
        tree2.expand(list).unwrap();
        let child = tree2.create_tag(list, TagType::TagInt).unwrap();
        assert_eq!(tree2.kind(child), DataNodeKind::Int);
        assert!(tree2.create_tag(list, TagType::TagString).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_and_delete_tag() {
        let dir = tmpdir("create");
        let mut root = TagNodeCompound::new();
        root.insert("a", TagNode::Byte(0));
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();

        // crear un compound nuevo
        let child = tree.add_tag(r, "new".to_string(), TagNode::Compound(TagNodeCompound::new())).unwrap();
        assert_eq!(tree.node_name(child).unwrap(), "new");
        assert_eq!(tree.tag_count(r), 2);

        // paste
        let clip = NbtClipboard::new("new".to_string(), TagNode::Byte(7));
        tree.paste_into(r, &clip).unwrap();
        assert_eq!(tree.tag_count(r), 3);
        // unique name: "new (Copy 1)"
        let names: Vec<String> = tree
            .children(r)
            .iter()
            .filter_map(|c| tree.node_name(*c))
            .collect();
        assert!(names.contains(&"new (Copy 1)".to_string()));

        tree.save(r).unwrap();
        let back = NbtFile::new(&path).read().unwrap();
        let root = back.root().unwrap();
        assert_eq!(root.len(), 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_reorder_and_sync() {
        let dir = tmpdir("list");
        let mut items = TagNodeList::new(TagType::TagInt);
        items.add(TagNode::Int(1)).unwrap();
        items.add(TagNode::Int(2)).unwrap();
        items.add(TagNode::Int(3)).unwrap();
        let mut root = TagNodeCompound::new();
        root.insert("list", TagNode::List(items));
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();
        let list = tree.children(r)[0];
        tree.expand(list).unwrap();
        assert_eq!(tree.children(list).len(), 3);
        // path names son índices
        assert_eq!(tree.node_path_name(tree.children(list)[0]), "0");
        assert_eq!(tree.node_path_name(tree.children(list)[2]), "2");

        // mover el 3º al 1º
        let third = tree.children(list)[2];
        tree.move_node(third, -2).unwrap();
        let order: Vec<i32> = tree
            .children(list)
            .iter()
            .map(|c| match &tree.get(*c).data {
                NodeData::Scalar { tag } => tag.as_int().unwrap(),
                _ => -1,
            })
            .collect();
        assert_eq!(order, vec![3, 1, 2]);

        tree.save(r).unwrap();
        let back = NbtFile::new(&path).read().unwrap();
        let items = back.root().unwrap().get("list").unwrap().as_list().unwrap();
        let vals: Vec<i32> = items.items().iter().map(|t| t.as_int().unwrap()).collect();
        assert_eq!(vals, vec![3, 1, 2]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn region_file_expand_and_chunk_edit() {
        let dir = tmpdir("region");
        // crear región con un chunk
        let path = dir.join("r.0.0.mca");
        {
            let mut rf = RegionFile::new(&path).unwrap();
            let mut root = TagNodeCompound::new();
            root.insert("x", TagNode::Int(42));
            let tree = NbtTree::with_root(root, "chunk.0.0");
            rf.write_chunk(1, 2, &tree).unwrap();
        }

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        assert_eq!(tree.kind(r), DataNodeKind::RegionFile);
        assert_eq!(tree.node_display(r), "r.0.0.mca");
        tree.expand(r).unwrap();
        assert_eq!(tree.children(r).len(), 1);
        let chunk = tree.children(r)[0];
        assert_eq!(tree.kind(chunk), DataNodeKind::RegionChunk);
        assert_eq!(tree.node_path_name(chunk), "1.2");
        // r.0.0.mca parsea a (0,0) → 0*32+1=1, 0*32+2=2 → "in world at"
        assert_eq!(tree.node_display(chunk), "Chunk [1, 2]        in world at (1, 2)");

        tree.expand(chunk).unwrap();
        assert_eq!(tree.children(chunk).len(), 1);
        let x_node = tree.children(chunk)[0];
        assert_eq!(tree.node_name(x_node).unwrap(), "x");

        // editar y guardar
        tree.set_scalar_value(x_node, TagNode::Int(99)).unwrap();
        tree.save(chunk).unwrap();

        let mut rf = RegionFile::new(&path).unwrap();
        let back = rf.get_chunk(1, 2).unwrap().unwrap();
        assert_eq!(back.root().unwrap().get("x").unwrap().as_int(), Some(99));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn region_chunk_delete_queues() {
        let dir = tmpdir("region-del");
        let path = dir.join("r.0.0.mca");
        {
            let mut rf = RegionFile::new(&path).unwrap();
            let mut root = TagNodeCompound::new();
            root.insert("x", TagNode::Int(1));
            rf.write_chunk(3, 4, &NbtTree::with_root(root, "chunk.3.4")).unwrap();
        }
        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();
        let chunk = tree.children(r)[0];
        tree.delete_chunk_node(chunk).unwrap();
        // aún existe en disco hasta el save
        assert!(RegionFile::new(&path).unwrap().has_chunk(3, 4));
        tree.save(r).unwrap();
        assert!(!RegionFile::new(&path).unwrap().has_chunk(3, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_expand() {
        let dir = tmpdir("dir");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let mut root = TagNodeCompound::new();
        root.insert("a", TagNode::Byte(1));
        make_nbt_file(&dir, "a.dat", root.clone());
        make_nbt_file(&dir, "b.nbt", root);
        std::fs::write(dir.join("sub").join("c.dat"), []).unwrap();
        std::fs::write(dir.join("ignore.txt"), []).unwrap();

        let mut tree = NodeTree::open_dir(&dir).unwrap();
        let r = tree.root();
        assert_eq!(tree.kind(r), DataNodeKind::Directory);
        tree.expand(r).unwrap();
        let kids: Vec<String> = tree.children(r).iter().map(|c| tree.node_name(*c).unwrap()).collect();
        // dirs primero, luego ficheros (ordenados)
        assert_eq!(kids, vec!["sub", "a.dat", "b.nbt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn node_path_and_refresh() {
        let dir = tmpdir("path");
        let mut root = TagNodeCompound::new();
        root.insert("c", {
            let mut c = TagNodeCompound::new();
            c.insert("i", TagNode::Int(1));
            TagNode::Compound(c)
        });
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();
        let comp = tree.children(r)[0];
        tree.expand(comp).unwrap();
        assert_eq!(tree.node_path(r), "/test.dat");
        assert_eq!(tree.node_path(comp), "/test.dat/c");
        assert_eq!(tree.node_path(tree.children(comp)[0]), "/test.dat/c/i");

        // refresh: expand set preservado (los índices se re-resuelven:
        // release mata los nodos y restore recrea)
        assert!(tree.refresh_node(r).unwrap());
        let comp2 = tree.children(r)[0];
        assert!(tree.get(comp2).is_expanded);
        assert_eq!(tree.children(comp2).len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn array_node_display() {
        // Tag*ArrayDataNode.NodeDisplay: `NodeDisplayPrefix + Data.Length +
        // " <unit>"` — units: bytes / integers / shorts / long integers.
        let dir = tmpdir("array_display");
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::ByteArray(vec![1, 2, 3]));
        root.insert("i", TagNode::IntArray(vec![7, 8]));
        root.insert("s", TagNode::ShortArray(vec![9]));
        root.insert("l", TagNode::LongArray(vec![1]));
        let path = make_nbt_file(&dir, "test.dat", root);

        let mut tree = NodeTree::open_file(&path).unwrap();
        let r = tree.root();
        tree.expand(r).unwrap();
        // Orden SortedList (TagKey): ByteArray(7) < IntArray(9) < LongArray(10) < ShortArray(11).
        let displays: Vec<String> = tree
            .children(r)
            .iter()
            .map(|c| tree.node_display(*c))
            .collect();
        assert_eq!(
            displays,
            vec!["b: 3 bytes", "i: 2 integers", "l: 1 long integers", "s: 1 shorts"]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn array_to_bytes_round_trip() {
        // Extracción (Edit*HexValue): LE + BytesPerElement.
        assert_eq!(
            array_to_bytes(&TagNode::ByteArray(vec![0xAB, 0x01])).unwrap(),
            (vec![0xAB, 0x01], 1)
        );
        assert_eq!(
            array_to_bytes(&TagNode::ShortArray(vec![-1, 1])).unwrap(),
            (vec![0xFF, 0xFF, 0x01, 0x00], 2)
        );
        assert_eq!(
            array_to_bytes(&TagNode::IntArray(vec![1])).unwrap(),
            (vec![1, 0, 0, 0], 4)
        );
        assert_eq!(
            array_to_bytes(&TagNode::LongArray(vec![-2])).unwrap(),
            (vec![0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF], 8)
        );
        assert!(array_to_bytes(&TagNode::Int(5)).is_none());

        // Aplicación: reemplazo completo + descarte de bytes parciales.
        assert_eq!(
            bytes_to_array(DataNodeKind::ByteArray, &[1, 2, 3]),
            Some(TagNode::ByteArray(vec![1, 2, 3]))
        );
        // short: 5 bytes → 2 elementos (1 parcial descartado)
        assert_eq!(
            bytes_to_array(DataNodeKind::ShortArray, &[0xFF, 0xFF, 0x01, 0x00, 0x42]),
            Some(TagNode::ShortArray(vec![-1, 1]))
        );
        assert_eq!(
            bytes_to_array(DataNodeKind::IntArray, &[1, 0, 0, 0, 2, 0]),
            Some(TagNode::IntArray(vec![1]))
        );
        assert_eq!(
            bytes_to_array(DataNodeKind::LongArray, &[0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]),
            Some(TagNode::LongArray(vec![-2]))
        );
        assert_eq!(
            bytes_to_array(DataNodeKind::LongArray, &[0xFE; 7]),
            Some(TagNode::LongArray(vec![]))
        );
        assert!(bytes_to_array(DataNodeKind::Int, &[1]).is_none());

        // round-trip extract→apply sobre los 4 tipos
        let a = TagNode::ShortArray(vec![3, -4, 5]);
        let (bytes, bpe) = array_to_bytes(&a).unwrap();
        assert_eq!(bytes.len(), 6);
        assert_eq!(bpe, 2);
        assert_eq!(bytes_to_array(DataNodeKind::ShortArray, &bytes), Some(a));
    }
}