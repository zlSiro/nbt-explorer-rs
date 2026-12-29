//! Port de `Substrate.Core` (fuentes de datos) + `NBTExplorer.Model.CubicRegionFile`
//! + `Substrate.ImportExport.Schematic`.
//!
//! | Módulo | C# |
//! |---|---|
//! | [`nbt_file`] | `Substrate.Core.NBTFile` (+ `CompressionType`) |
//! | [`region_file`] | `Substrate.Core.RegionFile` (anvil `.mca`/`.mcr`, sector 4096) |
//! | [`cubic_region_file`] | `NBTExplorer.Model.CubicRegionFile` (sector 256, `r2.X.Y.Z.mca`) |
//! | [`chunk_file`] | `Substrate.Core.ChunkFile` (legacy `c.X.Z.dat` base36) |
//! | [`player_file`] | `Substrate.Core.PlayerFile` (`<name>.dat`) |
//! | [`schematic`] | `Substrate.ImportExport.Schematic` (WorldEdit `.schematic`) |
//! | [`base36`] | `Substrate.Core.Base36` (reconstruido desde CIL — REA) |
//! | [`keys`] | `Substrate.Core.RegionKey` / `ChunkKey` |

pub mod base36;
pub mod chunk_file;
pub mod cubic_region_file;
pub mod keys;
pub mod nbt_file;
pub mod player_file;
pub mod region_file;
pub mod schematic;

pub use base36::Base36;
pub use chunk_file::ChunkFile;
pub use cubic_region_file::CubicRegionFile;
pub use keys::{ChunkKey, RegionKey};
pub use nbt_file::{CompressionType, NbtFile};
pub use player_file::PlayerFile;
pub use region_file::RegionFile;
pub use schematic::Schematic;