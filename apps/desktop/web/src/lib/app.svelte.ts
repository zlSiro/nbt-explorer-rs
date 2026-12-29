// Estado global de la app (runes) — árbol visible, selección, expand/collapse.
import { getChildren, expandNode, collapseNode } from "./ipc";
import type { NodeMeta } from "./types";

/** Fila visible del árbol (aplanada con profundidad). */
export interface VisibleRow {
  meta: NodeMeta;
  depth: number;
}

/** Filas renderizables (ids visibles con meta cacheada). */
const rows = $derived.by(() => {
  const out: VisibleRow[] = [];
  for (const id of app.visible) {
    const meta = app.nodes.get(id);
    if (meta) out.push({ meta, depth: meta.depth });
  }
  return out;
});

/** Acceso reactivo a `rows` (un `$derived` exportado debe ser función). */
export function getRows(): VisibleRow[] {
  return rows;
}

export const app = $state<{
  /** id → meta (cache de nodos vistos). */
  nodes: Map<number, NodeMeta>;
  /** ids visibles (aplanados, pre-order). */
  visible: number[];
  /** selección (ids). */
  selection: Set<number>;
  /** anchor para shift-select. */
  anchor: number | null;
  /** hay árbol abierto. */
  hasTree: boolean;
  /** modified (check_modifications). */
  modified: boolean;
  /** Petición de scroll a un nodo (reveal de búsqueda, 3d): el TreeView
   *  observa `nonce` y hace scrollIntoView de la fila `id`. */
  revealTarget: { id: number; nonce: number } | null;
}>({
  nodes: new Map(),
  visible: [],
  selection: new Set(),
  anchor: null,
  hasTree: false,
  modified: false,
  revealTarget: null,
});

/** Cacha una meta y la fusiona. */
export function cacheMeta(meta: NodeMeta) {
  app.nodes.set(meta.id, meta);
}

export function cacheMetas(metas: NodeMeta[]) {
  for (const m of metas) app.nodes.set(m.id, m);
}

/** Reconstruye `visible` desde los hijos del root (el root sintético id 0 no
 *  se renderiza, como el `RootDataNode` vacío del MainForm 2.8.0). */
export async function rebuildVisible() {
  const rows: number[] = [];
  async function walk(id: number) {
    rows.push(id);
    const meta = app.nodes.get(id);
    if (meta && meta.expanded) {
      const page = await getChildren(id);
      cacheMetas(page.items);
      for (const child of page.items) {
        await walk(child.id);
      }
    }
  }
  const root = await getChildren(0);
  cacheMetas(root.items);
  for (const child of root.items) {
    await walk(child.id);
  }
  app.visible = rows;
}

/** Toggle expand/collapse de un nodo + reconstruye visible. */
export async function toggleExpand(id: number) {
  const meta = app.nodes.get(id);
  if (!meta) return;
  if (meta.expanded) {
    const ok = await collapseNode(id);
    if (ok) {
      meta.expanded = false;
      cacheMeta(meta);
      await rebuildVisible();
    }
  } else {
    const children = await expandNode(id);
    cacheMetas(children);
    meta.expanded = true;
    cacheMeta(meta);
    await rebuildVisible();
  }
}

/** Selecciona un id (con anchor/ctrl/shift). */
export function select(id: number, ctrl: boolean, shift: boolean) {
  if (shift && app.anchor !== null) {
    // rango entre anchor y id (en visible)
    const a = app.visible.indexOf(app.anchor);
    const b = app.visible.indexOf(id);
    if (a >= 0 && b >= 0) {
      const [lo, hi] = a < b ? [a, b] : [b, a];
      if (!ctrl) app.selection.clear();
      for (let i = lo; i <= hi; i++) app.selection.add(app.visible[i]);
      app.selection = new Set(app.selection);
      return;
    }
  }
  if (ctrl) {
    if (app.selection.has(id)) app.selection.delete(id);
    else app.selection.add(id);
    app.selection = new Set(app.selection);
    app.anchor = id;
  } else {
    app.selection = new Set([id]);
    app.anchor = id;
  }
}

/** Abre paths (reset del árbol). */
export function resetTree() {
  app.nodes = new Map();
  app.visible = [];
  app.selection = new Set();
  app.anchor = null;
  app.hasTree = false;
  app.modified = false;
}