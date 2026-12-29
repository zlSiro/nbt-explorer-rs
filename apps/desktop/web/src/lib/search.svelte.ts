// Orquestación de Find/Replace + Chunk Finder (Fase 3d) — port del cableado
// `MainForm.SearchNode/SearchNextNode` + `FindReplace` + `FindBlock`.
//
// `.svelte.ts` porque los runes `$state` fuera de componente lo exigen
// (gotcha de Svelte 5, ver bitácora 3a). El estado interno de los forms
// complejos (árbol de reglas, árbol de reemplazo, coords del chunk finder)
// vive en sus componentes; aquí sólo qué form está abierto, la sesión
// name/value activa (gating de Find Next) y los mensajes de resultado.

import { app, rebuildVisible, select } from "./app.svelte";
import * as ipc from "./ipc";
import { selectedId } from "./editing.svelte";
import { CAP } from "./types";

/** Form de búsqueda abierto (null = ninguno). `root` = nodo con cap SEARCH
 *  sobre el que corre la búsqueda (la selección al abrir el form). */
export type SearchDialog =
  | { kind: "find"; root: number }
  | { kind: "chunkfinder"; root: number }
  | { kind: "findreplace"; root: number };

export const search = $state<{
  dialog: SearchDialog | null;
  /** Sesión name/value activa (`MainForm._searchState != null`): Find Next
   *  avanza en vez de abrir el dialog; Find Next menu es no-op si false. */
  nvActive: boolean;
  /** Mensaje de resultado (MessageBox upstream: "End of results",
   *  "Chunk not found.", …). Se muestra como toast y se auto-limpia. */
  message: string | null;
}>({ dialog: null, nvActive: false, message: null });

/** Mensaje modal-equivalente (MessageBox.Show). Auto-limpia a los 4s. */
export function showMessage(msg: string) {
  search.message = msg;
  queueMicrotask(() => {
    // sólo limpia si el mensaje sigue siendo éste (evita pisar uno nuevo)
    setTimeout(() => {
      if (search.message === msg) search.message = null;
    }, 4000);
  });
}

/** Reveal de un nodo encontrado: expande ancestros en el árbol vivo (la
 *  búsqueda corrió sobre un clone), reconstruye visible, selecciona y pide
 *  scroll. `expandSelf` = `ExpandSelectedNode` (descubrimiento por reglas);
 *  `false` = sólo `SelectNode` (name/value). */
export async function revealNode(id: number, expandSelf: boolean) {
  await ipc.expandAncestors(id, expandSelf);
  await rebuildVisible();
  select(id, false, false);
  app.revealTarget = { id, nonce: (app.revealTarget?.nonce ?? 0) + 1 };
}

/** Gate de cap SEARCH sobre la selección (upstream `CanSearchNode`). */
function canSearch(): boolean {
  const id = selectedId();
  if (id === undefined) return false;
  const m = app.nodes.get(id);
  return m !== undefined && (m.caps & CAP.SEARCH) !== 0;
}

// -- name/value (MainForm Find) ----------------------------------------------

/** `MainForm.SearchNode` (menú Find...): abre el dialog Find con la selección
 *  como root (gatea SEARCH cap). */
export function openFindDialog() {
  if (!canSearch()) return;
  const id = selectedId();
  if (id === undefined) return;
  search.dialog = { kind: "find", root: id };
}

/** Find dialog OK → `search_start` (crea sesión + primer match). */
export async function doFind(root: number, name: string, value: string) {
  const found = await ipc.searchStart(root, name, value);
  if (found !== null) {
    search.nvActive = true;
    search.dialog = null;
    await revealNode(found, false);
  } else {
    search.nvActive = false;
    showMessage("End of results");
  }
}

/** Menú Find Next (`SearchNextNode`): avanza la sesión; no-op si no hay. */
export async function doFindNext() {
  if (!search.nvActive) return;
  const found = await ipc.searchNext();
  if (found !== null) {
    await revealNode(found, false);
  } else {
    search.nvActive = false;
    showMessage("End of results");
  }
}

/** Toolbar "Find / Find Next" (`_buttonFindNext_Click`): si hay sesión →
 *  siguiente; si no → abre el dialog Find. */
export async function findNextOrOpen() {
  if (search.nvActive) await doFindNext();
  else openFindDialog();
}

// -- chunk finder (FindBlock) -------------------------------------------------

/** Menú Chunk Finder...: abre el dialog con la selección como root. */
export function openChunkFinder() {
  if (!canSearch()) return;
  const id = selectedId();
  if (id === undefined) return;
  search.dialog = { kind: "chunkfinder", root: id };
}

/** FindBlock OK con resultado → SelectNode + ExpandSelectedNode + ScrollNode;
 *  sin resultado → "Chunk not found.". */
export async function doFindChunk(
  root: number,
  regionX: number,
  regionZ: number,
  localX: number,
  localZ: number,
) {
  const found = await ipc.findChunk(root, regionX, regionZ, localX, localZ);
  search.dialog = null;
  if (found !== null) {
    await revealNode(found, true);
  } else {
    showMessage("Chunk not found.");
  }
}

// -- find/replace (FindReplace) ----------------------------------------------

/** Menú Replace... (`replaceToolStripMenuItem_Click`): abre el form
 *  (upstream no-modal; aquí modal) con la selección como scope inicial. */
export function openFindReplace() {
  if (!canSearch()) return;
  const id = selectedId();
  if (id === undefined) return;
  search.dialog = { kind: "findreplace", root: id };
}

/** Cancel/cerrar el dialog de búsqueda activo + limpiar sesión name/value. */
export function closeSearchDialog() {
  search.dialog = null;
}

/** Reset completo (cambio de scope / open): cancela sesiones + cierra dialog. */
export function resetSearch() {
  search.dialog = null;
  search.nvActive = false;
  search.message = null;
  void ipc.searchCancel();
}
