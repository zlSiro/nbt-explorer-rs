//! Port de `NBTExplorer.Model.FileTypeRegistry` — registro de tipos de
//! fichero reconocidos por nombre (los 3 del static ctor de C#).
//!
//! Orden de registro (fiel): `NbtFileDataNode`, `RegionFileDataNode`,
//! `CubicRegionDataNode`. `DirectoryDataNode.ExpandCore` recorre
//! `RegisteredTypes` **sin break** → el último tipo que matchea gana (los
//! patrones son mutuamente excluyentes en la práctica).
//!
//! Patrones (sobre `Path.GetFileName`, fiels a las regex C#):
//! - NbtFile: `\.(dat|nbt|schematic|dat_mcr|dat_old|bpt|rc)$` (IsMatch,
//!   case-sensitive).
//! - RegionFile: `^r\.(-?\d+)\.(-?\d+)\.(mcr|mca)$`.
//! - CubicRegion: `^r2(\.-?\d+){3}\.(mcr|mca)$`.

use std::path::Path;

use crate::sources::nbt_file::{CompressionType, NbtFile};

use super::node::NodeData;

/// Un tipo registrado: test de nombre + fábrica de nodo.
#[derive(Debug, Clone, Copy)]
pub struct FileTypePattern {
    pub name: &'static str,
    pub test: fn(&str) -> bool,
}

/// Port de `FileTypeRegistry`.
#[derive(Debug, Clone, Default)]
pub struct FileTypeRegistry {
    patterns: Vec<FileTypePattern>,
}

impl FileTypeRegistry {
    /// Registry estático (NbtFile, RegionFile, CubicRegion — en ese orden).
    pub fn new() -> Self {
        Self {
            patterns: vec![
                FileTypePattern { name: "NbtFile", test: nbt_file_pattern },
                FileTypePattern { name: "RegionFile", test: region_file_pattern },
                FileTypePattern { name: "CubicRegion", test: cubic_region_pattern },
            ],
        }
    }

    pub fn registered(&self) -> &[FileTypePattern] {
        &self.patterns
    }

    /// `NamePatternTest(path)` — algún tipo matchea.
    pub fn name_pattern_test(&self, path: &str) -> bool {
        let name = file_name(path);
        self.patterns.iter().any(|p| (p.test)(name))
    }

    /// `NodeCreate(path)` — el último tipo que matchea gana (fiel al bucle
    /// sin break de `DirectoryDataNode.ExpandCore`). Devuelve el `NodeData`
    /// sin adjuntar a arena.
    pub fn node_create(&self, path: &Path) -> Option<NodeData> {
        let lossy = path.to_string_lossy();
        let name = file_name(&lossy);
        let mut result = None;
        for p in &self.patterns {
            if (p.test)(name) {
                result = self.create(p.name, path);
            }
        }
        result
    }

    fn create(&self, name: &str, path: &Path) -> Option<NodeData> {
        match name {
            "NbtFile" => create_nbt_file(path),
            "RegionFile" => Some(NodeData::RegionFile {
                path: path.to_path_buf(),
                region: None,
                delete_queue: Vec::new(),
            }),
            "CubicRegion" => Some(NodeData::CubicRegion {
                path: path.to_path_buf(),
                region: None,
                delete_queue: Vec::new(),
            }),
            _ => None,
        }
    }
}

/// `NbtFileDataNode.TryCreateFrom(path)`: prueba GZip; si la raíz es null o
/// falla, prueba None. **El árbol leído se descarta** — C# devuelve
/// `new NbtFileDataNode(path, compressionType)` (constructor privado,
/// `_tree = null`): la lectura es solo **validación** (Root == null → null).
/// El nodo queda **lazy**: `NodeDisplay` = nombre sin conteo hasta que
/// `ExpandCore` carga el árbol (oráculo: `--print` sobre un directorio →
/// ` | level.dat` sin `[N entries]`; el enumerador expande el target → con
/// conteo). `compression` se conserva para el load perezoso.
fn create_nbt_file(path: &Path) -> Option<NodeData> {
    for compression in [CompressionType::GZip, CompressionType::None] {
        if let Ok(tree) = NbtFile::new(path).read_with(compression) {
            if tree.root().is_some() {
                return Some(NodeData::NbtFile {
                    path: path.to_path_buf(),
                    compression,
                    tree: None,
                });
            }
        }
    }
    None
}

fn file_name(path: &str) -> &str {
    // Path.GetFileName: último componente (sin separador final).
    let trimmed = path.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(i) => &trimmed[i + 1..],
        None => trimmed,
    }
}

