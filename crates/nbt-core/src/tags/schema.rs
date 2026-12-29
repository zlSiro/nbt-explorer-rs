//! Port de `Substrate.Nbt.SchemaNode*` + `SchemaOptions` — definición de qué
//! valores son válidos para un nodo NBT dado (usado por [`super::verifier::NbtVerifier`]
//! y `Substrate.ImportExport.Schematic`).

use super::node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
use super::tag_type::TagType;

/// `[Flags] SchemaOptions` — OPTIONAL = 0x1, CREATE_ON_MISSING = 0x2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SchemaOptions(u8);

impl SchemaOptions {
    pub const NONE: Self = Self(0);
    pub const OPTIONAL: Self = Self(0x1);
    pub const CREATE_ON_MISSING: Self = Self(0x2);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl std::ops::BitOr for SchemaOptions {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitAnd for SchemaOptions {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

/// Port de `SchemaNodeScaler` — un escalar de un tipo concreto.
#[derive(Debug, Clone)]
pub struct SchemaNodeScaler {
    name: String,
    options: SchemaOptions,
    tag_type: TagType,
}

impl SchemaNodeScaler {
    pub fn new(name: impl Into<String>, tag_type: TagType) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, tag_type }
    }

    pub fn with_options(name: impl Into<String>, tag_type: TagType, options: SchemaOptions) -> Self {
        Self { name: name.into(), options, tag_type }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn options(&self) -> SchemaOptions {
        self.options
    }

    pub fn tag_type(&self) -> TagType {
        self.tag_type
    }

    /// `BuildDefaultTree()` — TagNodeString/Byte/…/Double por defecto.
    pub fn build_default_tree(&self) -> TagNode {
        TagNode::default_for(self.tag_type)
    }
}

/// Port de `SchemaNodeString` — string con valor/longitud esperados.
#[derive(Debug, Clone)]
pub struct SchemaNodeString {
    name: String,
    options: SchemaOptions,
    value: Option<String>,
    length: i32,
}

impl SchemaNodeString {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, value: None, length: 0 }
    }

    /// `SchemaNodeString(name, value)` — valor esperado exacto.
    pub fn with_value(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, value: Some(value.into()), length: 0 }
    }

    /// `SchemaNodeString(name, length)` — longitud máxima (UTF-16).
    pub fn with_length(name: impl Into<String>, length: i32) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, value: None, length }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn options(&self) -> SchemaOptions {
        self.options
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    pub fn length(&self) -> i32 {
        self.length
    }

    pub fn has_max_length(&self) -> bool {
        self.length > 0
    }

    pub fn build_default_tree(&self) -> TagNode {
        TagNode::Str(TagNodeString::new(self.value.clone().unwrap_or_default()))
    }
}

macro_rules! array_schema {
    ($name:ident, $variant:ident, $ctor:ident, $default:expr) => {
        /// Port de `SchemaNode$variant` — array con longitud esperada opcional.
        #[derive(Debug, Clone)]
        pub struct $name {
            name: String,
            options: SchemaOptions,
            length: i32,
        }

        impl $name {
            pub fn new(name: impl Into<String>) -> Self {
                Self { name: name.into(), options: SchemaOptions::NONE, length: 0 }
            }

            pub fn with_length(name: impl Into<String>, length: i32) -> Self {
                Self { name: name.into(), options: SchemaOptions::NONE, length }
            }

            pub fn with_options(name: impl Into<String>, options: SchemaOptions) -> Self {
                Self { name: name.into(), options, length: 0 }
            }

            pub fn with_length_and_options(name: impl Into<String>, length: i32, options: SchemaOptions) -> Self {
                Self { name: name.into(), options, length }
            }

            pub fn name(&self) -> &str {
                &self.name
            }

            pub fn options(&self) -> SchemaOptions {
                self.options
            }

            pub fn length(&self) -> i32 {
                self.length
            }

            pub fn has_expected_length(&self) -> bool {
                self.length > 0
            }

            pub fn build_default_tree(&self) -> TagNode {
                $default(self.length)
            }
        }
    };
}

array_schema!(SchemaNodeArray, Array, new, |len: i32| TagNode::ByteArray(vec![0u8; len.max(0) as usize]));
array_schema!(SchemaNodeIntArray, IntArray, new, |len: i32| TagNode::IntArray(vec![0i32; len.max(0) as usize]));
array_schema!(SchemaNodeLongArray, LongArray, new, |len: i32| TagNode::LongArray(vec![0i64; len.max(0) as usize]));
array_schema!(
    SchemaNodeShortArray,
    ShortArray,
    new,
    |len: i32| TagNode::ShortArray(vec![0i16; len.max(0) as usize])
);

/// Port de `SchemaNodeList` — lista de un tipo, con subesquema opcional.
#[derive(Debug, Clone)]
pub struct SchemaNodeList {
    name: String,
    options: SchemaOptions,
    tag_type: TagType,
    length: i32,
    subschema: Option<Box<SchemaNode>>,
}

