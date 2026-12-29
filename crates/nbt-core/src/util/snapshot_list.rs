//! Port de `NBTExplorer.Utility.SnapshotList<T>` — lista con snapshots
//! (undo/redo de la GUI: `Begin()` antes de mutar, `End()` al confirmar,
//! `SnapshotState` = RAII guard).
//!
//! En C# es una `Collection<T>` con un `ProxyList` y pila de copias
//! (`_snapshot`, `_recycled`, `_snapshots`). Port: `Vec<T>` + pila de clones.
//! La GUI usa `SnapshotList<TagNode>` para el undo de listas.

/// Port de `SnapshotList<T>`.
#[derive(Debug, Clone)]
pub struct SnapshotList<T: Clone> {
    items: Vec<T>,
    snapshots: Vec<Vec<T>>,
}

impl<T: Clone> Default for SnapshotList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone> SnapshotList<T> {
    pub fn new() -> Self {
        Self { items: Vec::new(), snapshots: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self { items: Vec::with_capacity(capacity), snapshots: Vec::new() }
    }

    pub fn from_vec(items: Vec<T>) -> Self {
        Self { items, snapshots: Vec::new() }
    }

    /// `SnapshotList.Begin()` — copia el estado actual y devuelve el inner
    /// (mutable). Devuelve un [`SnapshotState`] que hace `End()` al droparse.
    pub fn begin(&mut self) -> SnapshotState<'_, T> {
        self.snapshots.push(self.items.clone());
        SnapshotState { list: self }
    }

    /// `SnapshotList.End()` — descarta el snapshot más reciente.
    pub fn end(&mut self) {
        self.snapshots.pop();
    }

    /// `_snapshots` — profundidad actual.
    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    /// Hay snapshot pendiente (undo disponible).
    pub fn has_snapshot(&self) -> bool {
        !self.snapshots.is_empty()
    }

    /// `Revert` (uso típico del undo en la GUI): vuelve al snapshot
    /// inmediatamente anterior sin descartar los más profundos.
    pub fn revert(&mut self) -> bool {
        if let Some(prev) = self.snapshots.pop() {
            self.items = prev;
            true
        } else {
            false
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn insert(&mut self, index: usize, item: T) {
        self.items.insert(index, item);
    }

    pub fn remove(&mut self, index: usize) -> Option<T> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    pub fn items(&self) -> &[T] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut Vec<T> {
        &mut self.items
    }

    /// `Clear` — vacía la lista (los snapshots quedan, como en C#:
    /// `Collection.Clear` no toca `_snapshot`).
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl<T: Clone> IntoIterator for SnapshotList<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

/// `SnapshotState<T>` — guard RAII (en C# `Dispose` → `End`).
pub struct SnapshotState<'a, T: Clone> {
    list: &'a mut SnapshotList<T>,
}

impl<T: Clone> Drop for SnapshotState<'_, T> {
    fn drop(&mut self) {
        self.list.end();
    }
}

impl<T: Clone> SnapshotState<'_, T> {
    /// Acceso mutable a los items dentro del snapshot (para mutar durante
    /// la transacción).
    pub fn items_mut(&mut self) -> &mut Vec<T> {
        self.list.items_mut()
    }
}