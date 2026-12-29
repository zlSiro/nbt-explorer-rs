//! Port de `Substrate.Nbt.JSONSerializer` — árbol NBT → JSON **estilo NBTExplorer**
//! (no es JSON estricto de NBT: arrays como `[ 1, 2 ]`, doubles con formato
//! invariant de .NET, strings escapados con `Escape()`).
//!
//! Usado por: `NBTUtil.exe --json` (oráculo), `MainForm` → clipboard/JSON view.
//!
//! Formato (CIL verificado, Substrate 1.3.11 `JSONSerializer` 0x060008ea-f5):
//! - **Compound**: `AppendLine()` inicial (`\r\n`) + `Indent+AppendLine("{")` +
//!   entradas `("," + AppendLine)` entre sí + `Add("\"key\": ", level+1)` +
//!   valor inline; cierre `AppendLine()` + `Add("}", level)`. Vacío → `{ }`.
//! - **List**: `"["`/`"]"`; separador = **`,` (todo item, 54-68) + `\r\n`**
//!   (scalar/arrays: AppendLine en 133; compound/list: el `\r\n` lo aporta
//!   SerializeCompound/List tras la coma). Vacía → `[ ]`.
//! - **ByteArray/IntArray**: `[ ` + `", "`-joined + ` ]`; vacíos → `[ ]`.
//! - **Scaler**: string → `"`+Escape+`"`; byte/short/int/long/float/double →
//!   `Append` (ToString default); **LongArray/ShortArray → ""** (el switch
//!   tiene 8 casos 1-8, sin caso para 12/13 → `ret`); ByteArray → Base64
//!   (código muerto: el dispatch lo atrapa antes).
//! - `AppendLine` → `\r\n` (wine/Windows); `Indent` → `\t` × level.
//! - **Escape**: `c < 0x20` → `"\u" + byte.ToString()` (**sin zero-pad**:
//!   `\u9`, `\u10`, `\u13`); `"` → `\"`; resto literal — **`\\` NO se escapa**.
//!
//! El root del oráculo lo reconstruye `JsonOperation` desde `Expand()`
//! (orden TagKey) — ver [`NodeTree::json_operation`](crate::tree::node::NodeTree::json_operation).

use super::node::{TagNode, TagNodeCompound, TagNodeList};
use super::tag_type::TagType;

/// `JSONSerializer.Serialize(tag)` — nivel 0.
pub fn serialize(tag: &TagNode) -> String {
    serialize_level(tag, 0)
}

/// `JSONSerializer.Serialize(tag, level)`.
///
/// Paridad 1.3.11: compound/list/byte_array/int_array → dedicados; el resto
/// → `SerializeScaler` (string/byte/short/int/long/float/double). **LongArray
/// y ShortArray no tienen caso en SerializeScaler → "" (vacío)** — el
/// serializer de Substrate 1.3.11 no los soporta (fiel al binario; el caso
/// Base64 de byte array en SerializeScaler es código muerto: los dispatches
/// de compound/list/top-level atrapan byte arrays antes).
fn serialize_level(tag: &TagNode, level: usize) -> String {
    match tag.tag_type() {
        TagType::TagCompound => serialize_compound(tag.as_compound().unwrap(), level),
        TagType::TagList => serialize_list(tag.as_list().unwrap(), level),
        TagType::TagByteArray => serialize_byte_array(tag.as_byte_array().unwrap()),
        TagType::TagIntArray => serialize_int_array(tag.as_int_array().unwrap()),
        _ => serialize_scalar(tag),
    }
}

