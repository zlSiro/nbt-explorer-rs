//! Port de los nodos de `Substrate.Nbt` (`TagNode`, `TagNodeCompound`, `TagNodeList`,
//! `TagNodeString`, `TagNodeNull` y los 13 escalares/arrays).
//!
//! En C# son una jerarquía de clases con `ToTagX()` (widening + cast) y
//! `IsCastableTo(TagType)`. En Rust son un enum con variantes payload; los
//! conversores preservan la semántica de cast:
//!
//! - `Byte` → castable a BYTE|SHORT|INT|LONG
//! - `Short` → SHORT|INT|LONG|FLOAT|DOUBLE
//! - `Int` → INT|LONG
//! - `Long` → LONG
//! - `Float` → FLOAT|DOUBLE
//! - `Double` → DOUBLE
//! - resto → solo su propio tipo (`TagNodeNull` → TAG_END)
//!
//! `TagNodeCompound` preserva **orden de inserción** (C# usa `Dictionary<string,TagNode>`;
//! sin borrados la enumeración .NET es orden de inserción, y NBTExplorer depende de ello
//! para el orden de escritura y para `RenameTag` = remove+add al final).

use indexmap::IndexMap;

use super::tag_type::TagType;

/// Port de `TagNodeString`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagNodeString {
    data: String,
}

impl TagNodeString {
    pub fn new(data: impl Into<String>) -> Self {
        Self { data: data.into() }
    }

    pub fn data(&self) -> &str {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut String {
        &mut self.data
    }

    pub fn set_data(&mut self, data: impl Into<String>) {
        self.data = data.into();
    }

    /// `TagNodeString.Length` — `.NET string.Length` = unidades de código UTF-16.
    pub fn length(&self) -> usize {
        self.data.encode_utf16().count()
    }
}

/// Port de `TagNodeList`: 0+ nodos del mismo tipo, sin nombre, indexados.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagNodeList {
    value_type: TagType,
    items: Vec<TagNode>,
}

impl TagNodeList {
    /// `new TagNodeList(type)` — lista vacía de subnodos `type`.
    pub fn new(value_type: TagType) -> Self {
        Self { value_type, items: Vec::new() }
    }

    pub fn value_type(&self) -> TagType {
        self.value_type
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[TagNode] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut Vec<TagNode> {
        &mut self.items
    }

    pub fn get(&self, index: usize) -> Option<&TagNode> {
        self.items.get(index)
    }

    /// `List<TagNode>.Add` — valida el tipo de subnodo.
    pub fn add(&mut self, item: TagNode) -> Result<(), &'static str> {
        if item.tag_type() != self.value_type {
            return Err("The tag type of item is invalid for this node");
        }
        self.items.push(item);
        Ok(())
    }

    /// `List<TagNode>.Insert` — valida el tipo de subnodo.
    pub fn insert(&mut self, index: usize, item: TagNode) -> Result<(), &'static str> {
        if item.tag_type() != self.value_type {
            return Err("The tag type of item is invalid for this node");
        }
        if index > self.items.len() {
            return Err("index out of range");
        }
        self.items.insert(index, item);
        Ok(())
    }

    /// `List<TagNode>.RemoveAt`.
    pub fn remove_at(&mut self, index: usize) -> Option<TagNode> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// `List<TagNode>.Remove(item)` — primera ocurrencia (C#: igualdad por referencia;
    /// aquí igualdad estructural, la primera).
    pub fn remove(&mut self, item: &TagNode) -> bool {
        if let Some(pos) = self.items.iter().position(|t| t == item) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }

    /// `TagNodeList.ChangeValueType` — reinicia y cambia el tipo de almacenaje.
    pub fn change_value_type(&mut self, value_type: TagType) {
        if value_type != self.value_type {
            self.items.clear();
            self.value_type = value_type;
        }
    }
}

/// Port de `TagNodeCompound`: almacén clave-valor con orden de inserción.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagNodeCompound {
    tags: IndexMap<String, TagNode>,
}

impl TagNodeCompound {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.tags.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.tags.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&TagNode> {
        self.tags.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut TagNode> {
        self.tags.get_mut(name)
    }

