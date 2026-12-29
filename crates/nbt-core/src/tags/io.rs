//! Port de `Substrate.Nbt.NbtTree` (`analysis/src/SubstrateCS/Source/Nbt/NbtTree.cs`):
//! lectura/escritura binaria big-endian del árbol NBT.
//!
//! Partes del port fiel:
//! - `ReadRoot`: byte de tipo (debe ser TAG_COMPOUND, si no `Root = null`) + nombre + compound.
//! - `ReadTag`: loop hasta TAG_END.
//! - Strings: **UTF-8 plano** (`Encoding.UTF8` en C#, no MUTF-8); longitud i16 con
//!   truncación `(short)len` al escribir; negativo al leer → MSG_READ_NEG.
//! - `ReadList`: byte de tipo (> TAG_SHORT_ARRAY → MSG_READ_TYPE) + i32 longitud;
//!   si ValueType == TAG_END → devuelve `List(TAG_BYTE)` vacía (la longitud se consume
//!   pero los items **no** se leen — quirk fiel de Substrate).
//! - `WriteCompound`: entradas en orden de inserción + TAG_END.
//! - EOF a mitad de valor: C# tolera lecturas cortas (rellena ceros) salvo en
//!   `ReadByte`/`ReadList` (→ MSG_GZIP_ENDOFSTREAM); aquí todo EOF mapea a
//!   `EndOfStream` (documentado: paridad estricta en datos truncados es basura en C#).

use std::io::{Read, Write};

use super::node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
use super::tag_type::TagType;
use crate::error::{NbtError, Result};

/// Wrapper de la raíz: nodo compound + nombre de la raíz (`NbtTree.Root`/`NbtTree.Name`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NbtTree {
    root: Option<TagNodeCompound>,
    name: String,
}

impl NbtTree {
    /// `new NbtTree()` — raíz compound vacía.
    pub fn new() -> Self {
        Self { root: Some(TagNodeCompound::new()), name: String::new() }
    }

    /// `new NbtTree(tagNodeCompound)` / `new NbtTree(tree, name)`.
    pub fn with_root(root: TagNodeCompound, name: impl Into<String>) -> Self {
        Self { root: Some(root), name: name.into() }
    }

    /// `NbtTree.Root` — puede ser `None` (fichero sin raíz compound válida).
    pub fn root(&self) -> Option<&TagNodeCompound> {
        self.root.as_ref()
    }

    pub fn root_mut(&mut self) -> Option<&mut TagNodeCompound> {
        self.root.as_mut()
    }

    pub fn into_root(self) -> Option<TagNodeCompound> {
        self.root
    }

    /// `NbtTree.Name` — nombre del tag raíz.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// `NbtTree.Copy()` — copia profunda de la raíz.
    ///
    /// Quirk fiel: C# copia **solo** `_root`, el nombre se pierde.
    pub fn copy(&self) -> NbtTree {
        NbtTree {
            root: self.root.as_ref().map(|r| {
                let mut c = TagNodeCompound::new();
                for (k, v) in r.iter() {
                    c.insert(k.clone(), v.clone());
                }
                c
            }),
            name: String::new(),
        }
    }

