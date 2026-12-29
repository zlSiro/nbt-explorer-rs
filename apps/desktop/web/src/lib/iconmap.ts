// Índice de icono (ImageList del MainForm) → nombre de archivo Fugue.
// Espejo de `meta::icon_of` + SetKeyName (MainForm.Designer 0-17).
//
// 3e: el índice 18 (`Root`, registrado en NodeTreeController pero **nunca
// renderizado** — el root sintético se excluye de `visible` — y sin key en el
// ImageList shipped, que sólo tiene 0-17) cae al fallback `question-white`
// (= `DefaultIcon` de `IconRegistry`). El fichero `root.png` (copia de
// `folder.png`, inventado en 3a) se elimina.

export const ICON_NAMES: Record<number, string> = {
  0: "document-attribute-b",
  1: "document-attribute-s",
  2: "document-attribute-i",
  3: "document-attribute-l",
  4: "document-attribute-f",
  5: "document-attribute-d",
  6: "edit-code",
  7: "edit-small-caps",
  8: "edit-list",
  9: "box",
  10: "folder",
  11: "block",
  12: "wooden-box",
  13: "map",
  14: "edit-code-i",
  15: "question-white",
  16: "edit-code-s",
  17: "edit-code-l",
};

export function iconPath(index: number): string {
  const name = ICON_NAMES[index] ?? "question-white";
  return `/icons/${name}.png`;
}