    /// Indexador C# `this[key] = value`: reemplaza si existe (conserva posición),
    /// inserta al final si no.
    pub fn insert(&mut self, name: impl Into<String>, value: TagNode) {
        self.tags.insert(name.into(), value);
    }

    /// `IDictionary.Add`: error si la clave ya existe.
    pub fn add(&mut self, name: impl Into<String>, value: TagNode) -> Result<(), &'static str> {
        let name = name.into();
        if self.tags.contains_key(&name) {
            return Err("An item with the same key has already been added");
        }
        self.tags.insert(name, value);
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Option<TagNode> {
        self.tags.shift_remove(name)
    }

    pub fn keys(&self) -> indexmap::map::Keys<'_, String, TagNode> {
        self.tags.keys()
    }

    pub fn values(&self) -> indexmap::map::Values<'_, String, TagNode> {
        self.tags.values()
    }

    pub fn iter(&self) -> indexmap::map::Iter<'_, String, TagNode> {
        self.tags.iter()
    }

    pub fn iter_mut(&mut self) -> indexmap::map::IterMut<'_, String, TagNode> {
        self.tags.iter_mut()
    }

    /// Nombre de la primera entrada cuyo valor es estructuralmente igual a `tag`
    /// (C# `GetTagName`: igualdad por referencia; aquí estructural).
    pub fn key_of(&self, tag: &TagNode) -> Option<&str> {
        self.tags.iter().find(|(_, v)| *v == tag).map(|(k, _)| k.as_str())
    }

    /// `MergeFrom`: copia entradas que aún no existen.
    /// `IndexMap<string,TagNode>.Remove` por predicado — conserva el orden
    /// de las claves restantes (usado por el `tree` al sincronizar hijos).
    pub fn retain(&mut self, f: impl FnMut(&String, &mut TagNode) -> bool) {
        self.tags.retain(f);
    }

    /// Claves en orden de inserción.
    pub fn keys_vec(&self) -> Vec<String> {
        self.tags.keys().cloned().collect()
    }

    pub fn merge_from(&mut self, other: &TagNodeCompound) {
        for (k, v) in other.iter() {
            if !self.tags.contains_key(k) {
                self.tags.insert(k.clone(), v.clone());
            }
        }
    }
}

/// Port de `TagNode` (clase base) + las 13 subclases concretas.
#[derive(Debug, Clone, PartialEq)]
pub enum TagNode {
    /// `TagNodeNull` — termina listas/compuestos.
    Null,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    Str(TagNodeString),
    List(TagNodeList),
    Compound(TagNodeCompound),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    ShortArray(Vec<i16>),
}

impl TagNode {
    /// `TagNode.GetTagType()`.
    pub fn tag_type(&self) -> TagType {
        match self {
            TagNode::Null => TagType::TagEnd,
            TagNode::Byte(_) => TagType::TagByte,
            TagNode::Short(_) => TagType::TagShort,
            TagNode::Int(_) => TagType::TagInt,
            TagNode::Long(_) => TagType::TagLong,
            TagNode::Float(_) => TagType::TagFloat,
            TagNode::Double(_) => TagType::TagDouble,
            TagNode::ByteArray(_) => TagType::TagByteArray,
            TagNode::Str(_) => TagType::TagString,
            TagNode::List(_) => TagType::TagList,
            TagNode::Compound(_) => TagType::TagCompound,
            TagNode::IntArray(_) => TagType::TagIntArray,
            TagNode::LongArray(_) => TagType::TagLongArray,
            TagNode::ShortArray(_) => TagType::TagShortArray,
        }
    }

    /// `TagNode.IsCastableTo(type)` — port de los sets de widening por tipo.
    pub fn is_castable_to(&self, t: TagType) -> bool {
        match self {
            TagNode::Byte(_) => {
                matches!(t, TagType::TagByte | TagType::TagShort | TagType::TagInt | TagType::TagLong)
            }
            TagNode::Short(_) => matches!(
                t,
                TagType::TagShort | TagType::TagInt | TagType::TagLong | TagType::TagFloat | TagType::TagDouble
            ),
            TagNode::Int(_) => matches!(t, TagType::TagInt | TagType::TagLong),
            TagNode::Long(_) => t == TagType::TagLong,
            TagNode::Float(_) => matches!(t, TagType::TagFloat | TagType::TagDouble),
            TagNode::Double(_) => t == TagType::TagDouble,
            other => other.tag_type() == t,
        }
    }

