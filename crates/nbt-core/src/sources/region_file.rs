//! Port de `Substrate.Core.RegionFile` — ficheros de región anvil (`.mca`
//! clásico y `.mcr` legacy; el mismo formato, solo cambia el nombre).
//!
//! Formato (idéntico a la spec de Minecraft):
//! - Header de 2 sectores (8192 B): 1024 offsets i32 BE + 1024 timestamps i32 BE.
//! - Cada chunk: 4 B longitud BE + 1 B versión (1=GZip, 2=Zlib) + datos.
//! - `offset = (sector << 8) | numSectors`; `0` = ausente.
//! - OutOfBounds: `x < 0 || x >= 32 || z < 0 || z >= 32`; índice `x + z*32`.
//!
//! Quirks fieles del original (los conserva el port):
//! - `sectorsNeeded = (length + 5) / 4096 + 1` — el `+1` final desperdicia
//!   un sector cuando el chunk encaja justo.
//! - `sectorsNeeded >= 256` → **return** (chunk > ~1 MB se descarta en silencio).
//! - Rewrite in-place solo si `sectorNumber != 0 && sectorsAllocated == sectorsNeeded`.
//! - Búsqueda de espacio libre replica el algoritmo con bug del original
//!   (`runStart` se reasigna dentro del loop; el primer hueco puede quedar
//!   desplazado).
//! - Lectura: `length > SectorBytes * numSectors` → null; versión desconocida
//!   → null; GZip/Zlib leen `length - 1` bytes.
//! - `ReadFile`: si `file.Length < SectorBytes` escribe 2 sectores cero;
//!   rellena a múltiplo de 4 KB; `sectorFree[0..2] = false`.
//! - `parseCoordinatesFromName` matchea contra **fileName completo** (regex
//!   anclada al final).
//!
//! Port en Rust: `File` + `Read/Seek/Write` (sin locks; el GUI es single-thread
//! en la fase de ports). `CubicRegionFile` reutiliza esta estructura con
//! `sector_bytes = 256` y otro patrón de nombre (módulo hermano).

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::error::{NbtError, Result};
use crate::tags::io::NbtTree;

use super::keys::RegionKey;

/// Versiones de chunk (constantes `VERSION_GZIP`/`VERSION_DEFLATE`).
pub const VERSION_GZIP: u8 = 1;
pub const VERSION_DEFLATE: u8 = 2;
/// Tamaño de cabecera de chunk: 4 B longitud + 1 B versión.
pub const CHUNK_HEADER_SIZE: i32 = 5;

/// Parámetros de sector (el base usa 4096; cubic 256).
#[derive(Debug, Clone, Copy)]
pub struct SectorParams {
    pub sector_bytes: u64,
    pub sector_ints: usize,
}

impl SectorParams {
    pub const fn anvil() -> Self {
        Self { sector_bytes: 4096, sector_ints: 1024 }
    }

    pub const fn cubic() -> Self {
        Self { sector_bytes: 256, sector_ints: 64 }
    }
}

/// Port de `Substrate.Core.RegionFile`.
pub struct RegionFile {
    file_name: PathBuf,
    params: SectorParams,
    /// Name pattern: `r\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$` (anvil) o
    /// `r2\.(-?[0-9]+)\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$` (cubic).
    name_pattern: NamePattern,
    file: Option<File>,
    offsets: Vec<i32>,
    chunk_timestamps: Vec<i32>,
    sector_free: Vec<bool>,
    size_delta: i64,
    last_modified: i32,
    disposed: bool,
}

/// Port del `_namePattern` (regex simple, sin crate de regex).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NamePattern {
    /// `r.X.Y.mc[ar]` — grupos 1=y 2=z.
    Anvil,
    /// `r2.X.Y.Z.mc[ar]` — grupos 1=x 3=z.
    Cubic,
}

