// Orquestación de los editores (Fase 3b) — port del cableado
// `FormRegistry`/`FormHandlers`/`NodeTreeController` (EditValue, EditString,
// EditName, CreateNodeForm) sobre el IPC existente.
//
// Seam upstream:
// - `Tag*DataNode.EditNode` → EditValue (escalares numéricos) / EditString
//   (TagString) / HexEditor (arrays → Fase 3c).
// - `TagDataNode.RenameNode` → EditName (nombres de tag, restringidos por
//   `TagNamesInUse` del padre).
// - `NbtFileDataNode.RenameNode` → EditString con AllowEmpty (nombre del
//   árbol raíz; solo con `_tree != null` = expandido).
// - `Tag*DataNode.CreateNode` → CreateNodeForm (nombre + size de arrays) en
//   contenedores nombrados; **sin form** en listas (tag default directo).
//
// `.svelte.ts` porque los runes `$state` fuera de componente lo exigen
// (gotcha de Svelte 5, ver bitácora 3a).

import { app, cacheMeta, rebuildVisible } from "./app.svelte";
import * as ipc from "./ipc";
import type { NodeMeta } from "./types";
import { validateName, validateSize, validateValue } from "./validate";

/** Estado del form abierto (null = ninguno). */
export type EditorState =
  | { kind: "value"; id: number; meta: NodeMeta; initial: string }
  | { kind: "string"; id: number; meta: NodeMeta; initial: string }
  | { kind: "name"; id: number; meta: NodeMeta; initial: string; siblings: string[] }
  | { kind: "file-root"; id: number; meta: NodeMeta; initial: string }
  | { kind: "create"; parent: number; meta: NodeMeta; tagType: number; siblings: string[] }
  | {
      kind: "hex";
      id: number;
      meta: NodeMeta;
      /** `ByteArrayFormData.NodeName` (título "Editing: <name>"). */
      initial: string;
      /** `ByteArrayFormData.Data` (bytes LE del tag). */
      bytes: number[];
      /** `ByteArrayFormData.BytesPerElement` (1/2/4/8). */
      bytesPerElem: number;
    };

export const editor = $state<{
  current: EditorState | null;
  /** Mensaje de validación (equivalente al MessageBox upstream; se muestra
   *  dentro del form y este queda abierto). */
  error: string | null;
}>({ current: null, error: null });

/** Kinds numéricos con EditValue. */
const NUMERIC = new Set(["Byte", "Short", "Int", "Long", "Float", "Double"]);
/** Kinds de fichero cuyo RenameNode renombra el árbol raíz. */
const FILE_KINDS = new Set(["NbtFile", "Schematic"]);
/** Arrays con HexEditor (`Tag*DataNode.EditNode` → `Edit*HexValue`). */
const HEX_ARRAYS = new Set(["ByteArray", "IntArray", "ShortArray", "LongArray"]);

export function selectedId(): number | undefined {
  return [...app.selection][0];
}

export function closeEditor() {
  editor.current = null;
  editor.error = null;
}

/** Refresca modified + árbol tras una mutación exitosa. */
async function afterMutation() {
  app.modified = await ipc.checkModifications();
}

/** Nombres de los hijos de `parentId` (TagNamesInUse del contenedor). */
async function siblingNames(parentId: number, excludeId?: number): Promise<string[]> {
  const page = await ipc.getChildren(parentId);
  return page.items
    .filter((m) => m.id !== excludeId && m.name !== null)
    .map((m) => m.name as string);
}

// -- abrir -------------------------------------------------------------------

/** `EditNode` (toolbar/menú/contexto: Edit Value). */
export async function openEdit(id: number) {
  const meta = app.nodes.get(id);
  if (!meta) return;
  if (NUMERIC.has(meta.kind)) {
    const initial = await ipc.readValue(id);
    editor.current = { kind: "value", id, meta, initial };
    editor.error = null;
  } else if (meta.kind === "Str") {
    // TagStringDataNode.EditNode → EditStringValue → form EditString.
    const initial = await ipc.readValue(id);
    editor.current = { kind: "string", id, meta, initial };
    editor.error = null;
  } else if (HEX_ARRAYS.has(meta.kind)) {
    // Tag*DataNode.EditNode → Edit*HexValue → HexEditor (ByteArrayFormData:
    // NodeName + Data LE + BytesPerElement). CIL shipped 0x06000173-0x06000176.
    const d = await ipc.readArray(id);
    editor.current = {
      kind: "hex",
      id,
      meta,
      initial: meta.name ?? "",
      bytes: d.bytes,
      bytesPerElem: d.bytesPerElem,
    };
    editor.error = null;
  }
  // Ficheros/contenedores → sin Edit (CanEditNode false).
}

/** `RenameNode` (toolbar/menú/contexto: Rename). */
export async function openRename(id: number) {
  const meta = app.nodes.get(id);
  if (!meta) return;
  if (FILE_KINDS.has(meta.kind)) {
    // NbtFileDataNode.CanRenameNode = `_tree != null` (expandido).
    if (!meta.expanded) return;
    const initial = await ipc.readValue(id);
    editor.current = { kind: "file-root", id, meta, initial };
    editor.error = null;
    return;
  }
  if (meta.parent === null) return;
  const siblings = await siblingNames(meta.parent, id);
  editor.current = {
    kind: "name",
    id,
    meta,
    initial: meta.name ?? "",
    siblings,
  };
  editor.error = null;
}

