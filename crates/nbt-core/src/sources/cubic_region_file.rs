//! Port de `NBTExplorer.Model.CubicRegionFile` — región cúbica
//! (`r2.X.Y.Z.mca`, sector 256 B).
//!
//! Hereda [`super::region_file::RegionFile`] con:
//! - `SectorBytes = 256` (en vez de 4096).
//! - `EmptySector = 256` bytes.
//! - Name pattern `r2\.(-?[0-9]+)\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$`:
//!   **x = grupo 1, z = grupo 3** (el grupo 2 es Y, la altura).
//!
//! El patrón de cubics: `CubicRegionDataNode` usa `^r2(\.-?\d+){3}\.(mcr|mca)$`
//! para reconocer el fichero en el directorio.

use std::path::Path;

use crate::error::Result;

use super::keys::RegionKey;
use super::region_file::{NamePattern, RegionFile, SectorParams};

/// Port de `NBTExplorer.Model.CubicRegionFile`.
pub struct CubicRegionFile {
    inner: RegionFile,
}

impl CubicRegionFile {
    /// `new CubicRegionFile(path)`.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            inner: RegionFile::with_params(path, SectorParams::cubic(), NamePattern::Cubic)?,
        })
    }

    /// Acceso al inner (para `get_chunk`/`write_chunk`/`delete_chunk`).
    pub fn inner(&mut self) -> &mut RegionFile {
        &mut self.inner
    }

    /// `parseCoordinatesFromName()` — x=grupo1, z=grupo3.
    pub fn parse_coordinates_from_name(&self) -> RegionKey {
        self.inner.parse_coordinates_from_name()
    }

    pub fn file_name(&self) -> &Path {
        self.inner.file_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_name() {
        let dir = std::env::temp_dir().join("nbt-core-test-cubic");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("r2.-3.64.-7.mca");
        let cf = CubicRegionFile::new(&path).unwrap();
        let key = cf.parse_coordinates_from_name();
        assert_eq!(key.x(), -3);
        assert_eq!(key.z(), -7);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}