//! Port de `NBTUtil.Ops.*` — las 5 `ConsoleOperation` + `TypePrinter`.
//!
//! `TypePrinter.Print` ya está porteado en [`nbt_core::text`] (paridad 88/88
//! printtree): [`text::print_node`], [`text::print_tree`],
//! [`text::print_operation`].
//!
//! - [`PrintOperation`]: CanProcess siempre true; Process = nodo + hijos
//!   directos con `" | "` (= `text::print_operation`).
//! - [`PrintTreeOperation`]: árbol recursivo (= `text::print_tree`).
//! - [`JsonOperation`]: CanProcess = NbtFileDataNode | TagDataNode; Process
//!   = `Values[0]` + `File.OpenWrite` (**sin truncate**) + UTF8 sin BOM.
//! - [`EditOperation`] (`--setvalue`): OptionsValid = Values no vacío;
//!   CanProcess = TagDataNode + CanEditNode + **3** exclusiones de array
//!   (shipped CIL: 0x5a/0x5b/0x5c; LongArray NO — master tiene 4); Process =
//!   `TagDataNode.Parse(value)` (as-cast sin null-check → NRE).
//! - [`SetListOperation`] (`--setlist`): CanProcess = TagListDataNode;
//!   Process = Clear + per value `DefaultTag(ValueType)` → Parse →
//!   `AppendTag` (as-cast sin null-check → NRE).

use std::fs::OpenOptions;
use std::io::Write;

use nbt_core::tags::node::TagNode;
use nbt_core::tags::tag_type::TagType;
use nbt_core::text;
use nbt_core::tree::node::{
    parse_value, DataNode, DataNodeKind, NodeCapabilities, NodeData, NodeTree,
};

use crate::options::ConsoleOptions;

/// `NBTUtil.Ops.ConsoleOperation` (abstract).
pub trait ConsoleOperation {
    /// `OptionsValid(options)` — default true.
    fn options_valid(&self, _options: &ConsoleOptions) -> bool {
        true
    }

    /// `CanProcess(dataNode)`.
    fn can_process(&self, tree: &NodeTree, i: usize) -> bool;

    /// `Process(dataNode, options)`.
    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool;
}

// ---------------------------------------------------------------------------
// PrintOperation
// ---------------------------------------------------------------------------

pub struct PrintOperation;

impl ConsoleOperation for PrintOperation {
    fn can_process(&self, _tree: &NodeTree, _i: usize) -> bool {
        true
    }

    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool {
        // `TypePrinter.Print(node)` + (IsContainerType → hijos `" | "`).
        // `print_operation` ya termina en `\n` (C# Console.WriteLine por línea).
        print!("{}", text::print_operation(tree, i, options.show_types));
        true
    }
}

// ---------------------------------------------------------------------------
// PrintTreeOperation
// ---------------------------------------------------------------------------

pub struct PrintTreeOperation;

impl ConsoleOperation for PrintTreeOperation {
    fn can_process(&self, _tree: &NodeTree, _i: usize) -> bool {
        true
    }

    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool {
        // PrintSubTree recursivo (Expand por nivel) = text::print_tree.
        // `print_tree` ya termina en `\n`.
        print!("{}", text::print_tree(tree, i, options.show_types));
        true
    }
}

// ---------------------------------------------------------------------------
// JsonOperation
// ---------------------------------------------------------------------------

pub struct JsonOperation;

impl ConsoleOperation for JsonOperation {
    fn can_process(&self, tree: &NodeTree, i: usize) -> bool {
        // `dataNode is NbtFileDataNode || dataNode is TagDataNode`
        let kind = tree.kind(i);
        kind == DataNodeKind::NbtFile || kind.is_tag_type()
    }

    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool {
        if options.values.is_empty() {
            return false;
        }
        let json_path = &options.values[0];

        // C#: `if (is TagDataNode) WriteNbtTag(tagNode.Tag)` →
        // `else if (is NbtFileDataNode) { Expand + root compound }` →
        // **ni lo uno ni lo otro (Directory/RegionFile/RegionChunk/...) →
        // ninguna rama**: `File.OpenWrite` crea el fichero vacío y Process
        // devuelve true (`: OK` pese a CanProcess false).
        let kind = tree.kind(i);
        let content = if kind.is_tag_type() {
            // `TagDataNode` → WriteNbtTag(tagNode.Tag); WriteNbtTag(null)
            // → no escribe nada (pero Process devuelve true).
            match tree.tag_of(i) {
                Some(tag) => nbt_core::tags::json::serialize(&tag),
                None => String::new(),
            }
        } else if kind == DataNodeKind::NbtFile {
            // `NbtFileDataNode` → Expand + root compound de los hijos
            // TagDataNode (NodeName → Tag) = tree::json_operation.
            tree.json_operation(i)
        } else {
            String::new()
        };

        // `File.OpenWrite` = OpenOrCreate + Write **sin truncate** (sobrescribe
        // desde el inicio; si el contenido nuevo es más corto, el resto del
        // fichero viejo sobrevive — fiel). `StreamWriter(stream)` = UTF8 sin
        // BOM; `Write` no traduce newlines (el CRLF lo aporta el serializer).
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(json_path)
            .unwrap_or_else(|e| panic!("File.OpenWrite({json_path}): {e}"));
        file.write_all(content.as_bytes())
            .unwrap_or_else(|e| panic!("StreamWriter.Write({json_path}): {e}"));

        true
    }
}

// ---------------------------------------------------------------------------
// EditOperation (--setvalue)
// ---------------------------------------------------------------------------

pub struct EditOperation;

