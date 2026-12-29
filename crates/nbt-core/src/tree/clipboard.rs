//! Port de `NBTModel.Interop.NbtClipboardData` + `NbtClipboardController` —
//! el portapapeles NBT (copy/cut/paste de tags).
//!
//! `SerializeNode(tag)`: compound `{"root": tag}` → `NbtTree.WriteTo` → bytes
//! NBT. `DeserializeNode(bytes)`: lee el árbol → `root["root"]`.
//!
//! En C# el controller es un estático con un `INbtClipboardController`
//! inyectado por la GUI (clipboard del SO). Aquí el store es en memoria
//! ([`ClipboardStore`]); la GUI Tauri puede mantener el suyo y sincronizar.

use std::io::Cursor;

use crate::error::{NbtError, Result};
use crate::tags::io::NbtTree;
use crate::tags::node::{TagNode, TagNodeCompound};

/// Port de `NbtClipboardData`: nombre + tag serializado.
#[derive(Debug, Clone)]
pub struct NbtClipboard {
    name: String,
    tag: TagNode,
}

impl NbtClipboard {
    pub fn new(name: impl Into<String>, tag: TagNode) -> Self {
        Self { name: name.into(), tag }
    }

    /// `NbtClipboardData.Name`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `NbtClipboardData.Node`.
    pub fn tag(&self) -> &TagNode {
        &self.tag
    }

    pub fn into_tag(self) -> TagNode {
        self.tag
    }

    /// `NbtClipboardData.SerializeNode(node)` — `{"root": node}` → bytes NBT.
    pub fn serialize(tag: &TagNode) -> Result<Vec<u8>> {
        let mut root = TagNodeCompound::new();
        root.add("root", tag.clone()).map_err(NbtError::msg)?;
        let tree = NbtTree::with_root(root, "");
        let mut buf = Vec::new();
        tree.write_to(&mut buf)?;
        Ok(buf)
    }

    /// `NbtClipboardData.DeserializeNode(data)` — bytes → `root["root"]`.
    pub fn deserialize(data: &[u8]) -> Result<Option<TagNode>> {
        let tree = NbtTree::read_from(&mut Cursor::new(data))?;
        match tree.root() {
            Some(root) if root.contains_key("root") => Ok(root.get("root").cloned()),
            _ => Ok(None),
        }
    }
}

/// Port de `NbtClipboardController` (store en memoria).
#[derive(Debug, Clone, Default)]
pub struct ClipboardStore {
    data: Option<NbtClipboard>,
}

impl ClipboardStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// `NbtClipboardController.ContainsData`.
    pub fn contains_data(&self) -> bool {
        self.data.is_some()
    }

    /// `NbtClipboardController.CopyToClipboard(data)`.
    pub fn copy_to_clipboard(&mut self, data: NbtClipboard) {
        self.data = Some(data);
    }

    /// `NbtClipboardController.CopyFromClipboard()`.
    pub fn copy_from_clipboard(&self) -> Option<NbtClipboard> {
        self.data.clone()
    }

    /// Extrae el contenido (deja el store vacío).
    pub fn take(&mut self) -> Option<NbtClipboard> {
        self.data.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::node::TagNodeCompound;

    #[test]
    fn serialize_deserialize_round_trip() {
        let mut c = TagNodeCompound::new();
        c.insert("x", TagNode::Int(42));
        c.insert("s", TagNode::Str(
            crate::tags::node::TagNodeString::new("hola"),
        ));
        let tag = TagNode::Compound(c);

        let bytes = NbtClipboard::serialize(&tag).unwrap();
        let back = NbtClipboard::deserialize(&bytes).unwrap().unwrap();
        assert_eq!(back.tag_type(), TagNode::Compound(TagNodeCompound::new()).tag_type());
        let back_c = back.as_compound().unwrap();
        assert_eq!(back_c.get("x").unwrap().as_int(), Some(42));
        assert_eq!(
            back_c.get("s").unwrap().as_str().unwrap().data(),
            "hola"
        );
    }

    #[test]
    fn clipboard_store() {
        let mut store = ClipboardStore::new();
        assert!(!store.contains_data());
        store.copy_to_clipboard(NbtClipboard::new("tag", TagNode::Byte(1)));
        assert!(store.contains_data());
        let clip = store.copy_from_clipboard().unwrap();
        assert_eq!(clip.name(), "tag");
        assert_eq!(clip.tag().as_byte(), Some(1));
    }
}