    /// `NbtTree.ReadFrom(stream)`.
    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let (root, name) = read_root(r)?;
        Ok(Self { root, name })
    }

    /// `NbtTree.WriteTo(stream)` — escribe `WriteTag(rootName, root)`.
    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        if let Some(root) = &self.root {
            w.write_all(&[TagType::TagCompound.as_u8()])?;
            write_string(w, &self.name)?;
            write_compound(w, root)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Lectura
// ---------------------------------------------------------------------------

/// `NbtTree.ReadRoot()`.
fn read_root<R: Read>(r: &mut R) -> Result<(Option<TagNodeCompound>, String)> {
    // C#: `_stream.ReadByte()` → -1 en EOF → cast a TagType → != TAG_COMPOUND → null.
    let mut buf = [0u8; 1];
    match r.read(&mut buf) {
        Ok(0) => return Ok((None, String::new())),
        Ok(_) => {}
        Err(e) => return Err(e.into()),
    }

    if TagType::from_u8(buf[0]) == Some(TagType::TagCompound) {
        let name = read_string(r)?;
        let root = read_compound(r)?;
        Ok((Some(root), name.data().to_string()))
    } else {
        Ok((None, String::new()))
    }
}

/// `NbtTree.ReadTag(parent)` — false al encontrar TAG_END.
fn read_tag<R: Read>(r: &mut R, parent: &mut TagNodeCompound) -> Result<bool> {
    let mut buf = [0u8; 1];
    match r.read(&mut buf) {
        Ok(0) => return Err(NbtError::EndOfStream),
        Ok(_) => {}
        Err(e) => return Err(e.into()),
    }

    let ttype = TagType::from_u8(buf[0]);
    if ttype == Some(TagType::TagEnd) {
        return Ok(false);
    }

    // C#: type inválido (>13) → ReadValue lanza `new Exception()`; aquí EndOfStream-style.
    let ttype = match ttype {
        Some(t) => t,
        None => return Err(NbtError::ReadInvalidValueType),
    };

    let name = read_string(r)?;
    let value = read_value(r, ttype)?;
    parent.insert(name.data().to_string(), value);
    Ok(true)
}

/// `NbtTree.ReadValue(type)`.
fn read_value<R: Read>(r: &mut R, ttype: TagType) -> Result<TagNode> {
    Ok(match ttype {
        TagType::TagEnd => TagNode::Null,
        TagType::TagByte => TagNode::Byte(read_i8(r)?),
        TagType::TagShort => TagNode::Short(read_i16(r)?),
        TagType::TagInt => TagNode::Int(read_i32(r)?),
        TagType::TagLong => TagNode::Long(read_i64(r)?),
        TagType::TagFloat => TagNode::Float(read_f32(r)?),
        TagType::TagDouble => TagNode::Double(read_f64(r)?),
        TagType::TagByteArray => {
            let len = read_i32_len(r)?;
            TagNode::ByteArray(read_bytes(r, len as usize)?)
        }
        TagType::TagString => TagNode::Str(read_string(r)?),
        TagType::TagList => read_list(r)?,
        TagType::TagCompound => TagNode::Compound(read_compound(r)?),
        TagType::TagIntArray => {
            let len = read_i32_len(r)?;
            let mut data = Vec::with_capacity(len as usize);
            for _ in 0..len {
                data.push(read_i32(r)?);
            }
            TagNode::IntArray(data)
        }
        TagType::TagLongArray => {
            let len = read_i32_len(r)?;
            let mut data = Vec::with_capacity(len as usize);
            for _ in 0..len {
                data.push(read_i64(r)?);
            }
            TagNode::LongArray(data)
        }
        TagType::TagShortArray => {
            let len = read_i32_len(r)?;
            let mut data = Vec::with_capacity(len as usize);
            for _ in 0..len {
                data.push(read_i16(r)?);
            }
            TagNode::ShortArray(data)
        }
    })
}

/// `NbtTree.ReadList()`.
fn read_list<R: Read>(r: &mut R) -> Result<TagNode> {
    let mut buf = [0u8; 1];
    match r.read(&mut buf) {
        Ok(0) => return Err(NbtError::EndOfStream),
        Ok(_) => {}
        Err(e) => return Err(e.into()),
    }

    let value_type = TagType::from_u8(buf[0]);
    // C#: `val.ValueType > Enum.GetValues(...).GetUpperBound(0)` → MSG_READ_TYPE
    let value_type = match value_type {
        Some(t) => t,
        None => return Err(NbtError::ReadInvalidValueType),
    };

    let len = read_i32_len(r)?;

    // Quirk fiel: ValueType == TAG_END → lista vacía de TAG_BYTE (items no leídos).
    if value_type == TagType::TagEnd {
        return Ok(TagNode::List(TagNodeList::new(TagType::TagByte)));
    }

    let mut list = TagNodeList::new(value_type);
    for _ in 0..len {
        let item = read_value(r, value_type)?;
        list.items_mut().push(item);
    }
    Ok(TagNode::List(list))
}

/// `NbtTree.ReadCompound()`.
fn read_compound<R: Read>(r: &mut R) -> Result<TagNodeCompound> {
    let mut compound = TagNodeCompound::new();
    while read_tag(r, &mut compound)? {}
    Ok(compound)
}

/// `ReadString()` — i16 longitud + UTF-8.
fn read_string<R: Read>(r: &mut R) -> Result<TagNodeString> {
    let len = read_i16(r)?;
    if len < 0 {
        return Err(NbtError::ReadNegativeLength);
    }
    let bytes = read_bytes(r, len as usize)?;
    // C#: Encoding.UTF8.GetString — bytes inválidos → U+FFFD.
    Ok(TagNodeString::new(String::from_utf8_lossy(&bytes).into_owned()))
}

fn read_i32_len<R: Read>(r: &mut R) -> Result<i32> {
    let len = read_i32(r)?;
    if len < 0 {
        return Err(NbtError::ReadNegativeLength);
    }
    Ok(len)
}

fn read_bytes<R: Read>(r: &mut R, n: usize) -> Result<Vec<u8>> {
    let mut data = vec![0u8; n];
    match r.read_exact(&mut data) {
        Ok(()) => Ok(data),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(NbtError::EndOfStream),
        Err(e) => Err(e.into()),
    }
}

fn read_u8<R: Read>(r: &mut R) -> Result<u8> {
    let mut buf = [0u8; 1];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(buf[0])
}

fn read_i8<R: Read>(r: &mut R) -> Result<i8> {
    Ok(read_u8(r)? as i8)
}

fn read_i16<R: Read>(r: &mut R) -> Result<i16> {
    let mut buf = [0u8; 2];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(i16::from_be_bytes(buf))
}

fn read_i32<R: Read>(r: &mut R) -> Result<i32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(i32::from_be_bytes(buf))
}