/** `CreateNode(type)` (toolbar Add Tag ×12). */
export async function openCreate(tagType: number) {
  const id = selectedId();
  if (id === undefined) return;
  const meta = app.nodes.get(id);
  if (!meta) return;
  // CanCreateTag(type): bit del mask (List por ValueType, fichero expandido,
  // RegionChunk nunca, …).
  if ((meta.createMask & (1 << tagType)) === 0) return;
  if (meta.kind === "List") {
    // TagListDataNode.CreateNode: sin form → tag default directo.
    const res = await ipc.createTag(id, tagType);
    cacheMeta(res);
    await rebuildVisible();
    await afterMutation();
    return;
  }
  const siblings = await siblingNames(id);
  editor.current = { kind: "create", parent: id, meta, tagType, siblings };
  editor.error = null;
}

// -- aplicar -----------------------------------------------------------------

/** EditValue OK → `set_value` (backend re-parsea con `parse_value`). */
export async function applyValue(text: string) {
  const ed = editor.current;
  if (!ed || ed.kind !== "value") return;
  const v = validateValue(ed.meta.kind, text);
  if (!v.ok) {
    editor.error = v.msg;
    return;
  }
  const ok = await ipc.setValue(ed.id, text);
  if (!ok) {
    editor.error = "The value is formatted incorrectly for the given type.";
    return;
  }
  await refreshNode(ed.id);
  closeEditor();
}

/** EditString OK → `set_string` (upstream: trim al aplicar). */
export async function applyString(text: string) {
  const ed = editor.current;
  if (!ed || ed.kind !== "string") return;
  const ok = await ipc.setString(ed.id, text.trim());
  if (!ok) {
    editor.error = "Could not update the string value.";
    return;
  }
  await refreshNode(ed.id);
  closeEditor();
}

/**
 * HexEditor OK → `set_array`. El handler upstream
 * (`EditByteArrayHandler`) sólo aplica si `DialogResult.OK && Modified`; sin
 * cambios cierra sin tocar el tag (ni `IsDataModified`).
 */
export async function applyHex(bytes: number[], modified: boolean) {
  const ed = editor.current;
  if (!ed || ed.kind !== "hex") return;
  if (!modified) {
    closeEditor();
    return;
  }
  const ok = await ipc.setArray(ed.id, bytes);
  if (!ok) {
    editor.error = "Could not update the array value.";
    return;
  }
  await refreshNode(ed.id);
  closeEditor();
}

/** EditName OK → `set_name` (tag). Solo si cambió (IsModified upstream). */
export async function applyName(text: string) {
  const ed = editor.current;
  if (!ed || ed.kind !== "name") return;
  const v = validateName(text, { siblings: ed.siblings, original: ed.initial });
  if (!v.ok) {
    editor.error = v.msg;
    return;
  }
  const name = text.trim();
  if (name === ed.initial) {
    closeEditor(); // sin cambio → no-op (RenameTagHandler: IsModified)
    return;
  }
  const ok = await ipc.setName(ed.id, name);
  if (!ok) {
    editor.error = "Duplicate name provided.";
    return;
  }
  await refreshNode(ed.id);
  closeEditor();
}

/** EditString (file-root) OK → `set_name` en el nodo fichero (root name). */
export async function applyFileRoot(text: string) {
  const ed = editor.current;
  if (!ed || ed.kind !== "file-root") return;
  // AllowEmpty = true; sin chequeo de duplicados (NbtFileDataNode.RenameNode).
  const name = text.trim();
  const ok = await ipc.setName(ed.id, name);
  if (!ok) {
    editor.error = "Could not rename the file root.";
    return;
  }
  await refreshNode(ed.id);
  closeEditor();
}

/** CreateNodeForm OK → `create_tag` con nombre + size. */
export async function applyCreate(name: string, sizeText: string) {
  const ed = editor.current;
  if (!ed || ed.kind !== "create") return;
  const nv = validateName(name, { siblings: ed.siblings });
  if (!nv.ok) {
    editor.error = nv.msg;
    return;
  }
  // Size solo para arrays (IsTagSizedType); el form lo deshabilita fuera.
  const sized = [7, 11, 13, 12].includes(ed.tagType); // ByteArray/IntArray/ShortArray/LongArray
  let size: number | undefined;
  if (sized) {
    const sv = validateSize(sizeText);
    if (!sv.ok) {
      editor.error = sv.msg;
      return;
    }
    size = sv.size;
  }
  const res = await ipc.createTag(ed.parent, ed.tagType, name.trim(), size);
  cacheMeta(res);
  await rebuildVisible();
  await afterMutation();
  closeEditor();
}

/** Re-cachear la meta de un nodo y reconstruir el árbol visible. */
async function refreshNode(id: number) {
  try {
    const meta = await ipc.getNode(id);
    cacheMeta(meta);
  } catch {
    // el nodo puede ya no existir (p.ej. tras un replace) — ignorar
  }
  await rebuildVisible();
  await afterMutation();
}