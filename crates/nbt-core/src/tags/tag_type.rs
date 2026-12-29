//! Port de `Substrate.Nbt.TagType` (`analysis/src/SubstrateCS/Source/Nbt/TagType.cs`).
//!
//! 14 valores: TAG_END (0) … TAG_LONG_ARRAY (12) + **TAG_SHORT_ARRAY (13)** (NON-STANDARD,
//! incluido por Minecraft moddeado). `Enum.GetValues(typeof(TagType)).GetUpperBound(0)` = 13,
//! que es el límite que valida `NbtTree.ReadList` (MSG_READ_TYPE).

/// Tipo de tag NBT (byte de cabecera en el formato binario).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u8)]
pub enum TagType {
    /// Un null tag; termina listas y compuestos.
    #[default]
    TagEnd = 0,
    /// Entero de 8 bits con signo.
    TagByte = 1,
    /// Entero de 16 bits con signo.
    TagShort = 2,
    /// Entero de 32 bits con signo.
    TagInt = 3,
    /// Entero de 64 bits con signo.
    TagLong = 4,
    /// Flotante de 32 bits (simple).
    TagFloat = 5,
    /// Flotante de 64 bits (doble).
    TagDouble = 6,
    /// Array de bytes **sin signo** (unsigned 8-bit).
    TagByteArray = 7,
    /// Cadena de texto.
    TagString = 8,
    /// Lista secuencial de tags del mismo tipo.
    TagList = 9,
    /// Almacén clave-valor de tags.
    TagCompound = 10,
    /// Array de enteros de 32 bits con signo.
    TagIntArray = 11,
    /// Array de enteros de 64 bits con signo.
    TagLongArray = 12,
    /// Array de enteros de 16 bits con signo. NON-STANDARD NBT.
    TagShortArray = 13,
}

impl TagType {
    /// Último valor definido (índice de `Enum.GetValues(...).GetUpperBound(0)`).
    pub const UPPER_BOUND: u8 = TagType::TagShortArray as u8;

    /// `Enum.IsDefined(typeof(TagType), v)`.
    pub const fn is_defined(v: u8) -> bool {
        v <= Self::UPPER_BOUND
    }

    /// Conversión desde el byte de cabecera (`(TagType)byte`).
    /// Devuelve `None` para valores > 13 (C# castea sin validar; el validador
    /// es `NbtTree::read_list`, que rechaza `> UPPER_BOUND` con MSG_READ_TYPE).
    pub const fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::TagEnd,
            1 => Self::TagByte,
            2 => Self::TagShort,
            3 => Self::TagInt,
            4 => Self::TagLong,
            5 => Self::TagFloat,
            6 => Self::TagDouble,
            7 => Self::TagByteArray,
            8 => Self::TagString,
            9 => Self::TagList,
            10 => Self::TagCompound,
            11 => Self::TagIntArray,
            12 => Self::TagLongArray,
            13 => Self::TagShortArray,
            _ => return None,
        })
    }

    /// Byte de cabecera (`(byte)tagType`).
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Nombre C# (`TAG_BYTE`, …) — para display/parseo de reglas de búsqueda.
    pub const fn name(self) -> &'static str {
        match self {
            Self::TagEnd => "TAG_END",
            Self::TagByte => "TAG_BYTE",
            Self::TagShort => "TAG_SHORT",
            Self::TagInt => "TAG_INT",
            Self::TagLong => "TAG_LONG",
            Self::TagFloat => "TAG_FLOAT",
            Self::TagDouble => "TAG_DOUBLE",
            Self::TagByteArray => "TAG_BYTE_ARRAY",
            Self::TagString => "TAG_STRING",
            Self::TagList => "TAG_LIST",
            Self::TagCompound => "TAG_COMPOUND",
            Self::TagIntArray => "TAG_INT_ARRAY",
            Self::TagLongArray => "TAG_LONG_ARRAY",
            Self::TagShortArray => "TAG_SHORT_ARRAY",
        }
    }
}

impl std::fmt::Display for TagType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}