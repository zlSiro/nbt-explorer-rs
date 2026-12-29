//! Jerarquía de excepciones del port.
//!
//! Port de:
//! - `Substrate.Nbt.NBTException` (MSG_GZIP_ENDOFSTREAM, MSG_READ_NEG, MSG_READ_TYPE) + `InvalidNBTObjectException`/`InvalidTagException`/`InvalidValueException`
//! - `Substrate.Core.NbtIOException` (mensajes de NBTFile/RegionFile)
//! - `Substrate.Nbt.NbtVerifier` (InvalidTagType/InvalidTagValue vía eventos → en Rust: resultado)

use thiserror::Error;

/// Port de `Substrate.Nbt.NBTException` y compañía.
#[derive(Debug, Error)]
pub enum NbtError {
    /// `NBTException.MSG_GZIP_ENDOFSTREAM` — "Gzip Error: Unexpected end of stream"
    #[error("Gzip Error: Unexpected end of stream")]
    EndOfStream,

    /// `NBTException.MSG_READ_NEG` — "Read Error: Negative length"
    #[error("Read Error: Negative length")]
    ReadNegativeLength,

    /// `NBTException.MSG_READ_TYPE` — "Read Error: Invalid value type"
    #[error("Read Error: Invalid value type")]
    ReadInvalidValueType,

    /// `NbtIOException("Failed to open compressed NBT data stream for input.", …)`
    #[error("Failed to open compressed NBT data stream for input.")]
    NbtInputStream,

    /// `NbtIOException("Failed to write out NBT data stream.", …)`
    #[error("Failed to write out NBT data stream.")]
    NbtWriteStream,

    /// `NbtIOException("Failed to open NBT data stream for output.", …)`
    #[error("Failed to open NBT data stream for output.")]
    NbtOutputStream,

    /// `InvalidNBTObjectException`
    #[error("Invalid NBT object")]
    InvalidNbtObject,

    /// `InvalidTagException`
    #[error("Invalid tag")]
    InvalidTag,

    /// `InvalidValueException`
    #[error("Invalid value")]
    InvalidValue,

    /// Excepción genérica (`new NBTException(msg)`)
    #[error("{0}")]
    Message(String),

    /// Error de E/S subyacente (FileStream, streams de compresión, …)
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl NbtError {
    /// Mensaje genérico, equivalente a `new NBTException(msg)`.
    pub fn msg(msg: impl Into<String>) -> Self {
        NbtError::Message(msg.into())
    }
}

pub type Result<T> = std::result::Result<T, NbtError>;