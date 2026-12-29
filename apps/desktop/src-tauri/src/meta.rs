//! `NodeMeta` — la proyección serializable de un [`DataNode`] hacia el
//! frontend, + el mapa de iconos (ImageList del MainForm).

use nbt_core::tree::{DataNodeKind, NodeData, NodeTree};
use serde::Serialize;

/// Proyección de un nodo del árbol para la UI.
///
/// `rename_all = "camelCase"`: Tauri v2 convierte los **argumentos** de los
/// comandos (JS camelCase → Rust snake_case) pero **no** las respuestas —
/// el frontend (`web/src/lib/types.ts`) consume `tagType`/`childCount`/
/// `hasChildren`/`createMask`, así que la serialización debe producirlos
/// directamente (test de regresión: `tests::node_meta_serializes_camel_case`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeMeta {
    /// Índice en la arena (id estable mientras el árbol viva).
    pub id: usize,
    /// Kind del nodo (`NbtFile`, `Compound`, `Byte`, …).
    pub kind: String,
    /// `TagType` numérico si es nodo de tag (seniority de ordenación).
    pub tag_type: Option<u8>,
    /// `NodeName` (None en hijos de lista → se indexa).
    pub name: Option<String>,
    /// `NodeDisplay` (texto completo de la fila).
    pub display: String,
    /// `NodePath` (`/name/.../name`).
    pub path: String,
    /// `NodePathName` (nombre del fichero / nombre del tag / índice en lista).
    /// Lo usa el breadcrumb del ExplorerBar (FindReplace).
    pub path_name: String,
    /// Padre (None en raíz).
    pub parent: Option<usize>,
    /// Índice entre hermanos.
    pub index: usize,
    /// Profundidad (raíz = 0).
    pub depth: usize,
    /// `TagCount` (hijos lógicos; 0 en escalares). **No** es el conteo de
    /// hijos del árbol UI: Directory/RegionFile devuelven 0 (se enumeran al
    /// expandir) — el gate de twisties/ContextMenu es [`has_children`].
    pub child_count: usize,
    /// Gate de twisties (`+`/`−`) e ítems Expand/Collapse del menú contextual:
    /// port del gate upstream `HasUnexpandedChildren || Nodes.Count > 0`
    /// (`NodeTreeController.CreateUnexpandedNode`:798) — ver
    /// [`has_children_of`].
    pub has_children: bool,
    /// `IsExpanded`.
    pub expanded: bool,
    /// `IsModified` (data || child).
    pub modified: bool,
    /// Caps (bits de [`NodeCapabilities`]).
    pub caps: u32,
    /// Port de `CanCreateTag(type)` (método virtual, **no** flag de caps):
    /// bit N = `TagType` N creatable en este nodo (gate de los botones
    /// Add Tag ×12 del toolbar).
    pub create_mask: u16,
    /// Índice de icono (ImageList 0-18).
    pub icon: u8,
}

/// `CanCreateTag(type)` — gate dinámico de Add Tag:
/// - Compound/Root: cualquier tipo ≠ END.
/// - List: vacía → cualquier tipo ≠ END; no vacía → solo su `ValueType`.
/// - NbtFile/Schematic: árbol cargado (nodo expandido) → cualquier tipo ≠ END.
/// - RegionChunk: `DataNode.CanCreateTag` base = **false** (2.8.0 no lo
///   sobreescribe, a pesar de tener el flag CreateTag en Capabilities).
/// - Escalares/directorios/regiones: false.
fn create_mask_of(tree: &NodeTree, i: usize) -> u16 {
    /// bits 1..=13 (TagType max = ShortArray 13), sin END (bit 0).
    const ALL_BUT_END: u16 = 0x3FFE;
    match &tree.get(i).data {
        NodeData::Container { .. } | NodeData::Root { .. } => ALL_BUT_END,
        NodeData::List { tag } => {
            if tag.is_empty() {
                ALL_BUT_END
            } else {
                1u16 << (tag.value_type() as u16)
            }
        }
        NodeData::NbtFile { tree: Some(_), .. } | NodeData::Schematic { tree: Some(_), .. } => {
            ALL_BUT_END
        }
        _ => 0,
    }
}