impl SchemaNodeList {
    pub fn new(name: impl Into<String>, tag_type: TagType) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, tag_type, length: 0, subschema: None }
    }

    pub fn with_length(name: impl Into<String>, tag_type: TagType, length: i32) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, tag_type, length, subschema: None }
    }

    pub fn with_subschema(name: impl Into<String>, tag_type: TagType, subschema: SchemaNode) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, tag_type, length: 0, subschema: Some(Box::new(subschema)) }
    }

    pub fn with_subschema_and_length(
        name: impl Into<String>,
        tag_type: TagType,
        length: i32,
        subschema: SchemaNode,
    ) -> Self {
        Self {
            name: name.into(),
            options: SchemaOptions::NONE,
            tag_type,
            length,
            subschema: Some(Box::new(subschema)),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn options(&self) -> SchemaOptions {
        self.options
    }

    pub fn tag_type(&self) -> TagType {
        self.tag_type
    }

    pub fn length(&self) -> i32 {
        self.length
    }

    pub fn has_expected_length(&self) -> bool {
        self.length > 0
    }

    pub fn subschema(&self) -> Option<&SchemaNode> {
        self.subschema.as_deref()
    }

    pub fn build_default_tree(&self) -> TagNode {
        if self.length == 0 {
            return TagNode::List(TagNodeList::new(self.tag_type));
        }

        let mut list = TagNodeList::new(self.tag_type);
        for _ in 0..self.length {
            if let Some(sub) = &self.subschema {
                let _ = list.add(sub.build_default_tree());
            }
        }
        TagNode::List(list)
    }
}

/// Port de `SchemaNodeCompound` — colección ordenada de subnodos.
#[derive(Debug, Clone, Default)]
pub struct SchemaNodeCompound {
    name: String,
    options: SchemaOptions,
    subnodes: Vec<SchemaNode>,
}

impl SchemaNodeCompound {
    pub fn new() -> Self {
        Self { name: String::new(), options: SchemaOptions::NONE, subnodes: Vec::new() }
    }

    pub fn with_name(name: impl Into<String>) -> Self {
        Self { name: name.into(), options: SchemaOptions::NONE, subnodes: Vec::new() }
    }

    pub fn with_options(options: SchemaOptions) -> Self {
        Self { name: String::new(), options, subnodes: Vec::new() }
    }

    /// `SchemaNodeCompound(name, subschema)` — copia los subnodos del subesquema
    /// si es un compound (si no, queda vacío).
    pub fn from_subschema(name: impl Into<String>, subschema: &SchemaNode) -> Self {
        let mut subnodes = Vec::new();
        if let SchemaNode::Compound(c) = subschema {
            subnodes.extend(c.subnodes.iter().cloned());
        }
        Self { name: name.into(), options: SchemaOptions::NONE, subnodes }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn options(&self) -> SchemaOptions {
        self.options
    }

    pub fn count(&self) -> usize {
        self.subnodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.subnodes.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, SchemaNode> {
        self.subnodes.iter()
    }

    pub fn add(&mut self, node: SchemaNode) {
        self.subnodes.push(node);
    }

    pub fn clear(&mut self) {
        self.subnodes.clear();
    }

    /// `MergeInto(tree)` — añade los subnodos cuyo nombre aún no existe en `tree`.
    pub fn merge_into(&self, tree: &mut SchemaNodeCompound) {
        for node in &self.subnodes {
            let name = node.name();
            if tree.subnodes.iter().any(|n| n.name() == name) {
                continue;
            }
            tree.add(node.clone());
        }
    }

    /// `BuildDefaultTree()` — compound con los defaults de cada subnodo.
    pub fn build_default_tree(&self) -> TagNode {
        let mut compound = TagNodeCompound::new();
        for node in &self.subnodes {
            compound.insert(node.name().to_string(), node.build_default_tree());
        }
        TagNode::Compound(compound)
    }
}

/// Port de la clase base `SchemaNode` (enum en Rust).
#[derive(Debug, Clone)]
pub enum SchemaNode {
    Scaler(SchemaNodeScaler),
    Str(SchemaNodeString),
    Array(SchemaNodeArray),
    IntArray(SchemaNodeIntArray),
    LongArray(SchemaNodeLongArray),
    ShortArray(SchemaNodeShortArray),
    List(SchemaNodeList),
    Compound(SchemaNodeCompound),
}

impl SchemaNode {
    /// `SchemaNode.Name`.
    pub fn name(&self) -> &str {
        match self {
            SchemaNode::Scaler(n) => &n.name,
            SchemaNode::Str(n) => &n.name,
            SchemaNode::Array(n) => &n.name,
            SchemaNode::IntArray(n) => &n.name,
            SchemaNode::LongArray(n) => &n.name,
            SchemaNode::ShortArray(n) => &n.name,
            SchemaNode::List(n) => &n.name,
            SchemaNode::Compound(n) => &n.name,
        }
    }

    /// `SchemaNode.Options`.
    pub fn options(&self) -> SchemaOptions {
        match self {
            SchemaNode::Scaler(n) => n.options,
            SchemaNode::Str(n) => n.options,
            SchemaNode::Array(n) => n.options,
            SchemaNode::IntArray(n) => n.options,
            SchemaNode::LongArray(n) => n.options,
            SchemaNode::ShortArray(n) => n.options,
            SchemaNode::List(n) => n.options,
            SchemaNode::Compound(n) => n.options,
        }
    }

    /// `SchemaNode.BuildDefaultTree()`.
    pub fn build_default_tree(&self) -> TagNode {
        match self {
            SchemaNode::Scaler(n) => n.build_default_tree(),
            SchemaNode::Str(n) => n.build_default_tree(),
            SchemaNode::Array(n) => n.build_default_tree(),
            SchemaNode::IntArray(n) => n.build_default_tree(),
            SchemaNode::LongArray(n) => n.build_default_tree(),
            SchemaNode::ShortArray(n) => n.build_default_tree(),
            SchemaNode::List(n) => n.build_default_tree(),
            SchemaNode::Compound(n) => n.build_default_tree(),
        }
    }
}