// Formatos de datos del HexEditor (Fase 3c) — port fiel de
// `NBTExplorer.Windows.HexEditor.RawToText`/`TextToRaw` (EditHex.cs) +
// semántica .NET Framework que usan (BitConverter LE, TryParse, Split).
//
// CIL verificado (NBTExplorer.exe 2.8.0):
// - `RawToText(byte[], int)` 0x060002de: switch bytesPerElem 1/2/4/8 →
//   elementsPerLine 16/8/4/2 (default 1).
// - `RawToText(byte[], int, int)` 0x060002df: `StringBuilder.AppendLine()`
//   → **Environment.NewLine = "\r\n"** (Windows; wine también) + separador
//   `"  "` (2 espacios, lit 0x70003c7c); break si quedan < bytesPerElem
//   bytes (elemento parcial final ignorado).
// - `TextToRaw(string, int)` 0x060002e1: `Split(null, RemoveEmptyEntries)`
//   (blancos .NET) + `sbyte/short/int/long.TryParse` (NumberStyles.Integer:
//   signo + dígitos; **falla → el elemento queda 0**, pero cuenta para la
//   longitud) + `BitConverter.GetBytes` (LE).
// - `Encoding.UTF8.GetString` NO trima el BOM (deja U+FEFF; el token resultante
//   falla el parse → 0). `Encoding.UTF8.GetBytes` no emite BOM.

/** `Environment.NewLine` del binario shipped (Windows/.NET Framework). */
export const NEWLINE = "\r\n";

/** `char.IsWhiteSpace` (.NET): Unicode White_Space (NO incluye U+FEFF, a
 *  diferencia del `\s` de ECMAScript). */
export function isNetWhiteSpace(code: number): boolean {
  return (
    (code >= 0x09 && code <= 0x0d) ||
    code === 0x20 ||
    code === 0x85 ||
    code === 0xa0 ||
    code === 0x1680 ||
    (code >= 0x2000 && code <= 0x200a) ||
    code === 0x2028 ||
    code === 0x2029 ||
    code === 0x202f ||
    code === 0x205f ||
    code === 0x3000
  );
}

/** `string.Split(null as char[], StringSplitOptions.RemoveEmptyEntries)`. */
export function netSplit(text: string): string[] {
  const out: string[] = [];
  let cur = "";
  for (const ch of text) {
    if (isNetWhiteSpace(ch.codePointAt(0) as number)) {
      if (cur) out.push(cur);
      cur = "";
    } else {
      cur += ch;
    }
  }
  if (cur) out.push(cur);
  return out;
}

/**
 * `Xxx.TryParse(token, out v)` (NumberStyles.Integer): signo opcional + uno o
 * más dígitos decimales, rango checkeado. Overflow/out-of-range → null
 * (→ el elemento queda 0x00.. en TextToRaw). BigInt evita la precisión de
 * Number en dígitos largos (.NET devuelve false en overflow, no redondea).
 */
function netTryParse(token: string, min: bigint, max: bigint): bigint | null {
  if (!/^[+-]?[0-9]+$/.test(token)) return null;
  const v = BigInt(token);
  return v >= min && v <= max ? v : null;
}

/** `(sbyte)b` → número con signo. */
function toSbyte(b: number): number {
  return b < 0x80 ? b : b - 0x100;
}

/** `BitConverter.ToInt16/32/64` (little-endian, con signo). */
function readLe(bytes: Uint8Array, i: number, n: number): bigint {
  let v = 0n;
  for (let k = i + n - 1; k >= i; k--) v = (v << 8n) | BigInt(bytes[k]);
  // Sign-extend a 64 bits: el bit de signo de un LE vive en el ÚLTIMO byte
  // (más significativo). Si está puesto, OR con una máscara de unos por
  // encima de los 8n bits (`-(2^(8n))` = unos infinitos + ceros bajos).
  if ((bytes[i + n - 1] & 0x80) !== 0) v |= -(1n << BigInt(8 * n));
  return v;
}