fn read_i64<R: Read>(r: &mut R) -> Result<i64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(i64::from_be_bytes(buf))
}

fn read_f32<R: Read>(r: &mut R) -> Result<f32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(f32::from_be_bytes(buf))
}

fn read_f64<R: Read>(r: &mut R) -> Result<f64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf).map_err(eof_or)?;
    Ok(f64::from_be_bytes(buf))
}

fn eof_or(e: std::io::Error) -> NbtError {
    if e.kind() == std::io::ErrorKind::UnexpectedEof {
        NbtError::EndOfStream
    } else {
        e.into()
    }
}

// ---------------------------------------------------------------------------
// Escritura
// ---------------------------------------------------------------------------

/// `NbtTree.WriteTag(name, val)` — byte de tipo; si != TAG_END, nombre + valor.
fn write_tag<W: Write>(w: &mut W, name: &str, val: &TagNode) -> Result<()> {
    let ttype = val.tag_type();
    w.write_all(&[ttype.as_u8()])?;
    if ttype != TagType::TagEnd {
        write_string(w, name)?;
        write_value(w, val)?;
    }
    Ok(())
}

/// `NbtTree.WriteValue(val)`.
fn write_value<W: Write>(w: &mut W, val: &TagNode) -> Result<()> {
    match val {
        TagNode::Null => {}
        TagNode::Byte(b) => w.write_all(&[*b as u8])?,
        TagNode::Short(s) => w.write_all(&s.to_be_bytes())?,
        TagNode::Int(i) => w.write_all(&i.to_be_bytes())?,
        TagNode::Long(l) => w.write_all(&l.to_be_bytes())?,
        TagNode::Float(f) => w.write_all(&f.to_be_bytes())?,
        TagNode::Double(d) => w.write_all(&d.to_be_bytes())?,
        TagNode::ByteArray(a) => {
            w.write_all(&(a.len() as i32).to_be_bytes())?;
            w.write_all(a)?;
        }
        TagNode::Str(s) => write_string(w, s.data())?,
        TagNode::List(l) => {
            w.write_all(&[l.value_type().as_u8()])?;
            w.write_all(&(l.len() as i32).to_be_bytes())?;
            for item in l.items() {
                write_value(w, item)?;
            }
        }
        TagNode::Compound(c) => write_compound(w, c)?,
        TagNode::IntArray(a) => {
            w.write_all(&(a.len() as i32).to_be_bytes())?;
            for v in a {
                w.write_all(&v.to_be_bytes())?;
            }
        }
        TagNode::LongArray(a) => {
            w.write_all(&(a.len() as i32).to_be_bytes())?;
            for v in a {
                w.write_all(&v.to_be_bytes())?;
            }
        }
        TagNode::ShortArray(a) => {
            w.write_all(&(a.len() as i32).to_be_bytes())?;
            for v in a {
                w.write_all(&v.to_be_bytes())?;
            }
        }
    }
    Ok(())
}