/// `Debug` manual (el fichero interno no lo es de forma útil).
impl std::fmt::Debug for RegionFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegionFile")
            .field("file_name", &self.file_name)
            .field("sector_bytes", &self.params.sector_bytes)
            .field("disposed", &self.disposed)
            .finish()
    }
}

impl RegionFile {
    /// `new RegionFile(path)` — abre/crea y lee el header.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        Self::with_params(path, SectorParams::anvil(), NamePattern::Anvil)
    }

    /// Constructor con parámetros (usado por [`super::cubic_region_file::CubicRegionFile`]).
    pub fn with_params(path: impl AsRef<Path>, params: SectorParams, pattern: NamePattern) -> Result<Self> {
        let offsets = vec![0i32; params.sector_ints];
        let chunk_timestamps = vec![0i32; params.sector_ints];
        let file_name = path.as_ref().to_path_buf();

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false) // FileMode.OpenOrCreate: no trunca al abrir
            .open(&file_name)
            .map_err(|e| NbtError::msg(format!("RegionFile: {e}")))?;

        let mut rf = Self {
            file_name,
            params,
            name_pattern: pattern,
            file: Some(file),
            offsets,
            chunk_timestamps,
            sector_free: Vec::new(),
            size_delta: 0,
            last_modified: 0,
            disposed: false,
        };
        rf.read_file()?;
        Ok(rf)
    }

    /// `RegionFile.FileName` (path completo).
    pub fn file_name(&self) -> &Path {
        &self.file_name
    }

    /// `ReadFile()` — carga/crea el header y el mapa de sectores libres.
    fn read_file(&mut self) -> Result<()> {
        let file = self.file.as_mut().unwrap();

        // Crecer a 2 sectores si es menor que SectorBytes
        let len = file.seek(SeekFrom::End(0))?;
        if len < self.params.sector_bytes {
            file.seek(SeekFrom::Start(0))?;
            let zeros = vec![0u8; self.params.sector_bytes as usize * 2];
            file.write_all(&zeros)?;
            self.size_delta += self.params.sector_bytes as i64 * 2;
        }

        // Rellenar a múltiplo de SectorBytes
        let file = self.file.as_mut().unwrap();
        let len = file.seek(SeekFrom::End(0))?;
        let remainder = len % self.params.sector_bytes;
        if remainder != 0 {
            file.seek(SeekFrom::End(0))?;
            let pad = vec![0u8; (self.params.sector_bytes - remainder) as usize];
            file.write_all(&pad)?;
        }

        // Mapa de sectores
        let file = self.file.as_mut().unwrap();
        let len = file.seek(SeekFrom::End(0))?;
        let n_sectors = (len / self.params.sector_bytes) as usize;
        self.sector_free = vec![true; n_sectors];
        self.sector_free[0] = false; // offset table
        self.sector_free[1] = false; // timestamps

        // Offsets (1024 i32 BE)
        file.seek(SeekFrom::Start(0))?;
        let mut buf = [0u8; 4];
        for i in 0..self.params.sector_ints {
            file.read_exact(&mut buf)?;
            let offset = i32::from_be_bytes(buf);
            self.offsets[i] = offset;
            if offset != 0 {
                let sector = (offset >> 8) as usize;
                let count = (offset & 0xFF) as usize;
                if sector + count <= self.sector_free.len() {
                    for s in 0..count {
                        self.sector_free[sector + s] = false;
                    }
                }
            }
        }

        // Timestamps (1024 i32 BE)
        for i in 0..self.params.sector_ints {
            file.read_exact(&mut buf)?;
            self.chunk_timestamps[i] = i32::from_be_bytes(buf);
        }

        self.last_modified = unix_now();
        Ok(())
    }

    /// `LastModified()`.
    pub fn last_modified(&self) -> i32 {
        self.last_modified
    }

    /// `GetSizeDelta()` — crecimiento desde la última comprobación (y lo resetea).
    pub fn get_size_delta(&mut self) -> i64 {
        let ret = self.size_delta;
        self.size_delta = 0;
        ret
    }

    /// `HasChunk(x, z)`.
    pub fn has_chunk(&self, x: i32, z: i32) -> bool {
        self.get_offset(x, z) != 0
    }

    /// `GetTimestamp(x, z)`.
    pub fn get_timestamp(&self, x: i32, z: i32) -> i32 {
        self.chunk_timestamps[(x + z * 32) as usize]
    }

    /// `SetTimestamp(x, z, value)`.
    pub fn set_timestamp(&mut self, x: i32, z: i32, value: i32) -> Result<()> {
        let idx = (x + z * 32) as usize;
        self.chunk_timestamps[idx] = value;
        let file = self.file.as_mut().unwrap();
        file.seek(SeekFrom::Start(self.params.sector_bytes + (idx as u64) * 4))?;
        file.write_all(&value.to_be_bytes())?;
        Ok(())
    }

    /// `GetChunkDataInputStream(x, z)` + parseo → `NbtTree` (o `None` si no
    /// existe / error). El nombre de la raíz se pone desde la key.
    pub fn get_chunk(&mut self, x: i32, z: i32) -> Result<Option<NbtTree>> {
        if self.out_of_bounds(x, z) {
            return Ok(None);
        }
        let offset = self.get_offset(x, z);
        if offset == 0 {
            return Ok(None);
        }
        let sector_number = (offset >> 8) as usize;
        let num_sectors = (offset & 0xFF) as usize;

        let file = self.file.as_mut().unwrap();
        if sector_number + num_sectors > self.sector_free.len() {
            return Ok(None); // invalid sector
        }
        file.seek(SeekFrom::Start(sector_number as u64 * self.params.sector_bytes))?;

        let mut len_buf = [0u8; 4];
        file.read_exact(&mut len_buf)?;
        let length = i32::from_be_bytes(len_buf);
        if length as i64 > self.params.sector_bytes as i64 * num_sectors as i64 {
            return Ok(None); // invalid length
        }

        let mut version = [0u8; 1];
        file.read_exact(&mut version)?;
        let version = version[0];

        let mut data = vec![0u8; (length - 1).max(0) as usize];
        file.read_exact(&mut data)?;

        let tree = match version {
            VERSION_GZIP => {
                let mut gz = GzDecoder::new(&data[..]);
                NbtTree::read_from(&mut gz)?
            }
            VERSION_DEFLATE => {
                let mut z = ZlibDecoder::new(&data[..]);
                let mut out = Vec::new();
                z.read_to_end(&mut out)?;
                NbtTree::read_from(&mut std::io::Cursor::new(out))?
            }
            _ => return Ok(None), // unknown version
        };

        // El nombre de la raíz del chunk lo pone el árbol (fiel a Substrate:
        // RegionChunkDataNode usa el nombre del chunk "chunk.X.Z").
        Ok(Some(tree))
    }

    /// `GetChunkDataOutputStream` + `Write` — escribe un chunk (zlib) en (x,z).
    pub fn write_chunk(&mut self, x: i32, z: i32, tree: &NbtTree) -> Result<()> {
        if self.out_of_bounds(x, z) {
            return Ok(());
        }
        // serializar a buffer
        let mut raw = Vec::new();
        tree.write_to(&mut raw)?;
        // comprimir (zlib)
        let mut compressed = Vec::new();
        {
            let mut enc = ZlibEncoder::new(&mut compressed, Compression::default());
            enc.write_all(&raw)?;
            enc.finish()?;
        }
        self.write(x, z, &compressed, compressed.len() as i32, unix_now())
    }

    /// `write_chunk` con timestamp explícito.
    pub fn write_chunk_with_timestamp(&mut self, x: i32, z: i32, tree: &NbtTree, timestamp: i32) -> Result<()> {
        if self.out_of_bounds(x, z) {
            return Ok(());
        }
        let mut raw = Vec::new();
        tree.write_to(&mut raw)?;
        let mut compressed = Vec::new();
        {
            let mut enc = ZlibEncoder::new(&mut compressed, Compression::default());
            enc.write_all(&raw)?;
            enc.finish()?;
        }
        self.write(x, z, &compressed, compressed.len() as i32, timestamp)
    }

    /// `Write(x, z, data, length, timestamp)` — asigna sectores y escribe.
    fn write(&mut self, x: i32, z: i32, data: &[u8], length: i32, timestamp: i32) -> Result<()> {
        let offset = self.get_offset(x, z);
        let sector_number = (offset >> 8) as usize;
        let sectors_allocated = (offset & 0xFF) as usize;
        let sectors_needed = (length + CHUNK_HEADER_SIZE) / self.params.sector_bytes as i32 + 1;

        // máximo 256 sectores (~1 MB)
        if sectors_needed >= 256 {
            return Ok(());
        }

        if sector_number != 0 && sectors_allocated == sectors_needed as usize {
            // rewrite in-place
            self.write_sector(sector_number, data, length)?;
        } else {
            // asignar nuevos sectores
            // marcar los anteriores como libres
            for i in 0..sectors_allocated {
                if sector_number + i < self.sector_free.len() {
                    self.sector_free[sector_number + i] = true;
                }
            }
            // buscar espacio libre (algoritmo fiel con bug del original)
            let mut run_start = self.sector_free.iter().position(|b| *b);
            let mut run_length = 0usize;
            if let Some(mut start) = run_start {
                for (i, free) in self.sector_free.iter().enumerate().skip(start) {
                    if run_length != 0 {
                        if *free {
                            run_length += 1;
                        } else {
                            run_length = 0;
                        }
                    } else if *free {
                        start = i;
                        run_length = 1;
                    }
                    if run_length >= sectors_needed as usize {
                        break;
                    }
                }
                run_start = Some(start);
            }

            if run_length >= sectors_needed as usize {
                // reuse
                let sector_number = run_start.unwrap();
                let _ = self.set_offset(x, z, ((sector_number as i32) << 8) | sectors_needed);
                for i in 0..sectors_needed as usize {
                    self.sector_free[sector_number + i] = false;
                }
                self.write_sector(sector_number, data, length)?;
            } else {
                // grow
                let file = self.file.as_mut().unwrap();
                file.seek(SeekFrom::End(0))?;
                let sector_number = self.sector_free.len();
                let empty = vec![0u8; self.params.sector_bytes as usize];
                for _ in 0..sectors_needed as usize {
                    file.write_all(&empty)?;
                    self.sector_free.push(false);
                }
                self.size_delta += self.params.sector_bytes as i64 * sectors_needed as i64;
                self.write_sector(sector_number, data, length)?;
                let _ = self.set_offset(x, z, ((sector_number as i32) << 8) | sectors_needed);
            }
        }
        self.set_timestamp(x, z, timestamp)?;
        Ok(())
    }

    /// `Write(sectorNumber, data, length)` — escribe longitud+versión+datos.
    fn write_sector(&mut self, sector_number: usize, data: &[u8], length: i32) -> Result<()> {
        let file = self.file.as_mut().unwrap();
        file.seek(SeekFrom::Start(sector_number as u64 * self.params.sector_bytes))?;
        file.write_all(&(length + 1).to_be_bytes())?; // chunk length (+1 por la versión)
        file.write_all(&[VERSION_DEFLATE])?;
        file.write_all(&data[..length as usize])?;
        Ok(())
    }

    /// `DeleteChunk(x, z)` — ceroa los sectores y resetea offset/timestamp.
    pub fn delete_chunk(&mut self, x: i32, z: i32) -> Result<()> {
        let offset = self.get_offset(x, z);
        let sector_number = (offset >> 8) as usize;
        let sectors_allocated = (offset & 0xFF) as usize;
        let file = self.file.as_mut().unwrap();
        file.seek(SeekFrom::Start(sector_number as u64 * self.params.sector_bytes))?;
        let empty = vec![0u8; self.params.sector_bytes as usize];
        for _ in 0..sectors_allocated {
            file.write_all(&empty)?;
        }
        self.set_offset(x, z, 0)?;
        self.set_timestamp(x, z, 0)?;
        Ok(())
    }

    /// `OutOfBounds(x, z)`.
    fn out_of_bounds(&self, x: i32, z: i32) -> bool {
        !(0..32).contains(&x) || !(0..32).contains(&z)
    }

    /// `GetOffset(x, z)`.
    fn get_offset(&self, x: i32, z: i32) -> i32 {
        self.offsets[(x + z * 32) as usize]
    }

    /// `SetOffset(x, z, offset)`.
    fn set_offset(&mut self, x: i32, z: i32, offset: i32) -> Result<()> {
        let idx = (x + z * 32) as usize;
        self.offsets[idx] = offset;
        let file = self.file.as_mut().unwrap();
        file.seek(SeekFrom::Start(idx as u64 * 4))?;
        file.write_all(&offset.to_be_bytes())?;
        Ok(())
    }

    /// `parseCoordinatesFromName()` — matchea contra el nombre completo.
    pub fn parse_coordinates_from_name(&self) -> RegionKey {
        let file_name = self.file_name.to_string_lossy();
        match self.name_pattern {
            NamePattern::Anvil => {
                // r\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$
                if let Some((x, z)) = match_anvil(&file_name) {
                    RegionKey::new(x, z)
                } else {
                    RegionKey::INVALID
                }
            }
            NamePattern::Cubic => {
                // r2\.(-?[0-9]+)\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$
                if let Some((x, _, z)) = match_cubic(&file_name) {
                    RegionKey::new(x, z)
                } else {
                    RegionKey::INVALID
                }
            }
        }
    }

    /// `Close()` / `Dispose()`.
    pub fn close(&mut self) {
        self.file = None;
        self.disposed = true;
    }

    pub fn is_disposed(&self) -> bool {
        self.disposed
    }

    /// `SectorBytes` (para CubicRegionFile).
    pub fn sector_bytes(&self) -> u64 {
        self.params.sector_bytes
    }
}

