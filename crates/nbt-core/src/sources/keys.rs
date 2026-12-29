//! Port de `Substrate.Core.RegionKey` y `Substrate.Core.ChunkKey`.

/// `Substrate.Core.RegionKey` — coordenada de región (x, z).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RegionKey {
    rx: i32,
    rz: i32,
}

impl RegionKey {
    /// `new RegionKey(rx, rz)`.
    pub fn new(rx: i32, rz: i32) -> Self {
        Self { rx, rz }
    }

    /// `RegionKey.InvalidRegion` — `(int.MinValue, int.MinValue)`.
    pub const INVALID: Self = Self { rx: i32::MIN, rz: i32::MIN };

    pub fn x(&self) -> i32 {
        self.rx
    }

    pub fn z(&self) -> i32 {
        self.rz
    }

    pub fn is_invalid(&self) -> bool {
        self.rx == i32::MIN && self.rz == i32::MIN
    }
}

impl std::fmt::Display for RegionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}x, {}z)", self.rx, self.rz)
    }
}

/// `Substrate.Core.ChunkKey` — coordenada de chunk (cx, cz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChunkKey {
    cx: i32,
    cz: i32,
}

impl ChunkKey {
    /// `new ChunkKey(cx, cz)`.
    pub fn new(cx: i32, cz: i32) -> Self {
        Self { cx, cz }
    }

    pub fn x(&self) -> i32 {
        self.cx
    }

    pub fn z(&self) -> i32 {
        self.cz
    }
}

impl std::fmt::Display for ChunkKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.cx, self.cz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        let k = RegionKey::new(1, -2);
        assert_eq!(k.x(), 1);
        assert_eq!(k.z(), -2);
        assert!(!k.is_invalid());
        assert!(RegionKey::INVALID.is_invalid());
        assert_eq!(ChunkKey::new(3, 4).to_string(), "(3, 4)");
    }
}