/// `\.(dat|nbt|schematic|dat_mcr|dat_old|bpt|rc)$`
fn nbt_file_pattern(name: &str) -> bool {
    ["dat", "nbt", "schematic", "dat_mcr", "dat_old", "bpt", "rc"]
        .iter()
        .any(|ext| name.ends_with(&format!(".{ext}")))
}

/// `^r\.(-?\d+)\.(-?\d+)\.(mcr|mca)$`
fn region_file_pattern(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("r.") else {
        return false;
    };
    let Some((_, rest)) = split_int(rest) else {
        return false;
    };
    let Some((_, rest)) = split_int(rest) else {
        return false;
    };
    rest == "mcr" || rest == "mca"
}

/// `^r2(\.-?\d+){3}\.(mcr|mca)$` — tras "r2" vienen 3 grupos `.-?\d+`
/// (el punto de cada grupo cuenta) y la extensión con su punto.
fn cubic_region_pattern(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("r2") else {
        return false;
    };
    let mut rest = rest;
    for _ in 0..3 {
        let Some(r) = rest.strip_prefix('.') else {
            return false;
        };
        match skip_int(r) {
            Some(r2) => rest = r2,
            None => return false,
        }
    }
    rest == ".mcr" || rest == ".mca"
}

/// Consume `-?\d+` seguido de `.`; devuelve (valor, resto tras el punto).
fn split_int(s: &str) -> Option<(i64, &str)> {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1i64, r),
        None => (1i64, s),
    };
    let mut val: i64 = 0;
    let mut n = 0;
    let mut rest = rest;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            val = val.saturating_mul(10) + (c as i64 - '0' as i64);
            n += 1;
            rest = &rest[1..];
        } else {
            break;
        }
    }
    if n == 0 {
        return None;
    }
    let rest = rest.strip_prefix('.')?;
    Some((sign * val, rest))
}

/// Consume `-?\d+` (sin punto final).
fn skip_int(s: &str) -> Option<&str> {
    let s = s.strip_prefix('-').unwrap_or(s);
    let mut rest = s;
    let mut n = 0;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            n += 1;
            rest = &rest[1..];
        } else {
            break;
        }
    }
    if n == 0 {
        None
    } else {
        Some(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_patterns() {
        assert!(nbt_file_pattern("level.dat"));
        assert!(nbt_file_pattern("level.dat_mcr"));
        assert!(nbt_file_pattern("foo.schematic"));
        assert!(nbt_file_pattern("foo.rc"));
        assert!(!nbt_file_pattern("r.0.0.mca"));
        assert!(!nbt_file_pattern("foo.txt"));

        assert!(region_file_pattern("r.0.0.mca"));
        assert!(region_file_pattern("r.-1.2.mcr"));
        assert!(region_file_pattern("r.31.31.mca"));
        assert!(!region_file_pattern("r2.-1.2.3.mca"));
        assert!(!region_file_pattern("xr.0.0.mca")); // ^ anclado
        assert!(!region_file_pattern("r.0.0.txt"));

        assert!(cubic_region_pattern("r2.-3.64.-7.mca"));
        assert!(cubic_region_pattern("r2.0.0.0.mcr"));
        assert!(!cubic_region_pattern("r2.0.0.mca"));
        assert!(!cubic_region_pattern("r.0.0.mca"));
    }

    #[test]
    fn registry_lookup() {
        let reg = FileTypeRegistry::new();
        assert!(reg.name_pattern_test("/x/level.dat"));
        assert!(reg.name_pattern_test("/x/regions/r.0.0.mca"));
        assert!(reg.name_pattern_test("/x/regions/r2.0.0.0.mca"));
        assert!(!reg.name_pattern_test("/x/foo.txt"));

        let dir = std::env::temp_dir().join("nbt-core-registry");
        let _ = std::fs::create_dir_all(&dir);
        // fichero nbt gzip
        let path = dir.join("t.dat");
        let mut root = crate::tags::node::TagNodeCompound::new();
        root.insert("a", crate::tags::node::TagNode::Byte(1));
        let tree = crate::tags::io::NbtTree::with_root(root, "");
        NbtFile::new(&path).save_with(&tree, CompressionType::GZip).unwrap();
        let data = reg.node_create(&path).unwrap();
        assert!(matches!(data, NodeData::NbtFile { .. }));
        // región (no existe el fichero: el create de región es lazy)
        let data = reg.node_create(dir.join("r.0.0.mca").as_path()).unwrap();
        assert!(matches!(data, NodeData::RegionFile { .. }));
        let data = reg.node_create(dir.join("r2.0.0.0.mca").as_path()).unwrap();
        assert!(matches!(data, NodeData::CubicRegion { .. }));
        // .txt → None
        assert!(reg.node_create(dir.join("x.txt").as_path()).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}