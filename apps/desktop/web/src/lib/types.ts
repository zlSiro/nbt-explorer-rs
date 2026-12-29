// Proyección de un nodo del árbol (espejo de `meta::NodeMeta` en Rust).

export interface NodeMeta {
  id: number;
  kind: string;
  tagType: number | null;
  name: string | null;
  display: string;
  path: string;
  /** `NodePathName` (nombre de fichero / tag / índice en lista) — breadcrumb ExplorerBar. */
  pathName: string;
  parent: number | null;
  index: number;
  depth: number;
  childCount: number;
  hasChildren: boolean;
  expanded: boolean;
  modified: boolean;
  caps: number;
  /** Bit N = TagType N creatable (port de `CanCreateTag`). */
  createMask: number;
  icon: number;
}

export interface OpenResult {
  nodes: NodeMeta[];
  failures: string[];
}

/** `ByteArrayFormData` del HexEditor — bytes del tag (LE) + `BytesPerElement`. */
export interface ArrayData {
  bytes: number[];
  bytesPerElem: number;
}

export interface ChildPage {
  total: number;
  items: NodeMeta[];
}

export interface AppInfo {
  version: string;
  target: string;
}

// Caps (bits de NodeCapabilities) — espejo de `nbt_core::tree::NodeCapabilities`.
export const CAP = {
  CUT: 0x1,
  COPY: 0x2,
  PASTE_INTO: 0x4,
  RENAME: 0x8,
  EDIT: 0x10,
  DELETE: 0x20,
  CREATE_TAG: 0x40,
  SEARCH: 0x80,
  REORDER: 0x100,
  REFRESH: 0x200,
} as const;

// -- búsqueda (3d) -----------------------------------------------------------

/** Regla de búsqueda serializable (espejo de `search::RuleJson` en Rust).
 *  Grupos (`root`/`union`/`intersect`) usan `rules`; hojas usan
 *  `name`/`value`/`op` (string de display del dropdown de operadores). */
export interface RuleJson {
  kind: string;
  rules?: RuleJson[];
  name?: string;
  value?: string;
  op?: string;
}

/** Tag de reemplazo (espejo de `search::ReplTag`). Arrays: `bytes` LE;
 *  escalares/string: `value` (texto); list/compound: vacíos. */
export interface ReplTag {
  name: string;
  tagType: number;
  value?: string;
  bytes?: number[];
}

/** Operadores numéricos (display de `NumericOpStrings` shipped). */
export const NUMERIC_OPS = ["=", "!=", ">", "<", "ANY"] as const;
/** Operadores de string (display de `StringOpStrings` shipped). */
export const STRING_OPS = [
  "=",
  "!=",
  "Contains",
  "Does not Contain",
  "Begins With",
  "Ends With",
  "ANY",
] as const;
/** Operadores de wildcard (display de `WildcardOpStrings` shipped). */
export const WILDCARD_OPS = ["=", "!=", "ANY"] as const;

// TagType numérico (espejo de `nbt_core::tags::TagType`).
export const TAG_TYPE = {
  TagEnd: 0,
  TagByte: 1,
  TagShort: 2,
  TagInt: 3,
  TagLong: 4,
  TagFloat: 5,
  TagDouble: 6,
  TagByteArray: 7,
  TagString: 8,
  TagList: 9,
  TagCompound: 10,
  TagIntArray: 11,
  TagLongArray: 12,
  TagShortArray: 13,
} as const;