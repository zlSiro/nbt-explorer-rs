//! Port de `Substrate.Nbt.NbtVerifier` — valida un árbol NBT contra un esquema.
//!
//! En C# los fallos se reportan vía **eventos estáticos** (`MissingTag`,
//! `InvalidTagType`, `InvalidTagValue`) con handlers que devuelven
//! `TagEventCode` (FAIL/PASS). Port: se captura la primera violación
//! (con su `TagEventArgs`) en un campo, y la GUI (Fase 2) puede registrarse
//! para ignorar nodos concretos.
//!
//! La validación **nunca** falla por longitud de lista (`TagNodeList.Length`
//! no se comprueba) — solo los escalares/arrays y los nombres de compound.

use std::cell::RefCell;

use super::node::TagNode;
use super::schema::{
    SchemaNode, SchemaNodeArray, SchemaNodeCompound, SchemaNodeIntArray, SchemaNodeList,
    SchemaNodeLongArray, SchemaNodeScaler, SchemaNodeShortArray, SchemaNodeString, SchemaOptions,
};
use super::tag_type::TagType;

/// `TagEventCode` — respuesta del handler a un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagEventCode {
    /// La verificación continúa.
    Default,
    /// Forzar fallo.
    Fail,
    /// Forzar paso.
    Pass,
}

/// `TagEventArgs` — qué tag disparó el evento.
#[derive(Debug, Clone)]
pub struct TagEventArgs {
    tag_name: String,
    parent: Option<TagNode>,
    tag: Option<TagNode>,
    schema: Option<SchemaNode>,
}

impl TagEventArgs {
    /// Constructor `TagEventArgs(tagName)` (MissingTag con solo nombre).
    pub fn new(tag_name: impl Into<String>) -> Self {
        Self { tag_name: tag_name.into(), parent: None, tag: None, schema: None }
    }

    /// Constructor `TagEventArgs(tagName, tag)`.
    pub fn with_tag(tag_name: impl Into<String>, tag: TagNode) -> Self {
        Self { tag_name: tag_name.into(), parent: None, tag: Some(tag), schema: None }
    }

    /// Constructor `TagEventArgs(schema, tag)`.
    pub fn from_schema(schema: &SchemaNode, tag: TagNode) -> Self {
        Self {
            tag_name: schema.name().to_string(),
            parent: None,
            tag: Some(tag),
            schema: Some(schema.clone()),
        }
    }

    /// `TagName` — nombre esperado.
    pub fn tag_name(&self) -> &str {
        &self.tag_name
    }

    /// `Parent` — compound padre (solo InvalidTagValue en listas/compounds).
    pub fn parent(&self) -> Option<&TagNode> {
        self.parent.as_ref()
    }

    /// `Tag` — el tag concreto que falló.
    pub fn tag(&self) -> Option<&TagNode> {
        self.tag.as_ref()
    }

    /// `Schema` — el subesquema que se esperaba.
    pub fn schema(&self) -> Option<&SchemaNode> {
        self.schema.as_ref()
    }
}

/// Handler de ignoración (como `VerifierLogger`): si devuelve `true` (PASS),
/// se continúa.
type IgnoreHandler = Box<dyn Fn(&TagEventArgs) -> bool>;

/// `NbtVerifier`.
pub struct NbtVerifier {
    root: TagNode,
    schema: SchemaNode,
    /// Primera violación (port de los eventos estáticos: MissingTag /
    /// InvalidTagType / InvalidTagValue).
    violation: RefCell<Option<TagEventArgs>>,
    /// Handlers de ignoración (como VerifierLogger): si devuelven PASS,
    /// se continúa.
    ignore_missing: Vec<IgnoreHandler>,
    ignore_type: Vec<IgnoreHandler>,
    ignore_value: Vec<IgnoreHandler>,
}

impl NbtVerifier {
    pub fn new(root: TagNode, schema: SchemaNode) -> Self {
        Self {
            root,
            schema,
            violation: RefCell::new(None),
            ignore_missing: Vec::new(),
            ignore_type: Vec::new(),
            ignore_value: Vec::new(),
        }
    }

    /// Handler para MissingTag (IgnoredNode/VerifierLogger style):
    /// `|e| e.tag_name() == "X"` → PASS.
    pub fn on_ignore_missing_tag(&mut self, f: impl Fn(&TagEventArgs) -> bool + 'static) {
        self.ignore_missing.push(Box::new(f));
    }

    pub fn on_ignore_invalid_tag_type(&mut self, f: impl Fn(&TagEventArgs) -> bool + 'static) {
        self.ignore_type.push(Box::new(f));
    }

    pub fn on_ignore_invalid_tag_value(&mut self, f: impl Fn(&TagEventArgs) -> bool + 'static) {
        self.ignore_value.push(Box::new(f));
    }

    /// `Verify()` — true si el árbol cumple el esquema.
    pub fn verify(&self) -> bool {
        self.verify_node(None, &self.root, &self.schema)
    }

    /// `Verify(parent, tag, schema)`.
    fn verify_node(&self, parent: Option<&TagNode>, tag: &TagNode, schema: &SchemaNode) -> bool {
        // C#: tag == null → OnMissingTag. En Rust no hay null; el análogo es
        // un TAG_END donde se esperaba valor → lo cubre el dispatch de tipo.
        match schema {
            SchemaNode::Scaler(s) => {
                self.verify_scaler(tag, s)
            }
            SchemaNode::Str(s) => self.verify_string(tag, s),
            SchemaNode::Array(s) => self.verify_array(tag, s),
            SchemaNode::IntArray(s) => self.verify_int_array(tag, s),
            SchemaNode::LongArray(s) => self.verify_long_array(tag, s),
            SchemaNode::ShortArray(s) => self.verify_short_array(tag, s),
            SchemaNode::List(s) => self.verify_list(parent, tag, s),
            SchemaNode::Compound(s) => self.verify_compound(parent, tag, s),
        }
    }

