// Wrapper fino sobre `invoke` — un comando por función, snake_case→camelCase.
import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  ArrayData,
  ChildPage,
  NodeMeta,
  OpenResult,
  ReplTag,
  RuleJson,
} from "./types";

export const appInfo = () => invoke<AppInfo>("app_info");

export const openPaths = (paths: string[]) => invoke<OpenResult>("open_paths", { paths });

/** `MainForm.OpenMinecraftDirectory` — resuelve `$HOME/.minecraft/saves`
 *  (fallback XDG data); `null` si ninguno existe → camino de fallo upstream. */
export const minecraftSaveDir = () => invoke<string | null>("minecraft_save_dir");

/** `MainForm._menuItemOpenInExplorer_Click` — `xdg-open` del directorio. */
export const openInExplorer = (id: number) => invoke<void>("open_in_explorer", { id });

/** `About.linkLabel1_LinkClicked` — abre la URL del proyecto (sólo https). */
export const openExternal = (target: string) => invoke<void>("open_external", { target });

/** `MainForm.MainForm_Closing` — persiste recents (antes de confirmar). */
export const saveSettings = () => invoke<void>("save_settings");

export const getChildren = (parent: number, offset = 0, limit = 0) =>
  invoke<ChildPage>("get_children", { parent, offset, limit });

export const getNode = (id: number) => invoke<NodeMeta>("get_node", { id });

export const nodeDisplay = (id: number) => invoke<string>("node_display", { id });

export const expandNode = (id: number) => invoke<NodeMeta[]>("expand_node", { id });

export const collapseNode = (id: number) => invoke<boolean>("collapse_node", { id });

export const expandTree = (id: number) => invoke<void>("expand_tree", { id });

export const refreshNode = (id: number) => invoke<boolean>("refresh_node", { id });

export const saveAll = () => invoke<void>("save_all");

export const checkModifications = () => invoke<boolean>("check_modifications");

export const readText = (id: number) => invoke<string>("read_text", { id });

export const recentFiles = () => invoke<string[]>("recent_files");

export const recentDirs = () => invoke<string[]>("recent_dirs");

// -- editing (3b) -----------------------------------------------------------

export const readValue = (id: number) => invoke<string>("read_value", { id });

export const setName = (id: number, name: string) =>
  invoke<boolean>("set_name", { id, name });

export const setValue = (id: number, value: string) =>
  invoke<boolean>("set_value", { id, value });

export const setString = (id: number, value: string) =>
  invoke<boolean>("set_string", { id, value });

export const createTag = (parent: number, tagType: number, name?: string, size?: number) =>
  invoke<NodeMeta>("create_tag", { parent, tagType, name: name ?? null, size: size ?? null });

export const deleteNodes = (ids: number[]) => invoke<number>("delete_nodes", { ids });

export const moveNode = (id: number, offset: number) =>
  invoke<boolean>("move_node", { id, offset });

export const copyNode = (id: number) => invoke<void>("copy_node", { id });

export const cutNode = (id: number) => invoke<void>("cut_node", { id });

export const pasteInto = (parent: number) => invoke<boolean>("paste_into", { parent });

export const startupPaths = () => invoke<string[]>("startup_paths");

// -- hex editor (3c) ---------------------------------------------------------

export const readArray = (id: number) => invoke<ArrayData>("read_array", { id });

export const setArray = (id: number, bytes: number[]) =>
  invoke<boolean>("set_array", { id, bytes });

/** `HexEditor.ImportRaw` — lectura completa de un fichero. */
export const readFileBytes = (path: string) => invoke<number[]>("read_file_bytes", { path });

/** `HexEditor.ExportRaw`/`ExportText` — crea/trunca el fichero. */
export const writeFileBytes = (path: string, bytes: number[]) =>
  invoke<void>("write_file_bytes", { path, bytes });

// -- find / replace / chunk finder (3d) --------------------------------------

/** `MainForm.SearchNode` (Find dialog OK) — crea la sesión name/value + 1er match. */
export const searchStart = (root: number, name: string, value: string) =>
  invoke<number | null>("search_start", { root, name, value });

/** `MainForm.SearchNextNode` — avanza la sesión name/value. */
export const searchNext = () => invoke<number | null>("search_next");

/** `FindReplace._buttonFind_Click` — crea sesión de reglas si no hay + siguiente match. */
export const ruleFind = (root: number, rule: RuleJson) =>
  invoke<number | null>("rule_find", { root, rule });

/** `FindReplace.ReplaceCurrent` — replace del último match descubierto. */
export const replaceCurrent = (rule: RuleJson, repls: ReplTag[], deleteMatched: boolean) =>
  invoke<boolean>("replace_current", { rule, repls, deleteMatched });

/** `FindReplace._buttonReplaceAll_Click` — replace de todos los matches. */
export const replaceAll = (
  root: number,
  rule: RuleJson,
  repls: ReplTag[],
  deleteMatched: boolean,
) => invoke<number>("replace_all", { root, rule, repls, deleteMatched });

/** `FindBlock.Search` — primer chunk con las coords dadas. */
export const findChunk = (
  root: number,
  regionX: number,
  regionZ: number,
  localX: number,
  localZ: number,
) => invoke<number | null>("find_chunk", { root, regionX, regionZ, localX, localZ });

/** Reveal: expande los ancestros de `id` (+ el nodo si `expandSelf`). */
export const expandAncestors = (id: number, expandSelf: boolean) =>
  invoke<void>("expand_ancestors", { id, expandSelf });

/** Cancela las sesiones de búsqueda (CancelSearchForm). */
export const searchCancel = () => invoke<void>("search_cancel");

/** `FindReplace.Reset` — nulla sólo la sesión de reglas (cambio de scope / cerrar form). */
export const ruleReset = () => invoke<void>("rule_reset");