/// TagType numérico de un nodo (si `is_tag_type`).
fn tag_type_of(tree: &NodeTree, i: usize) -> Option<u8> {
    if !tree.kind(i).is_tag_type() {
        return None;
    }
    tree.tag_of(i).map(|t| t.tag_type() as u8)
}

/// Profundidad (cuenta parents).
fn depth_of(tree: &NodeTree, i: usize) -> usize {
    let mut d = 0;
    let mut cur = i;
    while let Some(p) = tree.get(cur).parent {
        d += 1;
        cur = p;
    }
    d
}

/// Índice entre hermanos.
fn index_of(tree: &NodeTree, i: usize) -> usize {
    tree.get(i)
        .parent
        .and_then(|p| tree.children(p).iter().position(|c| *c == i))
        .unwrap_or(0)
}

/// Icono (ImageList) de un nodo — port del registro **efectivo** de 2.8.0:
/// `NodeTreeController.InitializeIconRegistry` (19 tipos; el de `MainForm` es
/// código muerto — `CreateUnexpandedNode` no se llama). Verificado en el CIL
/// shipped (`analysis/dumps/nbtexplorer-members.json`, token 0x0600024a).
///
/// Divergencias corregidas en 3e vs el port 3a:
/// - `Schematic` → **15** (`DefaultIcon`): `SchematicDataNode` **no está
///   registrado** en NodeTreeController (el slot 13 `map.png` del ImageList
///   queda muerto upstream).
/// - `Root` → 18: registrado (`RootDataNode`), pero el root sintético nunca
///   se renderiza (excluido de `app.visible`) y el ImageList shipped sólo
///   tiene keys 0-17 (`SetKeyName` del Designer) — irrelevante en la práctica.
pub fn icon_of(tree: &NodeTree, i: usize) -> u8 {
    match tree.kind(i) {
        DataNodeKind::Byte => 0,
        DataNodeKind::Short => 1,
        DataNodeKind::Int => 2,
        DataNodeKind::Long => 3,
        DataNodeKind::Float => 4,
        DataNodeKind::Double => 5,
        DataNodeKind::ByteArray => 6,
        DataNodeKind::Str => 7,
        DataNodeKind::List => 8,
        DataNodeKind::Compound => 9,
        DataNodeKind::Directory => 10,
        DataNodeKind::RegionFile => 11,
        DataNodeKind::CubicRegion => 11,
        DataNodeKind::NbtFile => 12,
        // DefaultIcon (15): SchematicDataNode sin registrar en 2.8.0.
        DataNodeKind::Schematic => 15,
        DataNodeKind::IntArray => 14,
        DataNodeKind::RegionChunk => 9,
        DataNodeKind::Root => 18,
        DataNodeKind::ShortArray => 16,
        DataNodeKind::LongArray => 17,
    }
}

/// Gate de twisties/contexto — port de `HasUnexpandedChildren ||
/// TreeNode.Nodes.Count > 0` (`NodeTreeController.CreateUnexpandedNode`:798,
/// que añade un placeholder cuando el gate es true; WinForms dibuja el
/// twisty `+`/`−` solo si hay hijos):
///
/// - **Contenedores de tag** (Compound/List/Root): `HasUnexpandedChildren =
///   !IsExpanded && TagCount > 0` (`TagDataNode.cs`:68) → un compound/lista
///   **vacíos NO muestran `+`** (ni `−` al expandir sin hijos).
/// - **Ficheros/directorios/regiones/chunks**: `HasUnexpandedChildren =
///   !IsExpanded` (DirectoryDataNode.cs:48, NbtFileDataNode.cs:94,
///   RegionFileDataNode.cs:57, CubicRegionDataNode.cs:40,
///   RegionChunkDataNode.cs:50) → `+` siempre colapsados (aunque estén
///   vacíos), como upstream.
/// - **Expandido**: hijos reales en la arena (`remove_child` poda los
///   muertos; `release` al colapsar).
fn has_children_of(tree: &NodeTree, i: usize) -> bool {
    let node = tree.get(i);
    if node.is_expanded {
        return !tree.children(i).is_empty();
    }
    match tree.kind(i) {
        DataNodeKind::Compound | DataNodeKind::List | DataNodeKind::Root => tree.tag_count(i) > 0,
        DataNodeKind::NbtFile
        | DataNodeKind::Schematic
        | DataNodeKind::Directory
        | DataNodeKind::RegionFile
        | DataNodeKind::CubicRegion
        | DataNodeKind::RegionChunk => true,
        _ => false,
    }
}