    /// `VerifyScaler`.
    fn verify_scaler(&self, tag: &TagNode, schema: &SchemaNodeScaler) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != schema.tag_type() {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Scaler(schema.clone())),
            });
        }
        true
    }

    /// `VerifyString`.
    fn verify_string(&self, tag: &TagNode, schema: &SchemaNodeString) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagString {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Str(schema.clone())),
            });
        }
        let value = tag.as_str().unwrap();
        if schema.has_max_length() && value.length() > schema.length() as usize {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Str(schema.clone())),
            });
        }
        if let Some(expected) = schema.value() {
            if value.data() != expected {
                return self.on_invalid_tag_value(TagEventArgs {
                    tag_name: name,
                    parent: None,
                    tag: Some(tag.clone()),
                    schema: Some(SchemaNode::Str(schema.clone())),
                });
            }
        }
        true
    }

    /// `VerifyArray` (byte) y compañía.
    fn verify_array(&self, tag: &TagNode, schema: &SchemaNodeArray) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagByteArray {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Array(schema.clone())),
            });
        }
        if schema.has_expected_length() && tag.as_byte_array().unwrap().len() != schema.length() as usize {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Array(schema.clone())),
            });
        }
        true
    }

    fn verify_int_array(&self, tag: &TagNode, schema: &SchemaNodeIntArray) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagIntArray {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::IntArray(schema.clone())),
            });
        }
        if schema.has_expected_length() && tag.as_int_array().unwrap().len() != schema.length() as usize {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::IntArray(schema.clone())),
            });
        }
        true
    }

    fn verify_long_array(&self, tag: &TagNode, schema: &SchemaNodeLongArray) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagLongArray {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::LongArray(schema.clone())),
            });
        }
        if schema.has_expected_length() && tag.as_long_array().unwrap().len() != schema.length() as usize {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::LongArray(schema.clone())),
            });
        }
        true
    }

    fn verify_short_array(&self, tag: &TagNode, schema: &SchemaNodeShortArray) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagShortArray {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::ShortArray(schema.clone())),
            });
        }
        if schema.has_expected_length() && tag.as_short_array().unwrap().len() != schema.length() as usize {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::ShortArray(schema.clone())),
            });
        }
        true
    }

    /// `VerifyList` — tipo de lista + longitud + subesquema.
    fn verify_list(&self, parent: Option<&TagNode>, tag: &TagNode, schema: &SchemaNodeList) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagList {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::List(schema.clone())),
            });
        }
        let list = tag.as_list().unwrap();

        if list.value_type() != schema.tag_type() {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: parent.cloned(),
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::List(schema.clone())),
            });
        }
        // C#: `schema.Length > 0 && schema.Length != TagNodeList.Length` → InvalidTagValue.
        if schema.length() > 0 && schema.length() as usize != list.len() {
            return self.on_invalid_tag_value(TagEventArgs {
                tag_name: name,
                parent: parent.cloned(),
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::List(schema.clone())),
            });
        }
        if let Some(sub) = schema.subschema() {
            for item in list.items() {
                if !self.verify_node(Some(tag), item, sub) {
                    return false;
                }
            }
        }
        true
    }

    /// `VerifyCompound` — cada subnodo del esquema debe existir con el tipo correcto.
    fn verify_compound(&self, _parent: Option<&TagNode>, tag: &TagNode, schema: &SchemaNodeCompound) -> bool {
        let name = schema.name().to_string();
        if tag.tag_type() != TagType::TagCompound {
            return self.on_invalid_tag_type(TagEventArgs {
                tag_name: name,
                parent: None,
                tag: Some(tag.clone()),
                schema: Some(SchemaNode::Compound(schema.clone())),
            });
        }
        let compound = tag.as_compound().unwrap();

        for sub in schema.iter() {
            match compound.get(sub.name()) {
                Some(value) => {
                    if !self.verify_node(Some(tag), value, sub) {
                        return false;
                    }
                }
                None => {
                    if !SchemaOptions::contains(sub.options(), SchemaOptions::OPTIONAL) {
                        return self.on_missing_tag(TagEventArgs::new(sub.name()));
                    }
                }
            }
        }
        true
    }

    // --- eventos (port de los handlers estáticos) --------------------------

    fn on_missing_tag(&self, e: TagEventArgs) -> bool {
        for f in &self.ignore_missing {
            if f(&e) {
                return true; // PASS
            }
        }
        *self.violation.borrow_mut() = Some(e);
        false
    }

    fn on_invalid_tag_type(&self, e: TagEventArgs) -> bool {
        for f in &self.ignore_type {
            if f(&e) {
                return true;
            }
        }
        *self.violation.borrow_mut() = Some(e);
        false
    }

    fn on_invalid_tag_value(&self, e: TagEventArgs) -> bool {
        for f in &self.ignore_value {
            if f(&e) {
                return true;
            }
        }
        *self.violation.borrow_mut() = Some(e);
        false
    }

    /// Primera violación registrada (para display en la GUI / logs).
    pub fn violation(&self) -> Option<TagEventArgs> {
        self.violation.borrow().clone()
    }
}