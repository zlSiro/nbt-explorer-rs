//! Port de `Substrate.ImportExport.Schematic` — WorldEdit `.schematic`
//! (NBT + schema Width/Length/Height, Materials="Alpha", Blocks/Data,
//! Entities/TileEntities).
//!
//! La parte GUI (NBTExplorer 2.8.0) solo necesita **los tags crudos**:
//! `SchematicDataNode` parsea gzip → NbtTree → NbtVerifier (schema) y
//! exporta `NbtTree(root, "Schematic")` gzip. Este módulo porta el schema
//! y el import/export; la lógica de bloques (YZX order) vive en Substrate
//! pero la GUI no la usa (solo lectura/escritura de tags).

use std::path::Path;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use crate::error::{NbtError, Result};
use crate::tags::io::NbtTree;
use crate::tags::node::TagNode;
use crate::tags::schema::{SchemaNode, SchemaNodeCompound, SchemaNodeScaler, SchemaNodeString};
use crate::tags::tag_type::TagType;
use crate::tags::verifier::NbtVerifier;
use crate::tags::schema::SchemaNodeList;

/// Esquema WorldEdit (el de `Schematic.cs`):
/// - Width/Length/Height: SHORT
/// - Materials: STRING "Alpha" (o "Sponge" en Sponge v2/v3)
/// - Blocks/Data: BYTE_ARRAY
/// - AddBlocks/Data: BYTE_ARRAY (Sponge v2)
/// - BlockData: BYTE_ARRAY (Sponge v3)
/// - Entities/TileEntities: LIST<COMPOUND> (opcional)
/// - Biomes: BYTE_ARRAY (opcional)
/// - Skuliaiders/WarpedHeads...: variantes
pub struct Schematic;

impl Schematic {
    /// `Schematic.Schema` — el esquema WorldEdit clásico.
    pub fn schema() -> SchemaNode {
        let mut compound = SchemaNodeCompound::new();
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("Width", TagType::TagShort)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("Length", TagType::TagShort)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("Height", TagType::TagShort)));
        compound.add(SchemaNode::Str(SchemaNodeString::with_value("Materials", "Alpha")));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("WESchemVersion", TagType::TagShort)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("Blocks", TagType::TagByteArray)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("Data", TagType::TagByteArray)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("AddBlocks", TagType::TagByteArray)));
        compound.add(SchemaNode::Scaler(SchemaNodeScaler::new("BlockData", TagType::TagByteArray)));
        // Entities/TileEntities: LIST<COMPOUND> opcional
        compound.add(SchemaNode::List(SchemaNodeList::new("Entities", TagType::TagCompound)));
        compound.add(SchemaNode::List(SchemaNodeList::new("TileEntities", TagType::TagCompound)));
        SchemaNode::Compound(compound)
    }

    /// Import: gzip → NbtTree (root "Schematic").
    pub fn import(path: impl AsRef<Path>) -> Result<NbtTree> {
        let file = std::fs::File::open(path).map_err(|_| NbtError::NbtInputStream)?;
        let mut gz = GzDecoder::new(std::io::BufReader::new(file));
        NbtTree::read_from(&mut gz)
    }

    /// Export: árbol → gzip (root name "Schematic").
    pub fn export(path: impl AsRef<Path>, tree: &NbtTree) -> Result<()> {
        let file = std::fs::File::create(path).map_err(|_| NbtError::NbtOutputStream)?;
        let mut enc = GzEncoder::new(std::io::BufWriter::new(file), Compression::best());
        tree.write_to(&mut enc)?;
        enc.finish()?;
        Ok(())
    }

    /// Verificar un árbol contra el schema WorldEdit.
    pub fn verify(tree: &NbtTree) -> bool {
        if let Some(root) = tree.root() {
            let verifier = NbtVerifier::new(TagNode::Compound(root.clone()), Schematic::schema());
            verifier.verify()
        } else {
            false
        }
    }
}