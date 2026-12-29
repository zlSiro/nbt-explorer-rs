//! Port de `Substrate.Data`/`NBTUtil` — formato de texto del árbol.
//!
//! Oráculo disponible: `NBTUtil.exe --printtree` (verificado con wine).
//!
//! - [`print_tree`] = `PrintTreeOperation.PrintSubTree`:
//!   `indent + " + " + TypePrinter.Print(node, showTypes)`, con
//!   `indent += last ? "  " : " |"` y recursión por hijos (expand incluido).
//! - [`print_operation`] = `PrintOperation`: el nodo + sus hijos directos
//!   con prefijo `" | "` (sin recursión).
//! - [`type_key`] = `TypePrinter._key`: b/s/i/l/f/d/T/B/I/S/L(**list**)/C/
//!   N/R/r/R (cubic)/`/` (dir). **`TagLongArrayDataNode` AUSENTE** del
//!   diccionario shipped (verificado en la TypeRef table de NBTUtil.exe) →
//!   `Print` retorna `""` (paridad 0x0C: sin nombre, sin display). Igual
//!   `RootDataNode` y `SchematicDataNode`.
//!
//! `TextView.cs` de NBTExplorer.exe (Text View/clipboard) no está en el
//! checkout; si se quiere paridad exacta con la GUI, extraer su CIL
//! (RVA 102398 `GetRawData`) vía REA.

use crate::tree::node::{DataNodeKind, NodeTree};

/// `TypePrinter._key[typeof(...)]` — None si el tipo no está en el diccionario.
pub fn type_key(kind: DataNodeKind) -> Option<&'static str> {
    match kind {
        DataNodeKind::Byte => Some("b"),
        DataNodeKind::Short => Some("s"),
        DataNodeKind::Int => Some("i"),
        DataNodeKind::Long => Some("l"),
        DataNodeKind::Float => Some("f"),
        DataNodeKind::Double => Some("d"),
        DataNodeKind::Str => Some("T"),
        DataNodeKind::ByteArray => Some("B"),
        DataNodeKind::IntArray => Some("I"),
        DataNodeKind::ShortArray => Some("S"),
        DataNodeKind::List => Some("L"),
        DataNodeKind::Compound => Some("C"),
        DataNodeKind::NbtFile => Some("N"),
        DataNodeKind::RegionFile => Some("R"),
        DataNodeKind::CubicRegion => Some("R"),
        DataNodeKind::RegionChunk => Some("r"),
        DataNodeKind::Directory => Some("/"),
        // RootDataNode, SchematicDataNode y TagLongArrayDataNode: ausentes
        // del diccionario C# shipped → Print retorna "".
        DataNodeKind::Root | DataNodeKind::Schematic | DataNodeKind::LongArray => None,
    }
}

/// `TypePrinter.Print(node, showType)`.
pub fn print_node(tree: &NodeTree, i: usize, show_types: bool) -> String {
    match type_key(tree.kind(i)) {
        Some(k) => {
            let display = tree.node_display(i);
            if show_types {
                format!("<{k}> {display}")
            } else {
                display
            }
        }
        None => String::new(),
    }
}

/// `PrintTreeOperation` — árbol completo con `+`/`|`/espacios.
pub fn print_tree(tree: &mut NodeTree, i: usize, show_types: bool) -> String {
    let mut out = String::new();
    print_subtree(tree, i, show_types, "", true, &mut out);
    out
}

fn print_subtree(
    tree: &mut NodeTree,
    i: usize,
    show_types: bool,
    indent: &str,
    last: bool,
    out: &mut String,
) {
    out.push_str(indent);
    out.push_str(" + ");
    out.push_str(&print_node(tree, i, show_types));
    out.push('\n');

    let indent2 = if last {
        format!("{indent}  ")
    } else {
        format!("{indent} |")
    };
    let _ = tree.expand(i);
    let children = tree.children(i).to_vec();
    let count = children.len();
    for (n, c) in children.iter().enumerate() {
        print_subtree(tree, *c, show_types, &indent2, n + 1 == count, out);
    }
}

/// `PrintOperation` — el nodo + hijos directos (`" | "`), sin recursión.
pub fn print_operation(tree: &mut NodeTree, i: usize, show_types: bool) -> String {
    let mut out = String::new();
    out.push_str(&print_node(tree, i, show_types));
    out.push('\n');
    if tree.kind(i).is_container_type() {
        let _ = tree.expand(i);
        for c in tree.children(i).to_vec() {
            out.push_str(" | ");
            out.push_str(&print_node(tree, c, show_types));
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::node::{TagNode, TagNodeCompound};

    #[test]
    fn type_keys() {
        assert_eq!(type_key(DataNodeKind::Byte), Some("b"));
        assert_eq!(type_key(DataNodeKind::Str), Some("T"));
        assert_eq!(type_key(DataNodeKind::List), Some("L"));
        // Paridad 0x0C: TagLongArrayDataNode ausente del TypePrinter shipped.
        assert_eq!(type_key(DataNodeKind::LongArray), None);
        assert_eq!(type_key(DataNodeKind::Compound), Some("C"));
        assert_eq!(type_key(DataNodeKind::NbtFile), Some("N"));
        assert_eq!(type_key(DataNodeKind::RegionFile), Some("R"));
        assert_eq!(type_key(DataNodeKind::CubicRegion), Some("R"));
        assert_eq!(type_key(DataNodeKind::RegionChunk), Some("r"));
        assert_eq!(type_key(DataNodeKind::Directory), Some("/"));
        assert_eq!(type_key(DataNodeKind::Root), None);
        assert_eq!(type_key(DataNodeKind::Schematic), None);
    }

    #[test]
    fn print_tree_format() {
        let dir = std::env::temp_dir().join("nbt-core-text");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        root.insert("c", {
            let mut c = TagNodeCompound::new();
            c.insert("i", TagNode::Int(7));
            TagNode::Compound(c)
        });
        let path = dir.join("t.dat");
        let tree = crate::tags::io::NbtTree::with_root(root, "");
        crate::sources::nbt_file::NbtFile::new(&path)
            .save_with(&tree, crate::sources::nbt_file::CompressionType::GZip)
            .unwrap();

        let mut nt = NodeTree::open_file(&path).unwrap();
        let r = nt.root();
        // El enumerador del CLI expande el target → root cargado antes del
        // print (NodeDisplay con conteo); aquí se emula.
        nt.expand(r).unwrap();
        let out = print_tree(&mut nt, r, false);
        let expected = " + t.dat [2 entries]\n   + b: 1\n   + c: 1 entry\n     + i: 7\n";
        assert_eq!(out, expected);

        let out = print_tree(&mut nt, r, true);
        let expected = " + <N> t.dat [2 entries]\n   + <b> b: 1\n   + <C> c: 1 entry\n     + <i> i: 7\n";
        assert_eq!(out, expected);

        let out = print_operation(&mut nt, r, false);
        let expected = "t.dat [2 entries]\n | b: 1\n | c: 1 entry\n";
        assert_eq!(out, expected);

        let _ = std::fs::remove_dir_all(&dir);
    }
}