//! Port de `NBTExplorer.Model` — el árbol de nodos de datos (DataNode) que
//! consume la GUI y NBTUtil.
//!
//! En C# es una jerarquía de clases (`DataNode` → `TagDataNode` →
//! `TagCompoundDataNode`/`TagListDataNode`, `NbtFileDataNode`,
//! `RegionFileDataNode`, `RegionChunkDataNode`, `DirectoryDataNode`,
//! `CubicRegionDataNode`, `RootDataNode`) con `DataNodeCollection`
//! (SnapshotList) y capacidad por tipo.
//!
//! En Rust es una **arena**: `NodeTree { nodes: Vec<DataNode> }` con
//! `parent: Option<usize>` / `children: Vec<usize>`. Los nodos hoja de tag
//! (compounds, listas, escalares) **poseen su `TagNode`**; los contenedores
//! (NbtFile, RegionChunk, Root) sincronizan sus hijos en el compound raíz al
//! guardar (equivale a que en C# el `CompoundTagContainer` envuelva el mismo
//! objeto que `NbtTree.Root` y lo mutee in-place).
//!
//! | C# | Rust |
//! |---|---|
//! | `DataNode` + subclases | `DataNode` + `DataNodeKind` + `NodeData` |
//! | `DataNodeCollection` | `children: Vec<usize>` en la arena |
//! | `TagDataNode.Container` | kinds `Compound`/`List` (caps de container) |
//! | `CompoundTagContainer` | `NodeData::Container { tag }` + sync al guardar |
//! | `ListTagContainer` | `NodeData::List { tag }` + sync al guardar |
//! | `FileTypeRegistry` | [`registry::FileTypeRegistry`] |
//! | `NbtClipboardController` | [`clipboard::ClipboardStore`] |
//! | `NbtPathEnumerator` | [`nbt_path::NbtPathEnumerator`] |

pub mod clipboard;
pub mod nbt_path;
pub mod node;
pub mod registry;

pub use clipboard::{ClipboardStore, NbtClipboard};
pub use nbt_path::NbtPathEnumerator;
pub use node::{
    parse_value, DataNode, DataNodeKind, NodeCapabilities, NodeData, NodeTree,
    TagKey,
};
pub use registry::FileTypeRegistry;