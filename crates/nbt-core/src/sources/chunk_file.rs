//! Port de `Substrate.Core.ChunkFile` — fichero legacy de chunk
//! (`c.<cx>.<cz>.dat` con nombres base36, directorios `d1/d2/`).
//!
//! Solo cambia el nombre del fichero respecto a [`super::nbt_file::NbtFile`];
//! la lectura/escritura es la de NBTFile (GZip/None).
//!
//! Quirk fiel del constructor `(path, cx, cz)`:
//! - `c.<Base36(cx)>.<Base36(cz)>.dat`
//! - `while (cx < 0) cx += 64*64;` **después** de encodear (los nombres usan
//!   el cx original; el bucle solo afecta a los directorios)
//! - dirs: `Base36(cx % 64)` / `Base36(cz % 64)` (con cx ya normalizado ≥ 0)
//! - crea los directorios si no existen.

use std::path::Path;

use super::base36::Base36;
use super::nbt_file::NbtFile;

/// Port de `Substrate.Core.ChunkFile`.
pub struct ChunkFile {
    inner: NbtFile,
}

impl ChunkFile {
    /// `new ChunkFile(path)` — fichero directo.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self { inner: NbtFile::new(path) }
    }

    /// `new ChunkFile(path, cx, cz)` — construye el nombre legacy.
    pub fn with_coords(path: impl AsRef<Path>, cx: i32, cz: i32) -> Self {
        let cx64 = Base36::encode(cx);
        let cz64 = Base36::encode(cz);
        let file = format!("c.{cx64}.{cz64}.dat");

        let mut cx = cx;
        let mut cz = cz;
        while cx < 0 {
            cx += 64 * 64;
        }
        while cz < 0 {
            cz += 64 * 64;
        }
        let dir1 = Base36::encode(cx % 64);
        let dir2 = Base36::encode(cz % 64);

        let mut file_name = path.as_ref().join(&dir1);
        let _ = std::fs::create_dir_all(&file_name);
        file_name = file_name.join(&dir2);
        let _ = std::fs::create_dir_all(&file_name);
        file_name = file_name.join(&file);

        Self { inner: NbtFile::new(file_name) }
    }

    pub fn file_name(&self) -> &Path {
        self.inner.file_name()
    }

    pub fn exists(&self) -> bool {
        self.inner.exists()
    }

    pub fn read(&self) -> crate::error::Result<crate::tags::io::NbtTree> {
        self.inner.read()
    }

    pub fn save(&self, tree: &crate::tags::io::NbtTree) -> crate::error::Result<()> {
        self.inner.save(tree)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_names() {
        let cf = ChunkFile::with_coords("/tmp/x", 5, 7);
        assert!(cf.file_name().ends_with("c.5.7.dat"));

        let cf = ChunkFile::with_coords("/tmp/x", -1, 0);
        // encode(-1) = "-1" (quirk), dirs: cx=-1+4096=4095 → 4095%64=63 → "1r"
        assert!(cf.file_name().ends_with("c.-1.0.dat"), "{}", cf.file_name().display());
        let _ = std::fs::remove_dir_all("/tmp/x");
    }
}