    /// `ToTagLong()` — widening Byte/Short/Int/Long (C# lanza InvalidCastException).
    pub fn to_tag_long(&self) -> Option<i64> {
        match self {
            TagNode::Byte(b) => Some(*b as i64),
            TagNode::Short(s) => Some(*s as i64),
            TagNode::Int(i) => Some(*i as i64),
            TagNode::Long(l) => Some(*l),
            _ => None,
        }
    }

    /// `ToTagDouble()` — widening Byte/Short/Int/Long/Float/Double.
    pub fn to_tag_double(&self) -> Option<f64> {
        match self {
            TagNode::Byte(b) => Some(*b as f64),
            TagNode::Short(s) => Some(*s as f64),
            TagNode::Int(i) => Some(*i as f64),
            TagNode::Long(l) => Some(*l as f64),
            TagNode::Float(f) => Some(*f as f64),
            TagNode::Double(d) => Some(*d),
            _ => None,
        }
    }

    /// `ToTagByte()` / acceso al payload.
    pub fn as_byte(&self) -> Option<i8> {
        match self {
            TagNode::Byte(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_short(&self) -> Option<i16> {
        match self {
            TagNode::Short(s) => Some(*s),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i32> {
        match self {
            TagNode::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_long(&self) -> Option<i64> {
        match self {
            TagNode::Long(l) => Some(*l),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match self {
            TagNode::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_double(&self) -> Option<f64> {
        match self {
            TagNode::Double(d) => Some(*d),
            _ => None,
        }
    }

    pub fn as_byte_array(&self) -> Option<&[u8]> {
        match self {
            TagNode::ByteArray(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&TagNodeString> {
        match self {
            TagNode::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&TagNodeList> {
        match self {
            TagNode::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_list_mut(&mut self) -> Option<&mut TagNodeList> {
        match self {
            TagNode::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_compound(&self) -> Option<&TagNodeCompound> {
        match self {
            TagNode::Compound(c) => Some(c),
            _ => None,
        }
    }

    pub fn as_compound_mut(&mut self) -> Option<&mut TagNodeCompound> {
        match self {
            TagNode::Compound(c) => Some(c),
            _ => None,
        }
    }

    pub fn as_int_array(&self) -> Option<&[i32]> {
        match self {
            TagNode::IntArray(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_long_array(&self) -> Option<&[i64]> {
        match self {
            TagNode::LongArray(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_short_array(&self) -> Option<&[i16]> {
        match self {
            TagNode::ShortArray(a) => Some(a),
            _ => None,
        }
    }

    /// `TagDataNode.DefaultTag(type)` — tag por defecto para Create Tag.
    /// LIST → `TagNodeList(TAG_BYTE)`; resto → cero/vacío; default → BYTE 0.
    pub fn default_for(t: TagType) -> TagNode {
        match t {
            TagType::TagByte => TagNode::Byte(0),
            TagType::TagByteArray => TagNode::ByteArray(Vec::new()),
            TagType::TagCompound => TagNode::Compound(TagNodeCompound::new()),
            TagType::TagDouble => TagNode::Double(0.0),
            TagType::TagFloat => TagNode::Float(0.0),
            TagType::TagInt => TagNode::Int(0),
            TagType::TagIntArray => TagNode::IntArray(Vec::new()),
            TagType::TagList => TagNode::List(TagNodeList::new(TagType::TagByte)),
            TagType::TagLong => TagNode::Long(0),
            TagType::TagLongArray => TagNode::LongArray(Vec::new()),
            TagType::TagShort => TagNode::Short(0),
            TagType::TagShortArray => TagNode::ShortArray(Vec::new()),
            TagType::TagString => TagNode::Str(TagNodeString::new("")),
            TagType::TagEnd => TagNode::Byte(0),
        }
    }

    /// `TagNode.ToString()` de C# para escalares y string.
    ///
    /// Contenedores: C# devuelve el `ToString()` del backing
    /// (`Dictionary…`/`List…`/`System.Byte[]`/…), pero en la GUI **siempre** lo
    /// sobrescribe `Tag*DataNode.NodeDisplay` ("N entries", "N bytes", …), así que
    /// aquí los contenedores devuelven el nombre de tipo CLR equivalente para
    /// paridad documental.
    pub fn to_string_display(&self) -> String {
        match self {
            TagNode::Null => String::new(),
            TagNode::Byte(b) => b.to_string(),
            TagNode::Short(s) => s.to_string(),
            TagNode::Int(i) => i.to_string(),
            TagNode::Long(l) => l.to_string(),
            TagNode::Float(f) => dotnet_float_to_string(*f),
            TagNode::Double(d) => dotnet_double_to_string(*d),
            TagNode::Str(s) => s.data().to_string(),
            TagNode::ByteArray(_) => "System.Byte[]".to_string(),
            TagNode::IntArray(_) => "System.Int32[]".to_string(),
            TagNode::LongArray(_) => "System.Int64[]".to_string(),
            TagNode::ShortArray(_) => "System.Int16[]".to_string(),
            TagNode::List(_) => "System.Collections.Generic.List`1[Substrate.Nbt.TagNode]".to_string(),
            TagNode::Compound(_) => {
                "System.Collections.Generic.Dictionary`2[System.String,Substrate.Nbt.TagNode]".to_string()
            }
        }
    }
}

impl std::fmt::Display for TagNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_string_display())
    }
}

impl From<TagNodeString> for TagNode {
    fn from(s: TagNodeString) -> Self {
        TagNode::Str(s)
    }
}

impl From<TagNodeList> for TagNode {
    fn from(l: TagNodeList) -> Self {
        TagNode::List(l)
    }
}

impl From<TagNodeCompound> for TagNode {
    fn from(c: TagNodeCompound) -> Self {
        TagNode::Compound(c)
    }
}

/// .NET Framework `float.ToString()` (G7) aproximado: 7 dígitos significativos,
/// notación científica si el exponente cae fuera de rango.
pub(crate) fn dotnet_float_to_string(v: f32) -> String {
    dotnet_g(v as f64, 7)
}

/// .NET Framework `double.ToString()` (G15).
pub(crate) fn dotnet_double_to_string(v: f64) -> String {
    dotnet_g(v, 15)
}

/// Formato "G" de .NET: si `10^-4 <= |v| < 10^precision` → notación fija con
/// `precision` dígitos significativos (zeros a la derecha podados); si no →
/// notación científica `d.dddE[+-]dd` (mantisa podada).
fn dotnet_g(v: f64, precision: usize) -> String {
    if v == 0.0 {
        // Mono/.NET comprueba el signo con `v < 0.0`, y `-0.0 < 0.0` es
        // **false** → el cero negativo se imprime sin signo (probe wine:
        // Motion Y = -0.0 del region r.0.0 → `+ 0`, no `+ -0`).
        return "0".to_string();
    }
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-Infinity".to_string() } else { "Infinity".to_string() };
    }

    let exp = if v.abs() < 1.0 {
        // exponente decimal: floor(log10(|v|))
        (v.abs().log10().floor() as i32).max(-324)
    } else {
        (v.abs().log10().floor() as i32).min(308)
    };

    if exp >= -4 && exp < precision as i32 {
        // notación fija (un solo redondeo desde el valor exacto)
        let decimals = (precision as i32 - 1 - exp).max(0) as usize;
        let s = format!("{:.*}", decimals, v);
        trim_trailing_zeros(&s)
    } else {
        // notación científica. `{:.*e}` (dragon exacto) redondea UNA vez
        // desde el valor exacto; la división `v / 10^exp` hacía DOBLE
        // redondeo → último dígito off-by-1 en denormals (probe wine:
        // region r.0.0 Motion `-2.78423389447155E-101`, no `...56`).
        let s = format!("{:.*e}", precision - 1, v);
        let (mant, ep) = s.split_once('e').expect("e-notation");
        let mantissa = trim_trailing_zeros(mant);
        let e = if ep.starts_with('-') { '-' } else { '+' };
        let exp_abs: i32 = ep.trim_start_matches(['+', '-']).parse().unwrap();
        format!("{mantissa}E{e}{exp_abs:02}")
    }
}

fn trim_trailing_zeros(s: &str) -> String {
    if s.contains('.') {
        let t = s.trim_end_matches('0');
        let t = t.trim_end_matches('.');
        t.to_string()
    } else {
        s.to_string()
    }
}