/// `SerializeCompound` — `"\r\n" + Indent + "{\r\n" + entradas + "\r\n" +
/// Indent + "}"`, entrada = `("," + "\r\n")? + Indent(level+1) + "\"key\": "
/// + valor inline`.
fn serialize_compound(compound: &TagNodeCompound, level: usize) -> String {
    if compound.is_empty() {
        return "{ }".to_string();
    }
    let mut s = String::new();
    s.push_str("\r\n"); // AppendLine()
    push_indent(&mut s, level);
    s.push_str("{\r\n"); // AddLine("{", level)
    let mut first = true;
    for (name, value) in compound.iter() {
        if !first {
            s.push(',');
            s.push_str("\r\n");
        }
        push_indent(&mut s, level + 1); // Add("\"key\": ", level + 1)
        s.push('"');
        s.push_str(&escape(name));
        s.push_str("\": ");
        s.push_str(&serialize_level(value, level + 1));
        first = false;
    }
    s.push_str("\r\n");
    push_indent(&mut s, level);
    s.push('}'); // Add("}", level)
    s
}

/// `SerializeList` — `"\r\n" + Indent + "[\r\n" + items + "\r\n" + Indent +
/// "]"`. Separador: **`,` para todo item** (54-68); compound/list **no**
/// llevan indent previo (aportan su propio `\r\n`+indent); scalar/arrays →
/// `("," + "\r\n")? + Indent(level+1)` (130-144).
fn serialize_list(list: &TagNodeList, level: usize) -> String {
    if list.is_empty() {
        return "[ ]".to_string();
    }
    let mut s = String::new();
    s.push_str("\r\n");
    push_indent(&mut s, level);
    s.push_str("[\r\n"); // AddLine("[", level)
    let mut first = true;
    for item in list.items() {
        if !first {
            s.push(',');
        }
        match item.tag_type() {
            TagType::TagCompound => {
                s.push_str(&serialize_compound(item.as_compound().unwrap(), level + 1));
            }
            TagType::TagList => {
                s.push_str(&serialize_list(item.as_list().unwrap(), level + 1));
            }
            _ => {
                if !first {
                    s.push_str("\r\n");
                }
                push_indent(&mut s, level + 1);
                match item.tag_type() {
                    TagType::TagIntArray => {
                        s.push_str(&serialize_int_array(item.as_int_array().unwrap()))
                    }
                    TagType::TagByteArray => {
                        s.push_str(&serialize_byte_array(item.as_byte_array().unwrap()))
                    }
                    _ => s.push_str(&serialize_scalar(item)),
                }
            }
        }
        first = false;
    }
    s.push_str("\r\n");
    push_indent(&mut s, level);
    s.push(']');
    s
}

/// `SerializeByteArray` — `[ 1, 2, 3 ]` (con espacios tras cada coma).
fn serialize_byte_array(data: &[u8]) -> String {
    if data.is_empty() {
        return "[ ]".to_string();
    }
    let mut s = String::from("[ ");
    let mut first = true;
    for b in data {
        if !first {
            s.push_str(", ");
        }
        s.push_str(&b.to_string());
        first = false;
    }
    s.push_str(" ]");
    s
}

/// `SerializeIntArray` — `[ 1, 2 ]`.
fn serialize_int_array(data: &[i32]) -> String {
    if data.is_empty() {
        return "[ ]".to_string();
    }
    let mut s = String::from("[ ");
    let mut first = true;
    for v in data {
        if !first {
            s.push_str(", ");
        }
        s.push_str(&v.to_string());
        first = false;
    }
    s.push_str(" ]");
    s
}

/// `SerializeScaler`.
fn serialize_scalar(tag: &TagNode) -> String {
    match tag.tag_type() {
        TagType::TagString => format!("\"{}\"", escape(tag.as_str().unwrap().data())),
        TagType::TagByte => tag.as_byte().unwrap().to_string(),
        TagType::TagShort => tag.as_short().unwrap().to_string(),
        TagType::TagInt => tag.as_int().unwrap().to_string(),
        TagType::TagLong => tag.as_long().unwrap().to_string(),
        TagType::TagFloat => dotnet_float_to_string(tag.as_float().unwrap()),
        TagType::TagDouble => dotnet_double_to_string(tag.as_double().unwrap()),
        TagType::TagEnd => String::new(),
        // LongArray/ShortArray: switch sin caso → "" (paridad 1.3.11).
        _ => String::new(),
    }
}