/// `NbtTree.WriteCompound(val)` — entradas + TAG_END.
fn write_compound<W: Write>(w: &mut W, val: &TagNodeCompound) -> Result<()> {
    for (name, item) in val.iter() {
        write_tag(w, name, item)?;
    }
    // WriteTag(null, _nulltag): solo el byte 0x00.
    w.write_all(&[TagType::TagEnd.as_u8()])?;
    Ok(())
}

/// `NbtTree.WriteString(val)` — i16 longitud (truncada como `(short)` en C#) + UTF-8.
fn write_string<W: Write>(w: &mut W, data: &str) -> Result<()> {
    let bytes = data.as_bytes();
    let len = bytes.len() as u16 as i16; // quirk fiel: (short)gzBytes.Length
    w.write_all(&len.to_be_bytes())?;
    w.write_all(bytes)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn corpus(rel: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../analysis/corpus")
            .join(rel)
    }

    #[test]
    fn round_trip_all_types() {
        let mut root = TagNodeCompound::new();
        root.insert("byte", TagNode::Byte(-1));
        root.insert("short", TagNode::Short(-300));
        root.insert("int", TagNode::Int(i32::MIN));
        root.insert("long", TagNode::Long(i64::MAX));
        root.insert("float", TagNode::Float(1.5));
        root.insert("double", TagNode::Double(-0.25));
        root.insert("byte_array", TagNode::ByteArray(vec![0, 1, 255]));
        root.insert("string", TagNode::Str(TagNodeString::new("héllo ✊")));
        let mut list = TagNodeList::new(TagType::TagInt);
        list.items_mut().push(TagNode::Int(1));
        list.items_mut().push(TagNode::Int(2));
        root.insert("list", TagNode::List(list));
        let mut inner = TagNodeCompound::new();
        inner.insert("nested", TagNode::Byte(7));
        root.insert("compound", TagNode::Compound(inner));
        root.insert("int_array", TagNode::IntArray(vec![-1, 0, 1]));
        root.insert("long_array", TagNode::LongArray(vec![i64::MIN, 0]));
        root.insert("short_array", TagNode::ShortArray(vec![-2, 2]));

        let tree = NbtTree::with_root(root, "root");
        let mut buf = Vec::new();
        tree.write_to(&mut buf).unwrap();

        let mut cur = Cursor::new(buf.clone());
        let back = NbtTree::read_from(&mut cur).unwrap();
        assert_eq!(back.name(), "root");
        assert_eq!(back.root(), tree.root());
    }

    #[test]
    fn empty_root_name_and_null_tag() {
        let tree = NbtTree::new();
        let mut buf = Vec::new();
        tree.write_to(&mut buf).unwrap();
        // [0x0A][len=0][0x00]
        assert_eq!(buf, vec![0x0A, 0x00, 0x00, 0x00]);

        let mut cur = Cursor::new(buf);
        let back = NbtTree::read_from(&mut cur).unwrap();
        assert_eq!(back.name(), "");
        assert_eq!(back.root().unwrap().len(), 0);
    }

    #[test]
    fn root_not_compound_is_null() {
        // tipo 0x01 (BYTE) en vez de compound → Root = null, sin error
        let mut cur = Cursor::new(vec![0x01, 0x2A]);
        let tree = NbtTree::read_from(&mut cur).unwrap();
        assert!(tree.root().is_none());
    }

    #[test]
    fn list_with_end_value_type_returns_empty_byte_list() {
        // compound con una lista: value_type=TAG_END, len=3 (items NO leídos)
        let mut data = vec![0x0A, 0x00, 0x00]; // root compound, name ""
        data.push(0x09); // TAG_LIST
        data.extend_from_slice(&0x0001u16.to_be_bytes()); // name len 1
        data.push(b'l');
        data.push(0x00); // value_type = TAG_END
        data.extend_from_slice(&3i32.to_be_bytes()); // len 3 (ignorada)
        data.push(0x00); // TAG_END del compound

        let mut cur = Cursor::new(data);
        let tree = NbtTree::read_from(&mut cur).unwrap();
        let l = tree.root().unwrap().get("l").unwrap().as_list().unwrap();
        assert_eq!(l.value_type(), TagType::TagByte);
        assert_eq!(l.len(), 0);
    }

    #[test]
    fn negative_length_errors() {
        // compound "": tag TAG_BYTE_ARRAY "n" con longitud -1
        let mut data = vec![0x0A, 0x00, 0x00]; // root, ""
        data.push(0x07); // TAG_BYTE_ARRAY
        data.extend_from_slice(&0x0001u16.to_be_bytes()); // name "n"
        data.push(b'n');
        data.extend_from_slice(&(-1i32).to_be_bytes());
        let mut cur = Cursor::new(data);
        let err = NbtTree::read_from(&mut cur).unwrap_err();
        assert!(matches!(err, NbtError::ReadNegativeLength));
    }

    #[test]
    fn invalid_list_type_errors() {
        let mut data = vec![0x0A, 0x00, 0x00];
        data.push(0x09); // TAG_LIST
        data.extend_from_slice(&0x0001u16.to_be_bytes());
        data.push(b'l');
        data.push(0x0E); // value_type 14 > 13
        data.extend_from_slice(&0i32.to_be_bytes());
        let mut cur = Cursor::new(data);
        let err = NbtTree::read_from(&mut cur).unwrap_err();
        assert!(matches!(err, NbtError::ReadInvalidValueType));
    }

    #[test]
    fn eof_mid_value_errors() {
        let mut cur = Cursor::new(vec![0x0A, 0x00, 0x00, 0x03, 0x00, 0x01, b'x']); // int truncado
        let err = NbtTree::read_from(&mut cur).unwrap_err();
        assert!(matches!(err, NbtError::EndOfStream));
    }

    #[test]
    fn mutf8_nul_round_trip() {
        // 0xC0 0x80 = U+0000 en MUTF-8; UTF-8 plano de C# lo preserva
        let mut s = TagNodeString::new("a");
        s.data_mut().push('\0');
        s.data_mut().push('b');
        let node = TagNode::Str(s);
        let mut root = TagNodeCompound::new();
        root.insert("k", node);
        let tree = NbtTree::with_root(root, "r");
        let mut buf = Vec::new();
        tree.write_to(&mut buf).unwrap();
        let mut cur = Cursor::new(buf);
        let back = NbtTree::read_from(&mut cur).unwrap();
        assert_eq!(back.root().unwrap().get("k").unwrap(), &TagNode::Str(TagNodeString::new("a\0b")));
    }

    #[test]
    fn corpus_level_dat_round_trip() {
        // level.dat 1.6.4: root(name="") con 1 tag COMPOUND "Data" (24 entries).
        // NBTUtil --printtree: "level.dat [1 entries]" → "Data: 24 entries".
        let path = corpus("substrate-data/1_6_4-survival/level.dat");
        if !path.exists() {
            return; // corpus opcional
        }
        let file = std::fs::File::open(&path).unwrap();
        let mut gz = flate2::read::GzDecoder::new(file);
        let tree = NbtTree::read_from(&mut gz).unwrap();
        assert_eq!(tree.name(), "");
        let root = tree.root().unwrap();
        assert_eq!(root.len(), 1);
        let data = root.get("Data").unwrap().as_compound().unwrap();
        assert!(data.len() >= 20);

        // re-escritura + re-lectura → árbol idéntico (paridad semántica)
        let mut buf = Vec::new();
        tree.write_to(&mut buf).unwrap();
        let mut cur = Cursor::new(buf);
        let back = NbtTree::read_from(&mut cur).unwrap();
        assert_eq!(back.name(), "");
        assert_eq!(back.root(), tree.root());
    }

    #[test]
    fn corpus_cross_check_fastnbt() {
        // oráculo cruzado: fastnbt parsea el mismo level.dat; ambas raíces
        // deben tener el mismo número de entradas de primer nivel.
        let path = corpus("substrate-data/1_6_4-survival/level.dat");
        if !path.exists() {
            return;
        }
        let file = std::fs::File::open(&path).unwrap();
        let mut gz = flate2::read::GzDecoder::new(file);
        let mut raw = Vec::new();
        gz.read_to_end(&mut raw).unwrap();
        let tree = NbtTree::read_from(&mut std::io::Cursor::new(&raw)).unwrap();

        let value: fastnbt::Value =
            fastnbt::from_reader(&mut std::io::Cursor::new(raw)).unwrap();
        let fc = match value {
            fastnbt::Value::Compound(c) => c,
            _ => panic!("esperaba compound"),
        };
        assert_eq!(tree.root().unwrap().len(), fc.len());
    }
}