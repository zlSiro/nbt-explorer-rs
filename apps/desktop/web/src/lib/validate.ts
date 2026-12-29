// Validación de los forms de edición — port de los métodos `Validate*Input`
// de NBTExplorer.Windows (EditValue / EditName / EditString / CreateNode).
//
// Los mensajes son **byte-idénticos** a los user_strings de NBTExplorer.exe
// 2.8.0 (literals 0x700038da..0x70003b50, ver analysis/dumps):
// - EditValue.ValidateValueInput: FormatException → "formatted incorrectly";
//   OverflowException → "outside the acceptable range".
// - EditName.ValidateNameInput / CreateNodeForm: "nonempty name" + "Duplicate".
// - CreateNodeForm.ValidateSizeInput: Int32.TryParse → "valid integer value".
//
// La semántica de parseo espeja `nbt_core::tree::node::parse_value` (que a su
// vez portea los `Xxx.TryParse` de NBTModel): trim, signo opcional, cultura
// invariante (punto decimal).

export const MSG_FORMAT = "The value is formatted incorrectly for the given type.";
export const MSG_RANGE = "The value is outside the acceptable range for the given type.";
export const MSG_NONEMPTY = "You must provide a nonempty name.";
export const MSG_DUPLICATE = "Duplicate name provided.";
export const MSG_SIZE = "Size must be a valid integer value.";

export type Validation = { ok: true } | { ok: false; msg: string };

const OK: Validation = { ok: true };
const err = (msg: string): Validation => ({ ok: false, msg });

/** Kinds numéricos editables con EditValue (NodeMeta.kind). */
const INT_KINDS = new Set(["Byte", "Short", "Int", "Long"]);
const FLOAT_KINDS = new Set(["Float", "Double"]);

/// Límites por kind (inclusive). Byte parsea como **sbyte** y castea a byte
/// (`unchecked((byte)sbyte.Parse(...))` en EditValue.cs) → rango -128..127.
const INT_BOUNDS: Record<string, [bigint, bigint]> = {
  Byte: [-128n, 127n],
  Short: [-32768n, 32767n],
  Int: [-2147483648n, 2147483647n],
  Long: [-9223372036854775808n, 9223372036854775807n],
};
const F32_MAX = 3.4028234663852886e38;

// Gramática de Rust `f64::from_str` (espejo de lo que acepta `parse_value`):
// [+-]? ( NaN | inf | infinity | dígitos [. dígitos]? [e[+-]dígitos]? | . dígitos [e[+-]dígitos]? )
// NaN/inf/infinity case-insensitive. .NET además acepta "INF"/"INFINITY".
const FLOAT_RE = /^[+-]?(?:(?:nan|inf|infinity)|\d+\.?\d*(?:e[+-]?\d+)?|\.\d+(?:e[+-]?\d+)?)$/i;
const INT_RE = /^[+-]?\d+$/;

/**
 * `EditValue.ValidateValueInput` — distingue formato vs rango como .NET
 * (FormatException vs OverflowException). `kind` = NodeMeta.kind.
 */
export function validateValue(kind: string, text: string): Validation {
  const v = text.trim();
  if (INT_KINDS.has(kind)) {
    if (!INT_RE.test(v)) return err(MSG_FORMAT);
    const [lo, hi] = INT_BOUNDS[kind];
    const n = BigInt(v);
    if (n < lo || n > hi) return err(MSG_RANGE);
    return OK;
  }
  if (FLOAT_KINDS.has(kind)) {
    if (!FLOAT_RE.test(v)) return err(MSG_FORMAT);
    const n = Number(v);
    // Overflow: .NET lanza OverflowException si el valor excede el tipo
    // (Rust devuelve ±inf sin error). NaN/inf literales son válidos.
    if (!Number.isFinite(n) && !/^[+-]?(nan|inf|infinity)$/i.test(v)) return err(MSG_RANGE);
    if (kind === "Float" && Number.isFinite(n) && Math.abs(n) > F32_MAX) return err(MSG_RANGE);
    return OK;
  }
  // Str y el resto: sin validación (EditString asigna directo; arrays → 3c).
  return OK;
}

/**
 * `EditName.ValidateNameInput` / `CreateNodeForm.ValidateNameInput` —
 * trim + nonempty (salvo AllowEmpty) + no duplicado (salvo que sea el
 * nombre original, en rename).
 */
export function validateName(
  text: string,
  opts: { allowEmpty?: boolean; original?: string; siblings?: string[] } = {},
): Validation {
  const v = text.trim();
  if (v.length === 0 && !opts.allowEmpty) return err(MSG_NONEMPTY);
  if (opts.siblings && opts.original !== v && opts.siblings.includes(v)) {
    return err(MSG_DUPLICATE);
  }
  return OK;
}

/**
 * `CreateNodeForm.ValidateSizeInput` — `Int32.TryParse` (signo opcional,
 * trim) y luego `Math.Max(0, size)`. Devuelve el tamaño clampeado.
 */
export function validateSize(text: string): Validation & { size?: number } {
  const v = text.trim();
  if (!/^[+-]?\d+$/.test(v)) return err(MSG_SIZE);
  const n = Number(v);
  if (!Number.isSafeInteger(n) || n < -2147483648 || n > 2147483647) return err(MSG_SIZE);
  return { ok: true, size: Math.max(0, n) };
}