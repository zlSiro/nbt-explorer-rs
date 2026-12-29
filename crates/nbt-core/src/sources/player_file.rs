//! Port de `Substrate.Core.PlayerFile` — `players/<name>.dat`.
//!
//! Solo cambia el nombre; lectura/escritura = [`super::nbt_file::NbtFile`].

use std::path::Path;

use super::nbt_file::NbtFile;

/// Port de `Substrate.Core.PlayerFile`.
pub struct PlayerFile {
    inner: NbtFile,
}

impl PlayerFile {
    /// `new PlayerFile(path)`.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self { inner: NbtFile::new(path) }
    }

    /// `new PlayerFile(path, name)` — crea el directorio si falta.
    pub fn with_name(path: impl AsRef<Path>, name: &str) -> Self {
        let _ = std::fs::create_dir_all(path.as_ref());
        let file_name = path.as_ref().join(format!("{name}.dat"));
        Self { inner: NbtFile::new(file_name) }
    }

    /// `PlayerFile.NameFromFilename(filename)` — quita `.dat`.
    pub fn name_from_filename(filename: &str) -> String {
        filename.strip_suffix(".dat").unwrap_or(filename).to_string()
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
    fn name_from_filename() {
        assert_eq!(PlayerFile::name_from_filename("jpablo.dat"), "jpablo");
        assert_eq!(PlayerFile::name_from_filename("notdat"), "notdat");
    }
}