/// `JSONSerializer.Escape(string)` — `c < 0x20` → `"\u" + byte` (sin
/// zero-pad); `"` → `\"`; resto literal (**`\\` no se escapa**).
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if (c as u32) < 32 {
            out.push_str("\\u");
            out.push_str(&(c as u8).to_string());
        } else if c == '"' {
            out.push_str("\\\"");
        } else {
            out.push(c);
        }
    }
    out
}

fn push_indent(s: &mut String, level: usize) {
    for _ in 0..level {
        s.push('\t');
    }
}

/// .NET `float.ToString()` (G7) — el serializer usa el formato por defecto de
/// cada tipo (idéntico a `TagNode::to_string_display` en node.rs).
fn dotnet_float_to_string(v: f32) -> String {
    super::node::dotnet_float_to_string(v)
}

fn dotnet_double_to_string(v: f64) -> String {
    super::node::dotnet_double_to_string(v)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::node::{TagNodeCompound, TagNodeList, TagNodeString};

    #[test]
    fn scalars() {
        assert_eq!(serialize(&TagNode::Byte(-3)), "-3");
        assert_eq!(serialize(&TagNode::Int(42)), "42");
        assert_eq!(serialize(&TagNode::Long(123456789)), "123456789");
        assert_eq!(serialize(&TagNode::Float(1.5)), "1.5");
        assert_eq!(serialize(&TagNode::Double(0.1)), "0.1");
        // Escape: `"` → `\"`; `\` literal; `\n` → `\u10` (sin zero-pad).
        assert_eq!(
            serialize(&TagNode::Str(TagNodeString::new("a\"b\\c\n"))),
            "\"a\\\"b\\c\\u10\""
        );
    }

    #[test]
    fn empty_containers() {
        assert_eq!(serialize(&TagNode::Compound(TagNodeCompound::new())), "{ }");
        assert_eq!(serialize(&TagNode::List(TagNodeList::new(TagType::TagByte))), "[ ]");
        assert_eq!(serialize(&TagNode::ByteArray(vec![])), "[ ]");
        // Paridad 1.3.11: long/short array → SerializeScaler sin caso → "".
        assert_eq!(serialize(&TagNode::LongArray(vec![1, 2])), "");
        assert_eq!(serialize(&TagNode::ShortArray(vec![1, 2])), "");
    }

    #[test]
    fn compound_with_entries() {
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        root.insert("s", TagNode::Str(TagNodeString::new("x")));
        let json = serialize(&TagNode::Compound(root));
        assert_eq!(
            json,
            "\r\n{\r\n\t\"b\": 1,\r\n\t\"s\": \"x\"\r\n}"
        );
    }

    #[test]
    fn list_of_compounds() {
        let mut item = TagNodeCompound::new();
        item.insert("k", TagNode::Int(7));
        let mut list = TagNodeList::new(TagType::TagCompound);
        list.items_mut().push(TagNode::Compound(item));
        let json = serialize(&TagNode::List(list));
        // SerializeCompound aporta su propio `\r\n` + indent tras `[\r\n`.
        assert_eq!(
            json,
            "\r\n[\r\n\r\n\t{\r\n\t\t\"k\": 7\r\n\t}\r\n]"
        );
    }

    #[test]
    fn list_scalars_separator() {
        let mut list = TagNodeList::new(TagType::TagInt);
        list.items_mut().push(TagNode::Int(1));
        list.items_mut().push(TagNode::Int(2));
        // Separador = "," + "\r\n" (coma en 54-68, AppendLine en 133).
        assert_eq!(serialize(&TagNode::List(list)), "\r\n[\r\n\t1,\r\n\t2\r\n]");
    }

    #[test]
    fn byte_array() {
        assert_eq!(serialize(&TagNode::ByteArray(vec![0, 128, 255])), "[ 0, 128, 255 ]");
    }
}