impl ConsoleOperation for EditOperation {
    fn options_valid(&self, options: &ConsoleOptions) -> bool {
        !options.values.is_empty()
    }

    fn can_process(&self, tree: &NodeTree, i: usize) -> bool {
        let kind = tree.kind(i);
        // `!(dataNode is TagDataNode) || !dataNode.CanEditNode`
        if !kind.is_tag_type() || !tree.get(i).caps.contains(NodeCapabilities::EDIT) {
            return false;
        }
        // Shipped 2.8.0 (CIL 0x0600008c): `isinst` 0x5a/0x5b/0x5c =
        // ByteArray/IntArray/ShortArray — **3 exclusiones**; el TypeRef de
        // TagLongArrayDataNode no existe (ver analysis/dumps/nbtutil-typeref-table.md)
        // → LongArray NO se excluye (a diferencia del fuente master).
        !matches!(
            kind,
            DataNodeKind::ByteArray | DataNodeKind::IntArray | DataNodeKind::ShortArray
        )
    }

    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool {
        let value = &options.values[0];

        // `TagDataNode tagDataNode = dataNode as TagDataNode;` — sin
        // null-check → NRE unhandled en no-tags (fichero/directorio/chunk):
        // stdout queda en `ERROR (invalid command)`, wine exit 1.
        if !tree.kind(i).is_tag_type() {
            panic!(
                "NullReferenceException: EditOperation.Process — \
                 `dataNode as TagDataNode` es null (el target no es TagDataNode)"
            );
        }

        match parse_value(tree.kind(i), value) {
            Some(tag) => tree.set_scalar_value(i, tag).unwrap_or(false),
            // Parse base (TagDataNode.Parse) → false: arrays y contenedores.
            None => false,
        }
    }
}

// `parse_value` vive en `nbt_core::tree::node` (lo comparte el desktop).

// ---------------------------------------------------------------------------
// SetListOperation (--setlist)
// ---------------------------------------------------------------------------

pub struct SetListOperation;

impl ConsoleOperation for SetListOperation {
    fn can_process(&self, tree: &NodeTree, i: usize) -> bool {
        tree.kind(i) == DataNodeKind::List
    }

    fn process(&self, tree: &mut NodeTree, i: usize, options: &ConsoleOptions) -> bool {
        // `TagListDataNode listNode = dataNode as TagListDataNode;` — sin
        // null-check → NRE unhandled en no-listas.
        if tree.kind(i) != DataNodeKind::List {
            panic!(
                "NullReferenceException: SetListOperation.Process — \
                 `dataNode as TagListDataNode` es null (el target no es TagListDataNode)"
            );
        }

        // `listNode.Clear()`: TagCount==0 → no-op; si no → Nodes.Clear +
        // Tag.Clear (items; el ValueType almacenado NO se resetea) +
        // IsDataModified = true.
        if tree.tag_count(i) > 0 {
            tree.clear_children(i);
            if let NodeData::List { tag } = &mut tree.get_mut(i).data {
                tag.items_mut().clear();
            }
            tree.mark_data_modified(i);
        }

        for value in &options.values {
            // `DefaultTag(listNode.Tag.ValueType)` — tipo almacenado. Tras
            // load nunca es TagEnd (Substrate ReadList convierte TagEnd →
            // TagByte), pero se porta fiel.
            let vt = list_value_type(tree, i);
            let default = TagNode::default_for(vt);
            let tag = match parse_value(DataNodeKind::from_tag(&default), value) {
                Some(tag) => tag,
                None => return false,
            };
            if !append_tag(tree, i, tag) {
                return false;
            }
        }

        true
    }
}

fn list_value_type(tree: &NodeTree, i: usize) -> TagType {
    match &tree.get(i).data {
        NodeData::List { tag } => tag.value_type(),
        _ => TagType::TagEnd,
    }
}

/// `TagListDataNode.AppendTag(tag)` (NBTModel):
/// - `CanCreateTag(type)`: `Count > 0` → `ValueType == type`; `Count == 0`
///   → `IsDefined(type) && type != TAG_END`.
/// - `_container.InsertTag(tag, TagCount)` — **su `false` se ignora**
///   (AppendTag devuelve true aunque InsertTag rechace por tipo: el cuirk
///   `ValueType == TagEnd` es inalcanzable tras load, pero se porta fiel).
/// - `IsDataModified = true`; si `IsExpanded` → `Nodes.Add(CreateFromTag)`.
fn append_tag(tree: &mut NodeTree, i: usize, tag: TagNode) -> bool {
    let count = tree.tag_count(i);
    let vt = list_value_type(tree, i);
    let tt = tag.tag_type();

    let can_create = if count > 0 {
        vt == tt
    } else {
        tt != TagType::TagEnd && TagType::is_defined(tt as u8)
    };
    if !can_create {
        return false;
    }

    if vt == tt {
        // InsertTag ✓ → add_tag: items.push (estricto, coincide) + child si
        // expandido + IsDataModified + recalc.
        tree.add_tag(i, String::new(), tag).is_ok()
    } else {
        // Cuirk TagEnd: InsertTag rechaza (ignored) pero AppendTag → true;
        // el child se añade igualmente si está expandido (fiel al C#).
        if tree.get(i).is_expanded {
            let kind = DataNodeKind::from_tag(&tag);
            let data = NodeData::Scalar { tag: tag.clone() };
            let mut node = DataNode::new(kind, data);
            node.tag_name = Some(String::new());
            let idx = tree.push(node);
            tree.add_child(i, idx);
        }
        tree.mark_data_modified(i);
        true
    }
}