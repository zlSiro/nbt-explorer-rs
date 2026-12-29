//! Port de `Substrate.Core.NBTFile` — acceso a un fichero `.nbt`/`.dat` con
//! compresión (GZip por defecto; None/Zlib/Deflate opcionales).
//!
//! C# devuelve streams (`GetDataInputStream`/`GetDataOutputStream` +
//! `NBTBuffer` que escribe al cerrar). Port: lectura a `NbtTree` y escritura
//! del árbol, manteniendo la misma compresión detectada/usada.
//!
//! Detección de compresión (la hace `NbtFileDataNode.TryCreateFrom` en el
//! tree, no esta clase): **GZip → None**. Zlib/Deflate solo si se piden
//! explícitamente.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::{GzEncoder, ZlibEncoder};
use flate2::Compression;

use crate::error::{NbtError, Result};
use crate::tags::io::NbtTree;

/// `Substrate.Core.CompressionType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressionType {
    /// Sin comprimir (`.dat` plano).
    #[default]
    None,
    /// Zlib (`.mca` chunk version 2; NBTFile explícito).
    Zlib,
    /// Deflate raw (no usado por la GUI).
    Deflate,
    /// GZip (`level.dat`, `.mca` chunk version 1, `.schematic`).
    GZip,
}

/// Port de `Substrate.Core.NBTFile`.
pub struct NbtFile {
    filename: PathBuf,
    compression: CompressionType,
}

impl NbtFile {
    /// `new NBTFile(path)` — compresión GZip por defecto.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self { filename: path.as_ref().to_path_buf(), compression: CompressionType::GZip }
    }

    /// `NBTFile.FileName`.
    pub fn file_name(&self) -> &Path {
        &self.filename
    }

    /// Compresión asociada (la que usa `read`/`save` por defecto).
    pub fn compression(&self) -> CompressionType {
        self.compression
    }

    pub fn set_compression(&mut self, c: CompressionType) {
        self.compression = c;
    }

    /// `NBTFile.Exists()`.
    pub fn exists(&self) -> bool {
        self.filename.exists()
    }

    /// `NBTFile.Delete()`.
    pub fn delete(&self) -> std::io::Result<()> {
        std::fs::remove_file(&self.filename)
    }

    /// `NBTFile.GetModifiedTime()` — epoch seconds (como el C#: Ticks/1e6 →
    /// segundos desde 1970).
    pub fn get_modified_time(&self) -> std::io::Result<i64> {
        let meta = std::fs::metadata(&self.filename)?;
        let mtime = meta.modified()?;
        Ok(mtime.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0))
    }

    /// `GetDataInputStream(compression)` + `NbtTree.ReadFrom` — abre,
    /// descomprime y parsea.
    pub fn read(&self) -> Result<NbtTree> {
        let file = File::open(&self.filename).map_err(|_| NbtError::NbtInputStream)?;
        self.read_streamed(file)
    }

    /// `read` con compresión explícita.
    pub fn read_with(&self, compression: CompressionType) -> Result<NbtTree> {
        let file = File::open(&self.filename).map_err(|_| NbtError::NbtInputStream)?;
        self.read_streamed_with(file, compression)
    }

    fn read_streamed(&self, file: File) -> Result<NbtTree> {
        self.read_streamed_with(file, self.compression)
    }

    /// El nombre de raíz lo pone `NbtTree::read_from` al parsear (lo escribe
    /// el fichero: `ReadRoot` → `_rootName = ReadString().Data`) — **fiel a
    /// Substrate 1.3.11**; `NbtFileDataNode.NodeDisplay` lo usa para
    /// `[nombre: N entries]` (oráculo: `legacy/test.nbt` →
    /// `[hello world: 1 entries]`). No sobrescribir con el nombre del
    /// fichero.
    fn read_streamed_with(&self, file: File, compression: CompressionType) -> Result<NbtTree> {
        match compression {
            CompressionType::None => {
                NbtTree::read_from(&mut std::io::BufReader::new(file))
            }
            CompressionType::GZip => {
                let mut gz = GzDecoder::new(std::io::BufReader::new(file));
                NbtTree::read_from(&mut gz)
            }
            CompressionType::Zlib => {
                let mut z = ZlibDecoder::new(std::io::BufReader::new(file));
                NbtTree::read_from(&mut z)
            }
            CompressionType::Deflate => {
                // Deflate raw: flate2 no expone raw-decode sin header; se usa
                // un Read con Adler32=0 (como Ionic.Zlib DeflateStream).
                let mut z = flate2::read::DeflateDecoder::new(std::io::BufReader::new(file));
                NbtTree::read_from(&mut z)
            }
        }
    }

    /// `GetDataOutputStream(compression)` + `NbtTree.WriteTo` — parsea el
    /// árbol y lo escribe con la compresión dada (GZip por defecto).
    pub fn save(&self, tree: &NbtTree) -> Result<()> {
        self.save_with(tree, self.compression)
    }

    /// `save` con compresión explícita.
    pub fn save_with(&self, tree: &NbtTree, compression: CompressionType) -> Result<()> {
        // serializar a buffer (como NBTBuffer: MemoryStream → fichero al cerrar)
        let mut buf = Vec::new();
        tree.write_to(&mut buf)?;

        let file = File::create(&self.filename).map_err(|_| NbtError::NbtOutputStream)?;
        match compression {
            CompressionType::None => {
                let mut f = std::io::BufWriter::new(file);
                f.write_all(&buf)?;
            }
            CompressionType::GZip => {
                // `Compression::best()` (9): el `GZipStream` de Mono sin nivel
                // explícito (Substrate `NBTFile.GetDataInputStream`) comprime
                // a 9 (probe wine: body 908 bytes == level 9; default 6 → 913).
                let mut enc = GzEncoder::new(std::io::BufWriter::new(file), Compression::best());
                enc.write_all(&buf)?;
                enc.finish()?;
                patch_gzip_header(&self.filename)?;
            }
            CompressionType::Zlib => {
                let mut enc = ZlibEncoder::new(std::io::BufWriter::new(file), Compression::default());
                enc.write_all(&buf)?;
                enc.finish()?;
            }
            CompressionType::Deflate => {
                // raw deflate: flate2 write sin header —近似 Ionic DeflateStream
                let mut enc = flate2::write::DeflateEncoder::new(
                    std::io::BufWriter::new(file),
                    Compression::default(),
                );
                enc.write_all(&buf)?;
                enc.finish()?;
            }
        }
        Ok(())
    }

    /// `save` a otra ruta (FileMode.Create en C#).
    pub fn save_as(&self, tree: &NbtTree, path: impl AsRef<Path>, compression: CompressionType) -> Result<()> {
        let path = path.as_ref();
        let mut buf = Vec::new();
        tree.write_to(&mut buf)?;
        let file = File::create(path).map_err(|_| NbtError::NbtOutputStream)?;
        match compression {
            CompressionType::None => {
                let mut f = std::io::BufWriter::new(file);
                f.write_all(&buf)?;
            }
            CompressionType::GZip => {
                // `Compression::best()` (9): paridad con el GZipStream de
                // Mono (probe wine, ver save_with).
                let mut enc = GzEncoder::new(std::io::BufWriter::new(file), Compression::best());
                enc.write_all(&buf)?;
                enc.finish()?;
                patch_gzip_header(path)?;
            }
            CompressionType::Zlib => {
                let mut enc = ZlibEncoder::new(std::io::BufWriter::new(file), Compression::default());
                enc.write_all(&buf)?;
                enc.finish()?;
            }
            CompressionType::Deflate => {
                let mut enc = flate2::write::DeflateEncoder::new(
                    std::io::BufWriter::new(file),
                    Compression::default(),
                );
                enc.write_all(&buf)?;
                enc.finish()?;
            }
        }
        Ok(())
    }
}

