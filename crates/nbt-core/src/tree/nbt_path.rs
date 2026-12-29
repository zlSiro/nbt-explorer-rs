//! Port de `NBTExplorer.Model.NbtPathEnumerator` — enumeración de nodos por
//! ruta (`NbtPath`).
//!
//! `Path.GetPathRoot(path)` → raíz; el resto se parte por `/` o `\`. La
//! enumeración arranca en un `DirectoryDataNode(pathRoot)` expandido:
//!
//! - parte vacía → el propio nodo;
//! - `*` → todos los hijos (recursión con el resto);
//! - `**` → todos los hijos, cada uno con el resto **y** con los mismos
//!   niveles (backtrack; termina porque el árbol es finito);
//! - literal → hijos con `NodePathName == parte`.

use crate::error::Result;

use super::node::NodeTree;

/// Port de `NbtPathEnumerator`.
pub struct NbtPathEnumerator<'a> {
    tree: &'a mut NodeTree,
    root_node: usize,
    parts: Vec<String>,
}

impl<'a> NbtPathEnumerator<'a> {
    /// Crea el enumerador sobre el nodo `root_node` (el directorio raíz de
    /// `pathRoot`; en C# se crea un `DirectoryDataNode` nuevo).
    pub fn new(tree: &'a mut NodeTree, root_node: usize, path: &str) -> Self {
        let (_root, rest) = split_path_root(path);
        let parts = rest.split(['/', '\\']).map(|s| s.to_string()).collect();
        Self { tree, root_node, parts }
    }

    /// Enumera los nodos matcheados (índices de la arena).
    pub fn enumerate(&mut self) -> Result<Vec<usize>> {
        self.tree.expand(self.root_node)?;
        let parts = self.parts.clone();
        let mut out = Vec::new();
        self.enumerate_nodes(self.root_node, &parts, &mut out)?;
        Ok(out)
    }

    fn enumerate_nodes(
        &mut self,
        node: usize,
        levels: &[String],
        out: &mut Vec<usize>,
    ) -> Result<()> {
        self.tree.expand(node)?;
        if levels.is_empty() {
            out.push(node);
            return Ok(());
        }
        if self.tree.children(node).is_empty() {
            return Ok(());
        }
        let part = &levels[0];
        let rest = &levels[1..];
        let children = self.tree.children(node).to_vec();

        if part == "*" {
            for c in children {
                self.enumerate_nodes(c, rest, out)?;
            }
        } else if part == "**" {
            for c in children {
                self.enumerate_nodes(c, rest, out)?;
                self.enumerate_nodes(c, levels, out)?;
            }
        } else {
            for c in children {
                if self.tree.node_path_name(c) == *part {
                    self.enumerate_nodes(c, rest, out)?;
                }
            }
        }
        Ok(())
    }
}

/// `Path.GetPathRoot(path)` aproximado: `/` o `\` inicial, o unidad Windows
/// (`C:\`). Devuelve (root, resto).
fn split_path_root(path: &str) -> (String, String) {
    let bytes = path.as_bytes();
    if bytes.first() == Some(&b'/') || bytes.first() == Some(&b'\\') {
        (path[..1].to_string(), path[1..].to_string())
    } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let end = if bytes.get(2) == Some(&b'\\') || bytes.get(2) == Some(&b'/') {
            3
        } else {
            2
        };
        (path[..end].to_string(), path[end..].to_string())
    } else {
        (String::new(), path.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::node::{TagNode, TagNodeCompound};
    use std::path::PathBuf;

    fn build_dir() -> PathBuf {
        let dir = std::env::temp_dir().join("nbt-core-nbtpath");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a").join("b")).unwrap();
        std::fs::create_dir_all(dir.join("c")).unwrap();
        // ficheros .dat en a, a/b y c
        for (d, name) in [
            (&dir, "root.dat"),
            (&dir.join("a"), "one.dat"),
            (&dir.join("a").join("b"), "two.dat"),
            (&dir.join("c"), "three.dat"),
        ] {
            let mut root = TagNodeCompound::new();
            root.insert("x", TagNode::Byte(1));
            let tree = crate::tags::io::NbtTree::with_root(root, "");
            crate::sources::nbt_file::NbtFile::new(d.join(name))
                .save_with(&tree, crate::sources::nbt_file::CompressionType::GZip)
                .unwrap();
        }
        dir
    }

    #[test]
    fn path_root_split() {
        assert_eq!(split_path_root("/a/b"), ("/".to_string(), "a/b".to_string()));
        assert_eq!(split_path_root("a/b"), (String::new(), "a/b".to_string()));
        assert_eq!(
            split_path_root("C:\\x\\y"),
            ("C:\\".to_string(), "x\\y".to_string())
        );
    }

    #[test]
    fn enumerate_literal_and_glob() {
        let dir = build_dir();
        let mut tree = NodeTree::open_dir(&dir).unwrap();
        let r = tree.root();

        // literal: /a/one.dat
        let mut e = NbtPathEnumerator::new(&mut tree, r, "/a/one.dat");
        let found = e.enumerate().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(tree.node_name(found[0]).unwrap(), "one.dat");

        // `*` es un segmento COMPLETO (C# compara el segment entero): todos
        // los hijos del root.
        let mut e = NbtPathEnumerator::new(&mut tree, r, "/*");
        let found = e.enumerate().unwrap();
        let names: Vec<String> = found.iter().map(|c| tree.node_name(*c).unwrap()).collect();
        assert_eq!(names, vec!["a", "c", "root.dat"]);

        // `**`: backtrack por todo el árbol — cada nodo se empuja cuando los
        // niveles se agotan. El enumerador desciende también a los hijos de
        // tag de los ficheros (fiel a EnumerateNodes, que no distingue kinds):
        //   a, b, two.dat, x, one.dat, x, c, three.dat, x, root.dat, x
        let mut e = NbtPathEnumerator::new(&mut tree, r, "/**");
        let found = e.enumerate().unwrap();
        let names: Vec<String> = found.iter().map(|c| tree.node_name(*c).unwrap()).collect();
        assert_eq!(names.len(), 11);
        for expected in ["a", "b", "c", "root.dat", "one.dat", "two.dat", "three.dat"] {
            assert!(names.contains(&expected.to_string()), "falt {expected} en {names:?}");
        }
        // un hijo "x" por cada .dat (4 ficheros)
        assert_eq!(names.iter().filter(|n| *n == "x").count(), 4);

        let _ = std::fs::remove_dir_all(&dir);
    }
}