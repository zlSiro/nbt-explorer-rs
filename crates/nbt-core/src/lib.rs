//! # nbt-core
//!
//! Port nativo (Rust) del modelo de datos de **NBTExplorer 2.8.0**:
//!
//! | Módulo | Origen C# |
//! |---|---|
//! | [`tags`] | `Substrate.Nbt` (TagNode*, NbtTree, SchemaNode*, NbtVerifier, JSONSerializer) |
//! | [`tree`] | `NBTExplorer.Model` (DataNode*, containers, FileTypeRegistry) |
//! | [`sources`] | `Substrate.Core` (NBTFile, RegionFile, ChunkFile, PlayerFile) + `Substrate.ImportExport` (Schematic) + NBTModel `CubicRegionFile` |
//! | [`nbt_path`] | NBTModel `NbtPath`/`NbtPathEnumerator` + `FilterExpressionConverter` |
//! | [`search`] | `NBTExplorer.Model.Search` (19 tipos de reglas) |
//! | [`text`] | `NBTExplorer.Windows.TextView` (formato de texto) + `Substrate.Nbt.JSONSerializer` |
//! | [`cache`] | `Substrate.Core` (LRUCache, ChunkCache) |
//! | [`util`] | `NBTExplorer.Utility` (NaturalComparer, SnapshotList) |
//!
//! Especificación viva: `analysis/src/` (SubstrateCS + NBTModel + NBTExplorerSrc, MIT)
//! y dumps REA en `analysis/dumps/`. Ver `PLAN.md`.

pub mod error;
pub mod tags;

pub mod cache;
pub mod nbt_path;
pub mod search;
pub mod sources;
pub mod text;
pub mod tree;
pub mod util;

pub use error::NbtError;
pub use tags::io::NbtTree;
pub use tags::node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
pub use tags::tag_type::TagType;