/// Cabecera gzip de `GZipStream` de Mono: **MTIME = tiempo actual** (Mono lo
/// escribe; `GzEncoder` de flate2 escribe 0) y **XFL = 0** (flate2 pone 2
/// para `Compression::best()`); se parchean tras `finish`. El backend es
/// zlib C (feature `zlib` del workspace) para paridad de bytes del deflate
/// con Mono (miniz difiere en tie-break: probe wine → 901 vs 902 bytes con
/// el mismo contenido; nivel 9 = `Compression::best()`, probe → 908).
fn patch_gzip_header(path: &Path) -> Result<()> {
    use std::io::Seek;
    let mtime = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);
    let mut f = std::fs::OpenOptions::new().write(true).open(path)?;
    f.seek(std::io::SeekFrom::Start(4))?;
    f.write_all(&mtime.to_le_bytes())?;
    f.write_all(&[0x00])?; // byte 8: XFL = 0 (fiel a Mono)
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../analysis/corpus").join(rel)
    }

    #[test]
    fn read_gzip_level_dat() {
        let path = corpus("substrate-data/1_6_4-survival/level.dat");
        if !path.exists() {
            return;
        }
        let f = NbtFile::new(&path);
        assert!(f.exists());
        let tree = f.read().unwrap();
        assert_eq!(tree.name(), "");
        let root = tree.root().unwrap();
        assert_eq!(root.len(), 1);
        assert!(root.get("Data").unwrap().as_compound().unwrap().len() >= 20);
    }

    #[test]
    fn save_round_trip() {
        let path = corpus("substrate-data/1_6_4-survival/level.dat");
        if !path.exists() {
            return;
        }
        let f = NbtFile::new(&path);
        let tree = f.read().unwrap();
        let out = std::env::temp_dir().join("nbt-core-test-level.dat");
        let _ = std::fs::remove_file(&out);
        f.save_as(&tree, &out, CompressionType::GZip).unwrap();
        let back = NbtFile::new(&out).read().unwrap();
        assert_eq!(back.name(), "");
        assert_eq!(back.root(), tree.root());
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn read_plain_dat() {
        // legacy/test.nbt es plano (según corpus)
        let path = corpus("legacy/test.nbt");
        if !path.exists() {
            return;
        }
        let f = NbtFile::new(&path);
        // prueba GZip → None
        let tree = f.read_with(CompressionType::GZip).or_else(|_| f.read_with(CompressionType::None));
        assert!(tree.is_ok());
    }
}