/// Proyecta un nodo a [`NodeMeta`].
pub fn meta_of(tree: &NodeTree, i: usize) -> NodeMeta {
    let node = tree.get(i);
    let kind = tree.kind(i);
    NodeMeta {
        id: i,
        kind: format!("{kind:?}"),
        tag_type: tag_type_of(tree, i),
        name: tree.node_name(i),
        display: tree.node_display(i),
        path: tree.node_path(i),
        path_name: tree.node_path_name(i),
        parent: node.parent,
        index: index_of(tree, i),
        depth: depth_of(tree, i),
        child_count: tree.tag_count(i),
        has_children: has_children_of(tree, i),
        expanded: node.is_expanded,
        modified: node.is_modified(),
        caps: node.caps.bits(),
        create_mask: create_mask_of(tree, i),
        icon: icon_of(tree, i),
    }
}

/// Proyecta una lista de nodos.
pub fn metas_of(tree: &NodeTree, ids: &[usize]) -> Vec<NodeMeta> {
    ids.iter().map(|&i| meta_of(tree, i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nbt_core::tags::node::TagNodeCompound;
    use nbt_core::tree::node::DataNode;

    /// El frontend (`web/src/lib/types.ts`) consume camelCase (`tagType`,
    /// `childCount`, `hasChildren`, `createMask`). Tauri v2 convierte
    /// **argumentos** camelCase→snake_case pero **NO** las respuestas
    /// (`respond` es serde puro: `tauri-2.13.1/src/ipc/command.rs`
    /// `ResultTag::block` → `resolver.respond`) — el struct necesita
    /// `rename_all = "camelCase"`. Test de regresión del wire format
    /// (bug latente 3a/3b: los 4 campos multi-palabra llegaban snake_case).
    #[test]
    fn node_meta_serializes_camel_case() {
        let m = NodeMeta {
            id: 0,
            kind: "Compound".into(),
            tag_type: Some(10),
            name: Some("x".into()),
            display: String::new(),
            path: String::new(),
            path_name: String::new(),
            parent: None,
            index: 0,
            depth: 0,
            child_count: 3,
            has_children: true,
            expanded: false,
            modified: false,
            caps: 0,
            create_mask: 0x3ffe,
            icon: 9,
        };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["tagType"], serde_json::json!(10));
        assert_eq!(v["childCount"], serde_json::json!(3));
        assert_eq!(v["hasChildren"], serde_json::json!(true));
        assert_eq!(v["createMask"], serde_json::json!(0x3ffe));
        assert_eq!(v["pathName"], serde_json::json!(""));
        // palabras sueltas sin cambios
        assert_eq!(v["icon"], serde_json::json!(9));
        assert_eq!(v["kind"], serde_json::json!("Compound"));
        // el snake_case no debe colarse en el wire
        assert!(v.get("tag_type").is_none());
        assert!(v.get("child_count").is_none());
        assert!(v.get("has_children").is_none());
        assert!(v.get("create_mask").is_none());
    }

    /// Regresión 3e: `Schematic` → **15** (`DefaultIcon`), no 13. El registro
    /// efectivo de 2.8.0 (`NodeTreeController.InitializeIconRegistry`, CIL
    /// shipped token 0x0600024a) **no** registra `SchematicDataNode`; el slot
    /// 13 (`map.png`) del ImageList queda muerto upstream.
    #[test]
    fn schematic_uses_default_icon() {
        let mut t = NodeTree::new(DataNode::new(
            DataNodeKind::Root,
            NodeData::Root {
                name: String::new(),
                display: String::new(),
                tag: TagNodeCompound::new(),
            },
        ));
        let root = t.root();
        let sch = t.push(DataNode::new(
            DataNodeKind::Schematic,
            NodeData::Schematic {
                path: "/tmp/x.schematic".into(),
                tree: None,
            },
        ));
        t.add_child(root, sch);
        assert_eq!(icon_of(&t, sch), 15);
    }

    /// Regresión 5a — gate de twisties/contexto: upstream
    /// `HasUnexpandedChildren || Nodes.Count > 0`
    /// (`NodeTreeController.CreateUnexpandedNode`:798). Contenedores de tag:
    /// `!IsExpanded && TagCount > 0` (`TagDataNode.cs`:68 — un compound/lista
    /// **vacío no muestra `+`**); ficheros/directorios/regiones/chunks:
    /// `!IsExpanded` (siempre `+` colapsados); expandido: hijos reales en la
    /// arena (`Nodes.Count > 0`).
    #[test]
    fn has_children_gate_matches_upstream() {
        use nbt_core::tags::{TagNode, TagNodeList, TagType};

        let mut t = NodeTree::new(DataNode::new(
            DataNodeKind::Root,
            NodeData::Root {
                name: String::new(),
                display: String::new(),
                tag: TagNodeCompound::new(),
            },
        ));
        let root = t.root();

        // Compound vacío colapsado → sin `+` (TagCount == 0).
        let c_empty = t.push(DataNode::new(
            DataNodeKind::Compound,
            NodeData::Container {
                tag: TagNodeCompound::new(),
            },
        ));
        t.add_child(root, c_empty);
        assert!(!has_children_of(&t, c_empty), "compound vacío no trae +");

        // Lista vacía colapsada → sin `+`.
        let l_empty = t.push(DataNode::new(
            DataNodeKind::List,
            NodeData::List {
                tag: TagNodeList::new(TagType::TagInt),
            },
        ));
        t.add_child(root, l_empty);
        assert!(!has_children_of(&t, l_empty), "lista vacía no trae +");

        // Compound con 1 entrada colapsado → `+`.
        let mut tag = TagNodeCompound::new();
        tag.insert("x", TagNode::Byte(1));
        let c_full = t.push(DataNode::new(DataNodeKind::Compound, NodeData::Container { tag }));
        t.add_child(root, c_full);
        assert!(has_children_of(&t, c_full), "compound con entradas trae +");

        // Directorio colapsado → `+` siempre (HasUnexpandedChildren = !IsExpanded).
        let dir = t.push(DataNode::new(
            DataNodeKind::Directory,
            NodeData::Directory {
                path: "/tmp/x".into(),
            },
        ));
        t.add_child(root, dir);
        assert!(has_children_of(&t, dir), "directorio colapsado trae +");

        // Fichero colapsado → `+` siempre.
        let file = t.push(DataNode::new(
            DataNodeKind::NbtFile,
            NodeData::NbtFile {
                path: "/tmp/x.dat".into(),
                compression: nbt_core::sources::nbt_file::CompressionType::None,
                tree: None,
            },
        ));
        t.add_child(root, file);
        assert!(has_children_of(&t, file), "fichero colapsado trae +");

        // Expandido CON hijos en la arena → gate true (`−`).
        let kid = t.push(DataNode::new(
            DataNodeKind::Int,
            NodeData::Scalar {
                tag: TagNode::Int(7),
            },
        ));
        t.get_mut(c_full).is_expanded = true;
        t.add_child(c_full, kid);
        assert!(has_children_of(&t, c_full), "expandido con hijos");

        // Expandido SIN hijos (compound/dir vacíos) → gate false (sin `−`).
        t.get_mut(c_empty).is_expanded = true;
        assert!(!has_children_of(&t, c_empty), "expandido vacío sin −");
        t.get_mut(dir).is_expanded = true;
        assert!(!has_children_of(&t, dir), "directorio expandido vacío sin −");

        // Escalar → false.
        assert!(!has_children_of(&t, kid), "escalar sin twisty");
    }
}