//! Port de `Substrate.Nbt` — modelo de datos NBT.

pub mod io;
pub mod json;
pub mod node;
pub mod schema;
pub mod tag_type;
pub mod verifier;

pub use io::NbtTree;
pub use node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
pub use tag_type::TagType;