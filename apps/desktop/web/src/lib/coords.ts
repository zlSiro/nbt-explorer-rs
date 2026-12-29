// Matemática de coordenadas del Chunk Finder — port directo de los métodos
// privados de FindBlock.cs (2.8.0). Todas las conversiones C# usan `int`
// (32-bit); en JS los numbers son float64, así que el parseo se valida contra
// el rango i32 (`parseInt32`) y los shifts usan `>>` (semántica i32 de JS).
//
// Las funciones con sufijo `Range` devuelven el string de rango/grisáceo
// "(a to b)" que el WatermarkTextBox muestra cuando el valor es derivado pero
// no un entero; las sobrecargas C# `BlockFromChunk(chunk)` /
// `BlockFromChunk(chunk, localBlock)` se modelan como funciones separadas.

/** C# `FindBlock.Mod`: ((a % b) + b) % b — resultado siempre ≥ 0. */
export function mod(a: number, b: number): number {
  return ((a % b) + b) % b;
}

/** C# `int.TryParse` (FindBlock.ParseInt): signo opcional + dígitos, rango
 *  i32; `null` si no parsea. Acepta espacios envolventes (TryParse los
 *  ignora) y ceros a la izquierda. */
export function parseInt32(s: string): number | null {
  const t = s.trim();
  if (!/^[+-]?\d+$/.test(t)) return null;
  const v = Number(t);
  if (!Number.isSafeInteger(v) || v < -2147483648 || v > 2147483647) return null;
  return v;
}

// -- Block Set ----------------------------------------------------------------

/** `RegionFromBlock(block)` = (block >> 4) >> 5. */
export function regionFromBlock(block: number): number {
  return (block >> 4) >> 5;
}

/** `ChunkFromBlock(block)` = block >> 4. */
export function chunkFromBlock(block: number): number {
  return block >> 4;
}

/** `LocalChunkFromBlock(block)` = Mod(block >> 4, 32). */
export function localChunkFromBlock(block: number): number {
  return mod(block >> 4, 32);
}

/** `LocalBlockFromBlock(block)` = Mod(block, 16). */
export function localBlockFromBlock(block: number): number {
  return mod(block, 16);
}

// -- Chunk Set ----------------------------------------------------------------

/** `RegionFromChunk(chunk)` = chunk >> 5. */
export function regionFromChunk(chunk: number): number {
  return chunk >> 5;
}

/** `LocalChunkFromChunk(chunk)` = Mod(chunk, 32). */
export function localChunkFromChunk(chunk: number): number {
  return mod(chunk, 32);
}

/** `BlockFromChunk(chunk)` (watermark) = "(start to end)". */
export function blockFromChunkRange(chunk: number): string {
  return `(${chunk * 16} to ${(chunk + 1) * 16 - 1})`;
}

/** `BlockFromChunk(chunk, localBlock)` = chunk * 16 + localBlock. */
export function blockFromChunkLocal(chunk: number, localBlock: number): string {
  return String(chunk * 16 + localBlock);
}

/** `LocalBlockFromChunk(chunk)` = "(0 to 15)" (constante). */
export function localBlockFromChunk(): string {
  return "(0 to 15)";
}

// -- Region Set ---------------------------------------------------------------

/** `ChunkFromRegion(region)` (watermark) = "(start to end)". */
export function chunkFromRegionRange(region: number): string {
  return `(${region * 32} to ${(region + 1) * 32 - 1})`;
}

/** `BlockFromRegion(region)` (watermark) = "(start to end)". */
export function blockFromRegionRange(region: number): string {
  return `(${region * 512} to ${(region + 1) * 512 - 1})`;
}

/** `LocalChunkFromRegion(region)` = "(0 to 31)" (constante). */
export function localChunkFromRegion(): string {
  return "(0 to 31)";
}

/** `LocalBlockFromRegion(region)` = "(0 to 15)" (constante). */
export function localBlockFromRegion(): string {
  return "(0 to 15)";
}

// -- Local Chunk Set ----------------------------------------------------------

/** `RegionFromLocalChunk(localChunk)` = "(ANY)" (constante). */
export function regionFromLocalChunk(): string {
  return "(ANY)";
}

/** `ChunkFromLocalChunk(localChunk)` = "(ANY)" (constante). */
export function chunkFromLocalChunkAny(): string {
  return "(ANY)";
}

/** `ChunkFromLocalChunk(region, localChunk)` = region * 32 + localChunk. */
export function chunkFromLocalChunk(region: number, localChunk: number): string {
  return String(region * 32 + localChunk);
}

/** `BlockFromLocalChunk(localChunk)` = "(ANY)" (constante). */
export function blockFromLocalChunkAny(): string {
  return "(ANY)";
}

/** `BlockFromLocalChunk(region, localChunk)` = BlockFromChunk(region*32+lc). */
export function blockFromLocalChunkRange(region: number, localChunk: number): string {
  return blockFromChunkRange(region * 32 + localChunk);
}

/** `LocalBlockFromLocalChunk(...)` = "(0 to 15)" (constante, ambas sobrecargas). */
export function localBlockFromLocalChunk(): string {
  return "(0 to 15)";
}

// -- Local Block Set ----------------------------------------------------------

/** `RegionFromLocalBlock(localBlock)` = "(ANY)" (constante). */
export function regionFromLocalBlock(): string {
  return "(ANY)";
}

/** `ChunkFromLocalBlock(localBlock)` = "(ANY)" (constante). */
export function chunkFromLocalBlockAny(): string {
  return "(ANY)";
}

/** `ChunkFromLocalBlock(region, localChunk, localBlock)` = region * 32 + localChunk. */
export function chunkFromLocalBlock(region: number, localChunk: number): string {
  return String(region * 32 + localChunk);
}

/** `BlockFromLocalBlock(localBlock)` = "(ANY)" (constante). */
export function blockFromLocalBlockAny(): string {
  return "(ANY)";
}

/** `BlockFromLocalBlock(region, localChunk, localBlock)` = r*512 + lc*16 + lb. */
export function blockFromLocalBlock(region: number, localChunk: number, localBlock: number): string {
  return String(region * 32 * 16 + localChunk * 16 + localBlock);
}