impl Drop for RegionFile {
    fn drop(&mut self) {
        self.close();
    }
}

fn unix_now() -> i32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i32)
        .unwrap_or(0)
}

/// `r\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$` sobre el path completo.
///
/// El regex C# **no está anclado al inicio**: matchea "r.X.Y.mc?" en
/// cualquier parte del path (los directorios前面 pueden tener cualquier cosa,
/// incluso puntos). Port: desde el final, quitar ".mc?", luego Y, X, y
/// verificar que el segmento restante termina en "r.".
fn match_anvil(s: &str) -> Option<(i32, i32)> {
    let ext_pos = s.rfind(".mc")?;
    let ext = &s[ext_pos..];
    if ext != ".mca" && ext != ".mcr" {
        return None;
    }
    let before = &s[..ext_pos];
    // Y
    let y_pos = before.rfind('.')?;
    let y: i32 = before[y_pos + 1..].parse().ok()?;
    let s2 = &before[..y_pos];
    // X
    let x_pos = s2.rfind('.')?;
    let x: i32 = s2[x_pos + 1..].parse().ok()?;
    let s3 = &s2[..x_pos];
    // "r" antes de X (el '.' separador se consumió en x_pos; el regex C#
    // matchea 'r' seguida de '.' en cualquier parte del path, así que el
    // prefijo del directorio puede acabar en 'r' y también matchea)
    if !s3.ends_with('r') {
        return None;
    }
    Some((x, y))
}