/** `BitConverter.GetBytes` (little-endian, trunca a n bytes). */
function writeLe(data: Uint8Array, i: number, v: bigint, n: number): void {
  for (let k = 0; k < n; k++) {
    data[i + k] = Number(v & 0xffn);
    v >>= 8n;
  }
}

/**
 * `HexEditor.RawToText(byte[] data, int bytesPerElem)` — texto decimal con
 * `elementsPerLine` elementos por línea (16/8/4/2 según bytesPerElem;
 * default 1), separador `"  "` y fin de línea `"\r\n"` tras cada línea
 * completa. El elemento parcial final (si `data.Length` no es múltiplo) se
 * ignora (`break`).
 */
export function rawToText(bytes: Uint8Array, bytesPerElem: number): string {
  const epl =
    bytesPerElem === 1 ? 16 : bytesPerElem === 2 ? 8 : bytesPerElem === 4 ? 4 : bytesPerElem === 8 ? 2 : 1;
  let out = "";
  for (let i = 0; i < bytes.length; i += bytesPerElem) {
    if (bytes.length - i < bytesPerElem) break;
    switch (bytesPerElem) {
      case 1:
        out += toSbyte(bytes[i]).toString();
        break;
      case 2:
        out += readLe(bytes, i, 2).toString();
        break;
      case 4:
        out += readLe(bytes, i, 4).toString();
        break;
      case 8:
        out += readLe(bytes, i, 8).toString();
        break;
    }
    if ((i / bytesPerElem) % epl === epl - 1) out += NEWLINE;
    else out += "  ";
  }
  return out;
}

/**
 * `HexEditor.TextToRaw(string text, int bytesPerElem)` — parsea los tokens
 * (blancos .NET) como sbyte/short/int/long; los que fallan dejan el elemento
 * a **0** (pero cuentan). La longitud del resultado = tokens × bytesPerElem
 * (el array puede cambiar de tamaño).
 */
export function textToRaw(text: string, bytesPerElem: number): Uint8Array {
  const items = netSplit(text);
  const data = new Uint8Array(bytesPerElem * items.length);
  for (let i = 0; i < items.length; i++) {
    const index = i * bytesPerElem;
    const token = items[i];
    switch (bytesPerElem) {
      case 1: {
        const v = netTryParse(token, -128n, 127n);
        if (v !== null) data[index] = Number(v & 0xffn);
        break;
      }
      case 2: {
        const v = netTryParse(token, -0x8000n, 0x7fffn);
        if (v !== null) writeLe(data, index, v, 2);
        break;
      }
      case 4: {
        const v = netTryParse(token, -0x80000000n, 0x7fffffffn);
        if (v !== null) writeLe(data, index, v, 4);
        break;
      }
      case 8: {
        const v = netTryParse(token, -0x8000000000000000n, 0x7fffffffffffffffn);
        if (v !== null) writeLe(data, index, v, 8);
        break;
      }
    }
  }
  return data;
}

/**
 * `DefaultByteCharConverter.ToChar` — vista string del HexBox:
 * `b > 0x1F && !(b > 0x7E && b < 0xA0) ? (char)b : '.'`.
 */
export function byteToDisplayChar(b: number): string {
  return b > 0x1f && !(b > 0x7e && b < 0xa0) ? String.fromCharCode(b) : ".";
}

/** `DefaultByteCharConverter.ToByte` — `(byte)c` (sólo chars de 1 unit). */
export function charToByte(c: string): number {
  return c.charCodeAt(0) & 0xff;
}

/** `Encoding.UTF8.GetString` (NO trima BOM: `ignoreBOM: true`). */
export function utf8GetString(bytes: Uint8Array): string {
  return new TextDecoder("utf-8", { ignoreBOM: true }).decode(bytes);
}

/** `Encoding.UTF8.GetBytes` (sin BOM). */
export function utf8GetBytes(text: string): Uint8Array {
  return new TextEncoder().encode(text);
}