/// `RegionFileDataNode.RegionCoordinates(path, out rx, out rz)` — parsea
/// (rx, rz) del nombre de fichero de una región **Anvil** (`r.X.Z.mca/mcr`).
/// `name` debe ser el `NodePathName` (`Path.GetFileName`); `None` si el
/// nombre no matchea el patrón (C# devuelve `false`). Usado por el
/// *Chunk Finder* (`FindBlock.Search`) para decidir si una región contiene
/// la región buscada.
pub fn anvil_coordinates(name: &str) -> Option<(i32, i32)> {
    match_anvil(name)
}

/// `r2\.(-?[0-9]+)\.(-?[0-9]+)\.(-?[0-9]+)\.mc[ar]$` — devuelve (x, y, z).
fn match_cubic(s: &str) -> Option<(i32, i32, i32)> {
    let ext_pos = s.rfind(".mc")?;
    let ext = &s[ext_pos..];
    if ext != ".mca" && ext != ".mcr" {
        return None;
    }
    let before = &s[..ext_pos];
    // Z
    let z_pos = before.rfind('.')?;
    let z: i32 = before[z_pos + 1..].parse().ok()?;
    let s2 = &before[..z_pos];
    // Y
    let y_pos = s2.rfind('.')?;
    let y: i32 = s2[y_pos + 1..].parse().ok()?;
    let s3 = &s2[..y_pos];
    // X
    let x_pos = s3.rfind('.')?;
    let x: i32 = s3[x_pos + 1..].parse().ok()?;
    let s4 = &s3[..x_pos];
    // "r2" antes de X (mismo razonamiento que anvil)
    if !s4.ends_with("r2") {
        return None;
    }
    Some((x, y, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anvil_name_parsing() {
        assert_eq!(match_anvil("/x/regions/r.-1.2.mca"), Some((-1, 2)));
        assert_eq!(match_anvil("/x/regions/r.0.0.mcr"), Some((0, 0)));
        assert_eq!(match_anvil("/x/regions/r.3.4.txt"), None);
        assert_eq!(match_anvil("/x/regions/r2.1.2.3.mca"), None); // cubic no matchea anvil
    }

    #[test]
    fn cubic_name_parsing() {
        assert_eq!(match_cubic("/x/regions/r2.-1.5.-2.mca"), Some((-1, 5, -2)));
        assert_eq!(match_cubic("/x/regions/r.1.2.mca"), None);
    }

    #[test]
    fn region_file_create_and_read_chunk() {
        let dir = std::env::temp_dir().join("nbt-core-test-regions");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("r.0.0.mca");
        let _ = std::fs::remove_file(&path);

        // crear región vacía
        {
            let mut rf = RegionFile::new(&path).unwrap();
            assert_eq!(rf.parse_coordinates_from_name(), RegionKey::new(0, 0));
            assert!(!rf.has_chunk(1, 2));

            // escribir un chunk
            use crate::tags::node::{TagNode, TagNodeCompound, TagNodeString};
            let mut root = TagNodeCompound::new();
            root.insert("x", TagNode::Int(42));
            root.insert("s", TagNode::Str(TagNodeString::new("hola")));
            let tree = NbtTree::with_root(root, "chunk.0.0");
            rf.write_chunk(1, 2, &tree).unwrap();
            assert!(rf.has_chunk(1, 2));
        }

        // re-abrir y leer
        {
            let mut rf = RegionFile::new(&path).unwrap();
            let tree = rf.get_chunk(1, 2).unwrap().expect("chunk presente");
            assert_eq!(tree.name(), "chunk.0.0");
            assert_eq!(tree.root().unwrap().get("x").unwrap().as_int(), Some(42));

            // borrar
            rf.delete_chunk(1, 2).unwrap();
            assert!(!rf.has_chunk(1, 2));
            assert!(rf.get_chunk(1, 2).unwrap().is_none());
        }

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn region_file_out_of_bounds() {
        let dir = std::env::temp_dir().join("nbt-core-test-regions2");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("r.0.0.mca");
        let mut rf = RegionFile::new(&path).unwrap();
        assert!(rf.get_chunk(32, 0).unwrap().is_none());
        assert!(rf.get_chunk(-1, 0).unwrap().is_none());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}