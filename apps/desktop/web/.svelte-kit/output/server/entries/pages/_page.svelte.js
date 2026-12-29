import { _ as escape_html, g as attr, i as ensure_array_like, n as attr_style, o as stringify, r as derived, t as attr_class } from "../../chunks/server.js";
import "../../chunks/index-server.js";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
var openPaths = (paths) => invoke("open_paths", { paths });
/** `MainForm.OpenMinecraftDirectory` — resuelve `$HOME/.minecraft/saves`
*  (fallback XDG data); `null` si ninguno existe → camino de fallo upstream. */
var minecraftSaveDir = () => invoke("minecraft_save_dir");
/** `MainForm._menuItemOpenInExplorer_Click` — `xdg-open` del directorio. */
var openInExplorer = (id) => invoke("open_in_explorer", { id });
var getChildren = (parent, offset = 0, limit = 0) => invoke("get_children", {
	parent,
	offset,
	limit
});
var getNode = (id) => invoke("get_node", { id });
var expandNode = (id) => invoke("expand_node", { id });
var collapseNode = (id) => invoke("collapse_node", { id });
var expandTree = (id) => invoke("expand_tree", { id });
var refreshNode$1 = (id) => invoke("refresh_node", { id });
var saveAll = () => invoke("save_all");
var checkModifications = () => invoke("check_modifications");
var recentFiles = () => invoke("recent_files");
var recentDirs = () => invoke("recent_dirs");
var readValue = (id) => invoke("read_value", { id });
var setName = (id, name) => invoke("set_name", {
	id,
	name
});
var setValue = (id, value) => invoke("set_value", {
	id,
	value
});
var setString = (id, value) => invoke("set_string", {
	id,
	value
});
var createTag = (parent, tagType, name, size) => invoke("create_tag", {
	parent,
	tagType,
	name: name ?? null,
	size: size ?? null
});
var deleteNodes = (ids) => invoke("delete_nodes", { ids });
var moveNode = (id, offset) => invoke("move_node", {
	id,
	offset
});
var copyNode = (id) => invoke("copy_node", { id });
var cutNode = (id) => invoke("cut_node", { id });
var pasteInto = (parent) => invoke("paste_into", { parent });
var readArray = (id) => invoke("read_array", { id });
/** `MainForm.SearchNode` (Find dialog OK) — crea la sesión name/value + 1er match. */
var searchStart = (root, name, value) => invoke("search_start", {
	root,
	name,
	value
});
/** `MainForm.SearchNextNode` — avanza la sesión name/value. */
var searchNext = () => invoke("search_next");
/** `FindBlock.Search` — primer chunk con las coords dadas. */
var findChunk = (root, regionX, regionZ, localX, localZ) => invoke("find_chunk", {
	root,
	regionX,
	regionZ,
	localX,
	localZ
});
/** Reveal: expande los ancestros de `id` (+ el nodo si `expandSelf`). */
var expandAncestors = (id, expandSelf) => invoke("expand_ancestors", {
	id,
	expandSelf
});
/** Cancela las sesiones de búsqueda (CancelSearchForm). */
var searchCancel = () => invoke("search_cancel");
/** `FindReplace.Reset` — nulla sólo la sesión de reglas (cambio de scope / cerrar form). */
var ruleReset = () => invoke("rule_reset");
// src/lib/app.svelte.ts
var rows = derived(() => {
	const out = [];
	for (const id of app.visible) {
		const meta = app.nodes.get(id);
		if (meta) out.push({
			meta,
			depth: meta.depth
		});
	}
	return out;
});
/** Acceso reactivo a `rows` (un `$derived` exportado debe ser función). */
function getRows() {
	return rows();
}
var app = {
	nodes: /* @__PURE__ */ new Map(),
	visible: [],
	selection: /* @__PURE__ */ new Set(),
	anchor: null,
	hasTree: false,
	modified: false,
	revealTarget: null
};
/** Cacha una meta y la fusiona. */
function cacheMeta(meta) {
	app.nodes.set(meta.id, meta);
}
function cacheMetas(metas) {
	for (const m of metas) app.nodes.set(m.id, m);
}
/** Reconstruye `visible` desde los hijos del root (el root sintético id 0 no
*  se renderiza, como el `RootDataNode` vacío del MainForm 2.8.0). */
async function rebuildVisible() {
	const rows = [];
	async function walk(id) {
		rows.push(id);
		const meta = app.nodes.get(id);
		if (meta && meta.expanded) {
			const page = await getChildren(id);
			cacheMetas(page.items);
			for (const child of page.items) await walk(child.id);
		}
	}
	const root = await getChildren(0);
	cacheMetas(root.items);
	for (const child of root.items) await walk(child.id);
	app.visible = rows;
}
/** Selecciona un id (con anchor/ctrl/shift). */
function select(id, ctrl, shift) {
	if (shift && app.anchor !== null) {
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
		app.selection = /* @__PURE__ */ new Set([id]);
		app.anchor = id;
	}
}
/** Abre paths (reset del árbol). */
function resetTree() {
	app.nodes = /* @__PURE__ */ new Map();
	app.visible = [];
	app.selection = /* @__PURE__ */ new Set();
	app.anchor = null;
	app.hasTree = false;
	app.modified = false;
}
// src/lib/validate.ts
var MSG_FORMAT = "The value is formatted incorrectly for the given type.";
var MSG_RANGE = "The value is outside the acceptable range for the given type.";
var MSG_NONEMPTY = "You must provide a nonempty name.";
var MSG_DUPLICATE = "Duplicate name provided.";
var MSG_SIZE = "Size must be a valid integer value.";
var OK = { ok: true };
var err = (msg) => ({
	ok: false,
	msg
});
/** Kinds numéricos editables con EditValue (NodeMeta.kind). */
var INT_KINDS = /* @__PURE__ */ new Set([
	"Byte",
	"Short",
	"Int",
	"Long"
]);
var FLOAT_KINDS = /* @__PURE__ */ new Set(["Float", "Double"]);
var INT_BOUNDS = {
	Byte: [-128n, 127n],
	Short: [-32768n, 32767n],
	Int: [-2147483648n, 2147483647n],
	Long: [-9223372036854775808n, 9223372036854775807n]
};
var F32_MAX = 34028234663852886e22;
var FLOAT_RE = /^[+-]?(?:(?:nan|inf|infinity)|\d+\.?\d*(?:e[+-]?\d+)?|\.\d+(?:e[+-]?\d+)?)$/i;
var INT_RE = /^[+-]?\d+$/;
/**
* `EditValue.ValidateValueInput` — distingue formato vs rango como .NET
* (FormatException vs OverflowException). `kind` = NodeMeta.kind.
*/
function validateValue(kind, text) {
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
		if (!Number.isFinite(n) && !/^[+-]?(nan|inf|infinity)$/i.test(v)) return err(MSG_RANGE);
		if (kind === "Float" && Number.isFinite(n) && Math.abs(n) > F32_MAX) return err(MSG_RANGE);
		return OK;
	}
	return OK;
}
/**
* `EditName.ValidateNameInput` / `CreateNodeForm.ValidateNameInput` —
* trim + nonempty (salvo AllowEmpty) + no duplicado (salvo que sea el
* nombre original, en rename).
*/
function validateName(text, opts = {}) {
	const v = text.trim();
	if (v.length === 0 && !opts.allowEmpty) return err(MSG_NONEMPTY);
	if (opts.siblings && opts.original !== v && opts.siblings.includes(v)) return err(MSG_DUPLICATE);
	return OK;
}
/**
* `CreateNodeForm.ValidateSizeInput` — `Int32.TryParse` (signo opcional,
* trim) y luego `Math.Max(0, size)`. Devuelve el tamaño clampeado.
*/
function validateSize(text) {
	const v = text.trim();
	if (!/^[+-]?\d+$/.test(v)) return err(MSG_SIZE);
	const n = Number(v);
	if (!Number.isSafeInteger(n) || n < -0x80000000 || n > 0x7fffffff) return err(MSG_SIZE);
	return {
		ok: true,
		size: Math.max(0, n)
	};
}
// src/lib/editing.svelte.ts
var editor = {
	current: null,
	error: null
};
var NUMERIC = /* @__PURE__ */ new Set([
	"Byte",
	"Short",
	"Int",
	"Long",
	"Float",
	"Double"
]);
var FILE_KINDS = /* @__PURE__ */ new Set(["NbtFile", "Schematic"]);
var HEX_ARRAYS = /* @__PURE__ */ new Set([
	"ByteArray",
	"IntArray",
	"ShortArray",
	"LongArray"
]);
function selectedId() {
	return [...app.selection][0];
}
function closeEditor() {
	editor.current = null;
	editor.error = null;
}
/** Refresca modified + árbol tras una mutación exitosa. */
async function afterMutation() {
	app.modified = await checkModifications();
}
/** Nombres de los hijos de `parentId` (TagNamesInUse del contenedor). */
async function siblingNames(parentId, excludeId) {
	return (await getChildren(parentId)).items.filter((m) => m.id !== excludeId && m.name !== null).map((m) => m.name);
}
/** `EditNode` (toolbar/menú/contexto: Edit Value). */
async function openEdit(id) {
	const meta = app.nodes.get(id);
	if (!meta) return;
	if (NUMERIC.has(meta.kind)) {
		editor.current = {
			kind: "value",
			id,
			meta,
			initial: await readValue(id)
		};
		editor.error = null;
	} else if (meta.kind === "Str") {
		editor.current = {
			kind: "string",
			id,
			meta,
			initial: await readValue(id)
		};
		editor.error = null;
	} else if (HEX_ARRAYS.has(meta.kind)) {
		const d = await readArray(id);
		editor.current = {
			kind: "hex",
			id,
			meta,
			initial: meta.name ?? "",
			bytes: d.bytes,
			bytesPerElem: d.bytesPerElem
		};
		editor.error = null;
	}
}
/** `RenameNode` (toolbar/menú/contexto: Rename). */
async function openRename(id) {
	const meta = app.nodes.get(id);
	if (!meta) return;
	if (FILE_KINDS.has(meta.kind)) {
		if (!meta.expanded) return;
		editor.current = {
			kind: "file-root",
			id,
			meta,
			initial: await readValue(id)
		};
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
		siblings
	};
	editor.error = null;
}
/** `CreateNode(type)` (toolbar Add Tag ×12). */
async function openCreate(tagType) {
	const id = selectedId();
	if (id === void 0) return;
	const meta = app.nodes.get(id);
	if (!meta) return;
	if ((meta.createMask & 1 << tagType) === 0) return;
	if (meta.kind === "List") {
		cacheMeta(await createTag(id, tagType));
		await rebuildVisible();
		await afterMutation();
		return;
	}
	editor.current = {
		kind: "create",
		parent: id,
		meta,
		tagType,
		siblings: await siblingNames(id)
	};
	editor.error = null;
}
/** EditValue OK → `set_value` (backend re-parsea con `parse_value`). */
async function applyValue(text) {
	const ed = editor.current;
	if (!ed || ed.kind !== "value") return;
	const v = validateValue(ed.meta.kind, text);
	if (!v.ok) {
		editor.error = v.msg;
		return;
	}
	if (!await setValue(ed.id, text)) {
		editor.error = "The value is formatted incorrectly for the given type.";
		return;
	}
	await refreshNode(ed.id);
	closeEditor();
}
/** EditString OK → `set_string` (upstream: trim al aplicar). */
async function applyString(text) {
	const ed = editor.current;
	if (!ed || ed.kind !== "string") return;
	if (!await setString(ed.id, text.trim())) {
		editor.error = "Could not update the string value.";
		return;
	}
	await refreshNode(ed.id);
	closeEditor();
}
/** EditName OK → `set_name` (tag). Solo si cambió (IsModified upstream). */
async function applyName(text) {
	const ed = editor.current;
	if (!ed || ed.kind !== "name") return;
	const v = validateName(text, {
		siblings: ed.siblings,
		original: ed.initial
	});
	if (!v.ok) {
		editor.error = v.msg;
		return;
	}
	const name = text.trim();
	if (name === ed.initial) {
		closeEditor();
		return;
	}
	if (!await setName(ed.id, name)) {
		editor.error = "Duplicate name provided.";
		return;
	}
	await refreshNode(ed.id);
	closeEditor();
}
/** EditString (file-root) OK → `set_name` en el nodo fichero (root name). */
async function applyFileRoot(text) {
	const ed = editor.current;
	if (!ed || ed.kind !== "file-root") return;
	const name = text.trim();
	if (!await setName(ed.id, name)) {
		editor.error = "Could not rename the file root.";
		return;
	}
	await refreshNode(ed.id);
	closeEditor();
}
/** CreateNodeForm OK → `create_tag` con nombre + size. */
async function applyCreate(name, sizeText) {
	const ed = editor.current;
	if (!ed || ed.kind !== "create") return;
	const nv = validateName(name, { siblings: ed.siblings });
	if (!nv.ok) {
		editor.error = nv.msg;
		return;
	}
	const sized = [
		7,
		11,
		13,
		12
	].includes(ed.tagType);
	let size;
	if (sized) {
		const sv = validateSize(sizeText);
		if (!sv.ok) {
			editor.error = sv.msg;
			return;
		}
		size = sv.size;
	}
	cacheMeta(await createTag(ed.parent, ed.tagType, name.trim(), size));
	await rebuildVisible();
	await afterMutation();
	closeEditor();
}
/** Re-cachear la meta de un nodo y reconstruir el árbol visible. */
async function refreshNode(id) {
	try {
		cacheMeta(await getNode(id));
	} catch {}
	await rebuildVisible();
	await afterMutation();
}
// src/lib/types.ts
var CAP = {
	CUT: 1,
	COPY: 2,
	PASTE_INTO: 4,
	RENAME: 8,
	EDIT: 16,
	DELETE: 32,
	CREATE_TAG: 64,
	SEARCH: 128,
	REORDER: 256,
	REFRESH: 512
};
var TAG_TYPE = {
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
	TagShortArray: 13
};
// src/lib/search.svelte.ts
var search = {
	dialog: null,
	nvActive: false,
	message: null
};
function showMessage(msg) {
	search.message = msg;
	queueMicrotask(() => {
		setTimeout(() => {
			if (search.message === msg) search.message = null;
		}, 4e3);
	});
}
/** Reveal de un nodo encontrado: expande ancestros en el árbol vivo (la
*  búsqueda corrió sobre un clone), reconstruye visible, selecciona y pide
*  scroll. `expandSelf` = `ExpandSelectedNode` (descubrimiento por reglas);
*  `false` = sólo `SelectNode` (name/value). */
async function revealNode(id, expandSelf) {
	await expandAncestors(id, expandSelf);
	await rebuildVisible();
	select(id, false, false);
	app.revealTarget = {
		id,
		nonce: (app.revealTarget?.nonce ?? 0) + 1
	};
}
/** Gate de cap SEARCH sobre la selección (upstream `CanSearchNode`). */
function canSearch() {
	const id = selectedId();
	if (id === void 0) return false;
	const m = app.nodes.get(id);
	return m !== void 0 && (m.caps & CAP.SEARCH) !== 0;
}
/** `MainForm.SearchNode` (menú Find...): abre el dialog Find con la selección
*  como root (gatea SEARCH cap). */
function openFindDialog() {
	if (!canSearch()) return;
	const id = selectedId();
	if (id === void 0) return;
	search.dialog = {
		kind: "find",
		root: id
	};
}
/** Find dialog OK → `search_start` (crea sesión + primer match). */
async function doFind(root, name, value) {
	const found = await searchStart(root, name, value);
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
async function doFindNext() {
	if (!search.nvActive) return;
	const found = await searchNext();
	if (found !== null) await revealNode(found, false);
	else {
		search.nvActive = false;
		showMessage("End of results");
	}
}
/** Toolbar "Find / Find Next" (`_buttonFindNext_Click`): si hay sesión →
*  siguiente; si no → abre el dialog Find. */
async function findNextOrOpen() {
	if (search.nvActive) await doFindNext();
	else openFindDialog();
}
/** Menú Chunk Finder...: abre el dialog con la selección como root. */
function openChunkFinder() {
	if (!canSearch()) return;
	const id = selectedId();
	if (id === void 0) return;
	search.dialog = {
		kind: "chunkfinder",
		root: id
	};
}
/** FindBlock OK con resultado → SelectNode + ExpandSelectedNode + ScrollNode;
*  sin resultado → "Chunk not found.". */
async function doFindChunk(root, regionX, regionZ, localX, localZ) {
	const found = await findChunk(root, regionX, regionZ, localX, localZ);
	search.dialog = null;
	if (found !== null) await revealNode(found, true);
	else showMessage("Chunk not found.");
}
/** Menú Replace... (`replaceToolStripMenuItem_Click`): abre el form
*  (upstream no-modal; aquí modal) con la selección como scope inicial. */
function openFindReplace() {
	if (!canSearch()) return;
	const id = selectedId();
	if (id === void 0) return;
	search.dialog = {
		kind: "findreplace",
		root: id
	};
}
/** Cancel/cerrar el dialog de búsqueda activo + limpiar sesión name/value. */
function closeSearchDialog() {
	search.dialog = null;
}
/** Reset completo (cambio de scope / open): cancela sesiones + cierra dialog. */
function resetSearch() {
	search.dialog = null;
	search.nvActive = false;
	search.message = null;
	searchCancel();
}
// src/lib/components/MenuBar.svelte
function MenuBar($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { actions, recents } = $$props;
		let open = null;
		/** Meta de la selección simple (primer id), o undefined. */
		function selMeta() {
			const id = selectedId();
			return id !== void 0 ? app.nodes.get(id) : void 0;
		}
		function hasCap(bit) {
			const m = selMeta();
			return m !== void 0 && (m.caps & bit) !== 0;
		}
		const can = derived(() => {
			const m = selMeta();
			let canUp = false;
			let canDown = false;
			if (m !== void 0 && (m.caps & CAP.REORDER) !== 0) {
				canUp = m.index > 0;
				const parent = m.parent !== null ? app.nodes.get(m.parent) : void 0;
				canDown = parent === void 0 || m.index < parent.childCount - 1;
			}
			return {
				save: app.modified,
				cut: hasCap(CAP.CUT),
				copy: hasCap(CAP.COPY),
				paste: hasCap(CAP.PASTE_INTO),
				rename: hasCap(CAP.RENAME),
				edit: hasCap(CAP.EDIT),
				delete: hasCap(CAP.DELETE),
				moveUp: canUp,
				moveDown: canDown,
				find: hasCap(CAP.SEARCH),
				findNext: search.nvActive,
				refresh: hasCap(CAP.REFRESH),
				openInExplorer: app.selection.size === 1 && m !== void 0 && m.kind === "Directory"
			};
		});
		/** Icono 16×16 (`/icons/menu-*.png`); undefined = sin imagen upstream. */
		/** ShortcutKeys del Designer, en display WinForms ("Ctrl+Shift+O"). */
		/** Gating de UpdateUI; undefined = siempre habilitado. */
		const menus = derived(() => [
			{
				name: "File",
				items: [
					{
						label: "Open...",
						icon: "menu-open",
						shortcut: "Ctrl+O",
						fn: () => actions["open"]?.()
					},
					{
						label: "Open Folder...",
						icon: "menu-openfolder",
						shortcut: "Ctrl+Shift+O",
						fn: () => actions["openFolder"]?.()
					},
					{
						label: "Open Minecraft Save Folder",
						fn: () => actions["openSave"]?.()
					},
					{ sep: "f1" },
					{
						label: "Open in Explorer",
						shortcut: "Ctrl+Shift+E",
						enabled: can().openInExplorer,
						fn: () => actions["openInExplorer"]?.()
					},
					{ sep: "f2" },
					{
						label: "Save",
						icon: "menu-save",
						shortcut: "Ctrl+S",
						enabled: can().save,
						fn: () => actions["save"]?.()
					},
					{
						label: "Refresh",
						icon: "menu-refresh",
						shortcut: "F5",
						enabled: can().refresh,
						fn: () => actions["refresh"]?.()
					},
					{ sep: "f3" },
					{
						label: "Recent Files",
						sub: recents.files.map((p, i) => ({
							label: `${i + 1} ${p}`,
							fn: () => actions["openRecent"]?.(p),
							key: "rf" + i
						}))
					},
					{
						label: "Recent Folders",
						sub: recents.dirs.map((p, i) => ({
							label: `${i + 1} ${p}`,
							fn: () => actions["openRecent"]?.(p),
							key: "rd" + i
						}))
					},
					{ sep: "f4" },
					{
						label: "Exit",
						icon: "menu-exit",
						shortcut: "Alt+F4",
						fn: () => actions["exit"]?.()
					}
				]
			},
			{
				name: "Edit",
				items: [
					{
						label: "Cut",
						icon: "menu-cut",
						shortcut: "Ctrl+X",
						enabled: can().cut,
						fn: () => actions["cut"]?.()
					},
					{
						label: "Copy",
						icon: "menu-copy",
						shortcut: "Ctrl+C",
						enabled: can().copy,
						fn: () => actions["copy"]?.()
					},
					{
						label: "Paste",
						icon: "menu-paste",
						shortcut: "Ctrl+V",
						enabled: can().paste,
						fn: () => actions["paste"]?.()
					},
					{ sep: "e1" },
					{
						label: "Rename",
						icon: "menu-rename",
						shortcut: "Ctrl+R",
						enabled: can().rename,
						fn: () => actions["rename"]?.()
					},
					{
						label: "Edit Value",
						icon: "menu-editvalue",
						shortcut: "Ctrl+E",
						enabled: can().edit,
						fn: () => actions["edit"]?.()
					},
					{
						label: "Delete",
						icon: "menu-delete",
						shortcut: "Del",
						enabled: can().delete,
						fn: () => actions["delete"]?.()
					},
					{ sep: "e2" },
					{
						label: "Move Up",
						icon: "menu-moveup",
						shortcut: "Ctrl+Up",
						enabled: can().moveUp,
						fn: () => actions["moveUp"]?.()
					},
					{
						label: "Move Down",
						icon: "menu-movedown",
						shortcut: "Ctrl+Down",
						enabled: can().moveDown,
						fn: () => actions["moveDown"]?.()
					}
				]
			},
			{
				name: "Search",
				items: [
					{
						label: "Find...",
						icon: "menu-find",
						shortcut: "Ctrl+F",
						enabled: can().find,
						fn: () => actions["find"]?.()
					},
					{
						label: "Find Next",
						icon: "menu-findnext",
						shortcut: "F3",
						enabled: can().findNext,
						fn: () => actions["findNext"]?.()
					},
					{ sep: "s1" },
					{
						label: "Replace...",
						shortcut: "Ctrl+H",
						fn: () => actions["replace"]?.()
					},
					{ sep: "s2" },
					{
						label: "Chunk Finder...",
						fn: () => actions["findChunk"]?.()
					}
				]
			},
			{
				name: "Help",
				items: [{
					label: "About",
					icon: "menu-about",
					shortcut: "F1",
					fn: () => actions["about"]?.()
				}]
			}
		]);
		$$renderer.push(`<div class="menubar svelte-1vbcrp0"><!--[-->`);
		const each_array = ensure_array_like(menus());
		for (let $$index_2 = 0, $$length = each_array.length; $$index_2 < $$length; $$index_2++) {
			let menu = each_array[$$index_2];
			$$renderer.push(`<div class="menu svelte-1vbcrp0"><button${attr_class("menu-title svelte-1vbcrp0", void 0, { "open": open === menu.name })}>${escape_html(menu.name)}</button> `);
			if (open === menu.name) {
				$$renderer.push(`<!--[0--><div class="dropdown svelte-1vbcrp0"><!--[-->`);
				const each_array_1 = ensure_array_like(menu.items);
				for (let i = 0, $$length = each_array_1.length; i < $$length; i++) {
					let item = each_array_1[i];
					if ("sep" in item) $$renderer.push(`<!--[0--><div class="sep svelte-1vbcrp0"></div>`);
					else if ("sub" in item) {
						$$renderer.push(`<!--[1--><div class="item has-sub svelte-1vbcrp0"><span class="gutter svelte-1vbcrp0"></span> <span class="label svelte-1vbcrp0">${escape_html(item.label)}</span> <span class="arrow svelte-1vbcrp0">▸</span> <div class="dropdown sub svelte-1vbcrp0">`);
						const each_array_2 = ensure_array_like(item.sub);
						if (each_array_2.length !== 0) {
							$$renderer.push("<!--[-->");
							for (let $$index = 0, $$length = each_array_2.length; $$index < $$length; $$index++) {
								let s = each_array_2[$$index];
								$$renderer.push(`<button class="item subitem svelte-1vbcrp0"><span class="gutter svelte-1vbcrp0"></span> <span class="label svelte-1vbcrp0">${escape_html(s.label)}</span></button>`);
							}
						} else $$renderer.push(`<!--[!--><div class="item subitem disabled svelte-1vbcrp0"><span class="gutter svelte-1vbcrp0"></span><span class="label svelte-1vbcrp0">(empty)</span></div>`);
						$$renderer.push(`<!--]--></div></div>`);
					} else {
						$$renderer.push(`<!--[-1--><button class="item svelte-1vbcrp0"${attr("disabled", item.enabled === false, true)}><span class="gutter svelte-1vbcrp0">`);
						if (item.icon) $$renderer.push(`<!--[0--><img${attr("src", `/icons/${stringify(item.icon)}.png`)} alt="" width="16" height="16"/>`);
						else $$renderer.push("<!--[-1-->");
						$$renderer.push(`<!--]--></span> <span class="label svelte-1vbcrp0">${escape_html(item.label)}</span> `);
						if (item.shortcut) $$renderer.push(`<!--[0--><span class="shortcut svelte-1vbcrp0">${escape_html(item.shortcut)}</span>`);
						else $$renderer.push("<!--[-1-->");
						$$renderer.push(`<!--]--></button>`);
					}
					$$renderer.push(`<!--]-->`);
				}
				$$renderer.push(`<!--]--></div>`);
			} else $$renderer.push("<!--[-1-->");
			$$renderer.push(`<!--]--></div>`);
		}
		$$renderer.push(`<!--]--></div>`);
	});
}
// src/lib/components/Toolbar.svelte
function Toolbar($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { onOpen, onOpenFolder, onSave, onRefresh, onCut, onCopy, onPaste, onDelete, onRename, onEdit, onFind } = $$props;
		const sel = derived(() => {
			const id = selectedId();
			return id !== void 0 ? app.nodes.get(id) : void 0;
		});
		const has = (bit) => sel() !== void 0 && (sel().caps & bit) !== 0;
		const canCreate = (tagType) => sel() !== void 0 && (sel().createMask & 1 << tagType) !== 0;
		/** Paste/Rename en ficheros: gate dinámico (CanPasteIntoNode/CanRenameNode
		*  = `_tree != null` → expandido). RegionChunk nunca pastea. */
		const fileExpanded = (m) => m.kind !== "NbtFile" && m.kind !== "Schematic" ? true : m.expanded;
		const canPaste = derived(() => has(CAP.PASTE_INTO) && sel() !== void 0 && sel().kind !== "RegionChunk" && fileExpanded(sel()));
		const canRename = derived(() => has(CAP.RENAME) && sel() !== void 0 && fileExpanded(sel()));
		/** Edit: caps EDIT y kind editable (3b: escalares + string; 3c: arrays → HexEditor). */
		const canEdit = derived(() => has(CAP.EDIT) && sel() !== void 0 && [
			"Byte",
			"Short",
			"Int",
			"Long",
			"Float",
			"Double",
			"Str",
			"ByteArray",
			"IntArray",
			"ShortArray",
			"LongArray"
		].includes(sel().kind));
		const icon = (name) => `/icons/${name}.png`;
		const buttons = derived(() => [
			{
				key: "open",
				icon: "tb-open",
				title: "Open NBT Data Source",
				fn: onOpen,
				enabled: true
			},
			{
				key: "openFolder",
				icon: "tb-openfolder",
				title: "Open Folder",
				fn: onOpenFolder,
				enabled: true
			},
			{
				key: "save",
				icon: "tb-save",
				title: "Save All Modified Tags",
				fn: onSave,
				enabled: app.modified
			},
			{
				key: "refresh",
				icon: "tb-refresh",
				title: "Refresh Content From Disk",
				fn: onRefresh,
				enabled: has(CAP.REFRESH)
			},
			{ sep: "s1" },
			{
				key: "cut",
				icon: "tb-cut",
				title: "Cut",
				fn: onCut,
				enabled: has(CAP.CUT)
			},
			{
				key: "copy",
				icon: "tb-copy",
				title: "Copy",
				fn: onCopy,
				enabled: has(CAP.COPY)
			},
			{
				key: "paste",
				icon: "tb-paste",
				title: "Paste",
				fn: onPaste,
				enabled: canPaste()
			},
			{ sep: "s2" },
			{
				key: "rename",
				icon: "tb-rename",
				title: "Rename Tag",
				fn: onRename,
				enabled: canRename()
			},
			{
				key: "edit",
				icon: "tb-edit",
				title: "Edit Tag Value",
				fn: onEdit,
				enabled: canEdit()
			},
			{
				key: "delete",
				icon: "tb-delete",
				title: "Delete Tag",
				fn: onDelete,
				enabled: has(CAP.DELETE)
			},
			{ sep: "s3" },
			{
				key: "addByte",
				icon: "addtag-byte",
				title: "Add Byte Tag",
				fn: () => openCreate(TAG_TYPE.TagByte),
				enabled: canCreate(TAG_TYPE.TagByte)
			},
			{
				key: "addShort",
				icon: "addtag-short",
				title: "Add Short Tag",
				fn: () => openCreate(TAG_TYPE.TagShort),
				enabled: canCreate(TAG_TYPE.TagShort)
			},
			{
				key: "addInt",
				icon: "addtag-int",
				title: "Add Int Tag",
				fn: () => openCreate(TAG_TYPE.TagInt),
				enabled: canCreate(TAG_TYPE.TagInt)
			},
			{
				key: "addLong",
				icon: "addtag-long",
				title: "Add Long Tag",
				fn: () => openCreate(TAG_TYPE.TagLong),
				enabled: canCreate(TAG_TYPE.TagLong)
			},
			{
				key: "addFloat",
				icon: "addtag-float",
				title: "Add Float Tag",
				fn: () => openCreate(TAG_TYPE.TagFloat),
				enabled: canCreate(TAG_TYPE.TagFloat)
			},
			{
				key: "addDouble",
				icon: "addtag-double",
				title: "Add Double Tag",
				fn: () => openCreate(TAG_TYPE.TagDouble),
				enabled: canCreate(TAG_TYPE.TagDouble)
			},
			{
				key: "addByteArray",
				icon: "addtag-bytearray",
				title: "Add Byte Array Tag",
				fn: () => openCreate(TAG_TYPE.TagByteArray),
				enabled: canCreate(TAG_TYPE.TagByteArray)
			},
			{
				key: "addIntArray",
				icon: "addtag-intarray",
				title: "Add Int Array Tag",
				fn: () => openCreate(TAG_TYPE.TagIntArray),
				enabled: canCreate(TAG_TYPE.TagIntArray)
			},
			{
				key: "addLongArray",
				icon: "addtag-longarray",
				title: "Add Long Array Tag",
				fn: () => openCreate(TAG_TYPE.TagLongArray),
				enabled: canCreate(TAG_TYPE.TagLongArray)
			},
			{
				key: "addString",
				icon: "addtag-string",
				title: "Add String Tag",
				fn: () => openCreate(TAG_TYPE.TagString),
				enabled: canCreate(TAG_TYPE.TagString)
			},
			{
				key: "addList",
				icon: "addtag-list",
				title: "Add List Tag",
				fn: () => openCreate(TAG_TYPE.TagList),
				enabled: canCreate(TAG_TYPE.TagList)
			},
			{
				key: "addCompound",
				icon: "addtag-compound",
				title: "Add Compound Tag",
				fn: () => openCreate(TAG_TYPE.TagCompound),
				enabled: canCreate(TAG_TYPE.TagCompound)
			},
			{ sep: "s4" },
			{
				key: "findNext",
				icon: "tb-findnext",
				title: "Find / Find Next",
				fn: onFind,
				enabled: has(CAP.SEARCH) || search.nvActive
			}
		]);
		$$renderer.push(`<div class="toolbar svelte-1ld6r3r"><!--[-->`);
		const each_array = ensure_array_like(buttons());
		for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
			let b = each_array[$$index];
			if ("sep" in b) $$renderer.push(`<!--[0--><span class="sep svelte-1ld6r3r"></span>`);
			else $$renderer.push(`<!--[-1--><button class="tb svelte-1ld6r3r"${attr("title", b.title)}${attr("disabled", !b.enabled, true)}><img${attr("src", icon(b.icon))} alt="" width="16" height="16" class="svelte-1ld6r3r"/></button>`);
			$$renderer.push(`<!--]-->`);
		}
		$$renderer.push(`<!--]--></div>`);
	});
}
// src/lib/iconmap.ts
var ICON_NAMES = {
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
	17: "edit-code-l"
};
function iconPath(index) {
	return `/icons/${ICON_NAMES[index] ?? "question-white"}.png`;
}
// src/lib/components/TreeView.svelte
function TreeView($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { onContextMenu } = $$props;
		$$renderer.push(`<div class="tree svelte-1t0cveb" role="tree" tabindex="0">`);
		const each_array = ensure_array_like(getRows());
		if (each_array.length !== 0) {
			$$renderer.push("<!--[-->");
			for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
				let row = each_array[$$index];
				$$renderer.push(`<div${attr_class("row svelte-1t0cveb", void 0, {
					"selected": app.selection.has(row.meta.id),
					"modified": row.meta.modified
				})}${attr_style(`padding-left: ${stringify(8 + row.depth * 16)}px`)} role="treeitem"${attr("aria-selected", app.selection.has(row.meta.id))}${attr("aria-expanded", row.meta.expanded)}${attr("data-id", row.meta.id)} tabindex="0"${attr("title", row.meta.path)}><span class="twisty svelte-1t0cveb">`);
				if (row.meta.hasChildren) $$renderer.push(`<!--[0--><span class="tbox svelte-1t0cveb"${attr("title", row.meta.expanded ? "Collapse" : "Expand")}>${escape_html(row.meta.expanded ? "−" : "+")}</span>`);
				else $$renderer.push("<!--[-1-->");
				$$renderer.push(`<!--]--></span> <img class="icon svelte-1t0cveb"${attr("src", iconPath(row.meta.icon))} alt="" width="16" height="16"/> <span class="label svelte-1t0cveb">${escape_html(row.meta.display)}</span></div>`);
			}
		} else $$renderer.push(`<!--[!--><div class="empty svelte-1t0cveb"><p>Open a file or folder to get started.</p> <p class="hint svelte-1t0cveb">File → Open… / Open Folder…</p></div>`);
		$$renderer.push(`<!--]--></div>`);
	});
}
// src/lib/components/StatusBar.svelte
function StatusBar($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { count } = $$props;
		$$renderer.push(`<div class="statusbar svelte-1piydef"><span class="seg svelte-1piydef">${escape_html(count)} node${escape_html(count === 1 ? "" : "s")}</span> <span class="seg svelte-1piydef">${escape_html(app.selection.size)} selected</span> <span class="seg flex svelte-1piydef"></span> <span class="seg svelte-1piydef">${escape_html(app.modified ? "● modified" : "")}</span></div>`);
	});
}
// src/lib/components/ContextMenu.svelte
function ContextMenu($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { x, y, meta, actions } = $$props;
		const items = derived(() => {
			const it = [];
			if (meta.expanded) {
				if (meta.hasChildren) {
					it.push({
						key: "collapse",
						label: "Collapse",
						fn: actions["collapse"],
						bold: true
					});
					it.push({
						key: "s0",
						sep: true
					});
					it.push({
						key: "expandChildren",
						label: "Expand Children",
						fn: actions["expandChildren"]
					});
					it.push({
						key: "expandTree",
						label: "Expand Tree",
						fn: actions["expandTree"]
					});
				}
			} else if (meta.hasChildren) it.push({
				key: "expand",
				label: "Expand",
				fn: actions["expand"],
				bold: true
			});
			if ((meta.caps & CAP.REORDER) !== 0) {
				const parent = meta.parent !== null ? app.nodes.get(meta.parent) : void 0;
				const canUp = meta.index > 0;
				const canDown = parent === void 0 || meta.index < parent.childCount - 1;
				it.push({
					key: "moveUp",
					label: "Move Up",
					fn: actions["moveUp"],
					enabled: canUp
				});
				it.push({
					key: "moveDown",
					label: "Move Down",
					fn: actions["moveDown"],
					enabled: canDown
				});
			}
			return it;
		});
		$$renderer.push(`<div class="ctx svelte-192vamk"${attr_style(`left: ${stringify(x)}px; top: ${stringify(y)}px`)}><!--[-->`);
		const each_array = ensure_array_like(items());
		for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
			let item = each_array[$$index];
			if ("sep" in item) $$renderer.push(`<!--[0--><div class="sep svelte-192vamk"></div>`);
			else $$renderer.push(`<!--[-1--><button${attr_class("item svelte-192vamk", void 0, { "bold": item.bold })}${attr("disabled", item.enabled === false, true)}>${escape_html(item.label)}</button>`);
			$$renderer.push(`<!--]-->`);
		}
		$$renderer.push(`<!--]--></div>`);
	});
}
function Dialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		derived(() => false);
		let { title, onOk, onCancel, width = 240, okDisabled = false, okLabel = "OK", cancelLabel = "Cancel", buttonsStart, footer, status, children /** Sustituye el row Cancel/OK por botones propios (FindReplace:
		*  Cancel a la izquierda + Find Next/Replace/Replace All a la derecha).
		*  Esc/Enter y la pila modal siguen gestionándose aquí. */ } = $$props;
		$$renderer.push(`<div class="overlay svelte-1fqobbm"><div class="dialog svelte-1fqobbm"${attr_style(`width: ${stringify(width)}px`)} role="dialog" aria-modal="true"${attr("aria-label", title)}><div class="titlebar svelte-1fqobbm">${escape_html(title)}</div> <div class="content svelte-1fqobbm">`);
		children($$renderer);
		$$renderer.push(`<!----></div> <div class="buttons svelte-1fqobbm">`);
		if (footer) {
			$$renderer.push("<!--[0-->");
			footer($$renderer);
			$$renderer.push(`<!---->`);
		} else {
			$$renderer.push("<!--[-1-->");
			if (buttonsStart) {
				$$renderer.push("<!--[0-->");
				buttonsStart($$renderer);
				$$renderer.push(`<!----> <div class="grow svelte-1fqobbm"></div>`);
			} else $$renderer.push("<!--[-1-->");
			$$renderer.push(`<!--]--> <button class="btn svelte-1fqobbm">${escape_html(cancelLabel)}</button> <button class="btn primary svelte-1fqobbm"${attr("disabled", okDisabled, true)}>${escape_html(okLabel)}</button>`);
		}
		$$renderer.push(`<!--]--></div> `);
		if (status) {
			$$renderer.push(`<!--[0--><div class="statusbar svelte-1fqobbm">`);
			status($$renderer);
			$$renderer.push(`<!----></div>`);
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]--></div></div>`);
	});
}
// src/lib/components/dialogs/EditValueDialog.svelte
function EditValueDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let text = "";
		const ed = derived(() => editor.current);
		function submit() {
			applyValue(text);
		}
		if (ed() && ed().kind === "value") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Edit Value...",
				width: 236,
				onOk: submit,
				onCancel: closeEditor,
				children: ($$renderer) => {
					$$renderer.push(`<input class="field svelte-1tlr18f"${attr("value", text)}/> `);
					if (editor.error) $$renderer.push(`<!--[0--><div class="error svelte-1tlr18f">${escape_html(editor.error)}</div>`);
					else $$renderer.push("<!--[-1-->");
					$$renderer.push(`<!--]-->`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/EditStringDialog.svelte
function EditStringDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let text = "";
		const ed = derived(() => editor.current);
		if (ed() && ed().kind === "string") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Edit String...",
				width: 371,
				onOk: () => applyString(text),
				onCancel: closeEditor,
				children: ($$renderer) => {
					$$renderer.push(`<textarea class="field svelte-3ex0uh"${attr("rows", 6)}>`);
					const $$body = escape_html(text);
					if ($$body) $$renderer.push(`${$$body}`);
					$$renderer.push(`</textarea> `);
					if (editor.error) $$renderer.push(`<!--[0--><div class="error svelte-3ex0uh">${escape_html(editor.error)}</div>`);
					else $$renderer.push("<!--[-1-->");
					$$renderer.push(`<!--]-->`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/EditNameDialog.svelte
function EditNameDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let text = "";
		const ed = derived(() => editor.current);
		function submit() {
			const c = editor.current;
			if (!c) return;
			if (c.kind === "name") applyName(text);
			else if (c.kind === "file-root") applyFileRoot(text);
		}
		if (ed() && (ed().kind === "name" || ed().kind === "file-root")) {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Edit Name...",
				width: 236,
				onOk: submit,
				onCancel: closeEditor,
				children: ($$renderer) => {
					$$renderer.push(`<input class="field svelte-kow01b"${attr("value", text)}/> `);
					if (editor.error) $$renderer.push(`<!--[0--><div class="error svelte-kow01b">${escape_html(editor.error)}</div>`);
					else $$renderer.push("<!--[-1-->");
					$$renderer.push(`<!--]-->`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/CreateNodeDialog.svelte
function CreateNodeDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		const SIZED = /* @__PURE__ */ new Set([
			TAG_TYPE.TagByteArray,
			TAG_TYPE.TagIntArray,
			TAG_TYPE.TagShortArray,
			TAG_TYPE.TagLongArray
		]);
		let name = "";
		let size = "";
		const ed = derived(() => editor.current);
		const sized = derived(() => ed() && ed().kind === "create" ? SIZED.has(ed().tagType) : false);
		function submit() {
			applyCreate(name, size);
		}
		if (ed() && ed().kind === "create") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Create Tag...",
				width: 293,
				onOk: submit,
				onCancel: closeEditor,
				children: ($$renderer) => {
					$$renderer.push(`<div class="row svelte-qc0856"><label class="lbl svelte-qc0856" for="cn-name">Name:</label> <input id="cn-name" class="field svelte-qc0856"${attr("value", name)}/></div> <div class="row svelte-qc0856"><label${attr_class("lbl svelte-qc0856", void 0, { "disabled": !sized() })} for="cn-size">Size:</label> <input id="cn-size"${attr_class("field svelte-qc0856", void 0, { "disabled": !sized() })}${attr("disabled", !sized(), true)}${attr("value", size)}/></div> `);
					if (editor.error) $$renderer.push(`<!--[0--><div class="error svelte-qc0856">${escape_html(editor.error)}</div>`);
					else $$renderer.push("<!--[-1-->");
					$$renderer.push(`<!--]-->`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/HexEditorDialog.svelte
function HexEditorDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		const ed = derived(() => editor.current);
		derived(() => "0x" + 0 .toString(16).toUpperCase().padStart(4, "0"));
		derived(() => "Element 0");
		derived(() => "Overwrite");
		ed() && ed().kind;
		$$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/EditDialogs.svelte
function EditDialogs($$renderer) {
	EditValueDialog($$renderer, {});
	$$renderer.push(`<!----> `);
	EditStringDialog($$renderer, {});
	$$renderer.push(`<!----> `);
	EditNameDialog($$renderer, {});
	$$renderer.push(`<!----> `);
	CreateNodeDialog($$renderer, {});
	$$renderer.push(`<!----> `);
	HexEditorDialog($$renderer, {});
	$$renderer.push(`<!---->`);
}
// src/lib/components/dialogs/FindDialog.svelte
function FindDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let name = "";
		let value = "";
		let cbName = false;
		let cbValue = false;
		function onOk() {
			const cur = search.dialog;
			if (cur?.kind !== "find") return;
			doFind(cur.root, name, value);
		}
		if (derived(() => search.dialog)()?.kind === "find") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Find",
				width: 361,
				okLabel: "Find",
				onOk,
				onCancel: closeSearchDialog,
				children: ($$renderer) => {
					$$renderer.push(`<div class="form svelte-cipdnr"><div class="row svelte-cipdnr"><label class="cb svelte-cipdnr"><input type="checkbox"${attr("checked", cbName, true)}/> Name:</label> <input type="text" class="txt svelte-cipdnr"${attr("value", name)}/></div> <div class="row svelte-cipdnr"><label class="cb svelte-cipdnr"><input type="checkbox"${attr("checked", cbValue, true)}/> Value:</label> <input type="text" class="txt svelte-cipdnr"${attr("value", value)}/></div></div>`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/coords.ts
/** C# `FindBlock.Mod`: ((a % b) + b) % b — resultado siempre ≥ 0. */
function mod(a, b) {
	return (a % b + b) % b;
}
/** C# `int.TryParse` (FindBlock.ParseInt): signo opcional + dígitos, rango
*  i32; `null` si no parsea. Acepta espacios envolventes (TryParse los
*  ignora) y ceros a la izquierda. */
function parseInt32(s) {
	const t = s.trim();
	if (!/^[+-]?\d+$/.test(t)) return null;
	const v = Number(t);
	if (!Number.isSafeInteger(v) || v < -0x80000000 || v > 0x7fffffff) return null;
	return v;
}
/** `RegionFromBlock(block)` = (block >> 4) >> 5. */
function regionFromBlock(block) {
	return block >> 4 >> 5;
}
/** `ChunkFromBlock(block)` = block >> 4. */
function chunkFromBlock(block) {
	return block >> 4;
}
/** `LocalChunkFromBlock(block)` = Mod(block >> 4, 32). */
function localChunkFromBlock(block) {
	return mod(block >> 4, 32);
}
/** `LocalBlockFromBlock(block)` = Mod(block, 16). */
function localBlockFromBlock(block) {
	return mod(block, 16);
}
/** `RegionFromChunk(chunk)` = chunk >> 5. */
function regionFromChunk(chunk) {
	return chunk >> 5;
}
/** `LocalChunkFromChunk(chunk)` = Mod(chunk, 32). */
function localChunkFromChunk(chunk) {
	return mod(chunk, 32);
}
/** `BlockFromChunk(chunk)` (watermark) = "(start to end)". */
function blockFromChunkRange(chunk) {
	return `(${chunk * 16} to ${(chunk + 1) * 16 - 1})`;
}
/** `BlockFromChunk(chunk, localBlock)` = chunk * 16 + localBlock. */
function blockFromChunkLocal(chunk, localBlock) {
	return String(chunk * 16 + localBlock);
}
/** `LocalBlockFromChunk(chunk)` = "(0 to 15)" (constante). */
function localBlockFromChunk() {
	return "(0 to 15)";
}
/** `ChunkFromRegion(region)` (watermark) = "(start to end)". */
function chunkFromRegionRange(region) {
	return `(${region * 32} to ${(region + 1) * 32 - 1})`;
}
/** `BlockFromRegion(region)` (watermark) = "(start to end)". */
function blockFromRegionRange(region) {
	return `(${region * 512} to ${(region + 1) * 512 - 1})`;
}
/** `LocalChunkFromRegion(region)` = "(0 to 31)" (constante). */
function localChunkFromRegion() {
	return "(0 to 31)";
}
/** `LocalBlockFromRegion(region)` = "(0 to 15)" (constante). */
function localBlockFromRegion() {
	return "(0 to 15)";
}
/** `RegionFromLocalChunk(localChunk)` = "(ANY)" (constante). */
function regionFromLocalChunk() {
	return "(ANY)";
}
/** `ChunkFromLocalChunk(localChunk)` = "(ANY)" (constante). */
function chunkFromLocalChunkAny() {
	return "(ANY)";
}
/** `ChunkFromLocalChunk(region, localChunk)` = region * 32 + localChunk. */
function chunkFromLocalChunk(region, localChunk) {
	return String(region * 32 + localChunk);
}
/** `BlockFromLocalChunk(localChunk)` = "(ANY)" (constante). */
function blockFromLocalChunkAny() {
	return "(ANY)";
}
/** `BlockFromLocalChunk(region, localChunk)` = BlockFromChunk(region*32+lc). */
function blockFromLocalChunkRange(region, localChunk) {
	return blockFromChunkRange(region * 32 + localChunk);
}
/** `LocalBlockFromLocalChunk(...)` = "(0 to 15)" (constante, ambas sobrecargas). */
function localBlockFromLocalChunk() {
	return "(0 to 15)";
}
/** `RegionFromLocalBlock(localBlock)` = "(ANY)" (constante). */
function regionFromLocalBlock() {
	return "(ANY)";
}
/** `ChunkFromLocalBlock(localBlock)` = "(ANY)" (constante). */
function chunkFromLocalBlockAny() {
	return "(ANY)";
}
/** `ChunkFromLocalBlock(region, localChunk, localBlock)` = region * 32 + localChunk. */
function chunkFromLocalBlock(region, localChunk) {
	return String(region * 32 + localChunk);
}
/** `BlockFromLocalBlock(localBlock)` = "(ANY)" (constante). */
function blockFromLocalBlockAny() {
	return "(ANY)";
}
/** `BlockFromLocalBlock(region, localChunk, localBlock)` = r*512 + lc*16 + lb. */
function blockFromLocalBlock(region, localChunk, localBlock) {
	return String(region * 32 * 16 + localChunk * 16 + localBlock);
}
// src/lib/components/dialogs/ChunkFinderDialog.svelte
function ChunkFinderDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		function mkBox() {
			return {
				text: "",
				wm: "Type here",
				active: true
			};
		}
		function boxOf(g, k) {
			return k === "region" ? g.bRegion : k === "chunk" ? g.bChunk : k === "block" ? g.bBlock : k === "localChunk" ? g.bLocalChunk : g.bLocalBlock;
		}
		function display(b) {
			return b.active ? b.wm : b.text;
		}
		function applyValueToBox(b, value, primary) {
			if (primary) {
				b.active = false;
				b.text = value;
			} else {
				b.wm = value;
				b.active = true;
			}
		}
		function applyRegion(g, value, primary) {
			g.region = parseInt32(value);
			applyValueToBox(g.bRegion, value, primary);
			if (primary && g.region !== null) {
				if (g.localChunk !== null && !g.bLocalChunk.active) {
					applyChunk(g, chunkFromLocalChunk(g.region, g.localChunk), false);
					if (g.localBlock !== null && !g.bLocalBlock.active) applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
					else {
						applyBlock(g, blockFromLocalChunkRange(g.region, g.localChunk), false);
						applyLocalBlock(g, localBlockFromLocalChunk(), false);
					}
				} else {
					applyChunk(g, chunkFromRegionRange(g.region), false);
					applyBlock(g, blockFromRegionRange(g.region), false);
					applyLocalChunk(g, localChunkFromRegion(), false);
					applyLocalBlock(g, localBlockFromRegion(), false);
				}
			}
		}
		function applyChunk(g, value, primary) {
			g.chunk = parseInt32(value);
			applyValueToBox(g.bChunk, value, primary);
			if (primary && g.chunk !== null) {
				applyRegion(g, String(regionFromChunk(g.chunk)), false);
				applyLocalChunk(g, String(localChunkFromChunk(g.chunk)), false);
				if (g.localBlock !== null && !g.bLocalBlock.active) applyBlock(g, blockFromChunkLocal(g.chunk, g.localBlock), false);
				else {
					applyBlock(g, blockFromChunkRange(g.chunk), false);
					applyLocalBlock(g, localBlockFromChunk(), false);
				}
			}
		}
		function applyBlock(g, value, primary) {
			g.block = parseInt32(value);
			applyValueToBox(g.bBlock, value, primary);
			if (primary && g.block !== null) {
				applyRegion(g, String(regionFromBlock(g.block)), false);
				applyChunk(g, String(chunkFromBlock(g.block)), false);
				applyLocalChunk(g, String(localChunkFromBlock(g.block)), false);
				applyLocalBlock(g, String(localBlockFromBlock(g.block)), false);
			}
		}
		function applyLocalChunk(g, value, primary) {
			g.localChunk = parseInt32(value);
			applyValueToBox(g.bLocalChunk, value, primary);
			if (primary && g.localChunk !== null) {
				if (g.region !== null) {
					applyChunk(g, chunkFromLocalChunk(g.region, g.localChunk), false);
					if (g.localBlock !== null && !g.bLocalBlock.active) applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
					else {
						applyBlock(g, blockFromLocalChunkRange(g.region, g.localChunk), false);
						applyLocalBlock(g, localBlockFromLocalChunk(), false);
					}
				} else {
					applyRegion(g, regionFromLocalChunk(), false);
					applyChunk(g, chunkFromLocalChunkAny(), false);
					applyBlock(g, blockFromLocalChunkAny(), false);
					applyLocalBlock(g, localBlockFromLocalChunk(), false);
				}
			}
		}
		function applyLocalBlock(g, value, primary) {
			g.localBlock = parseInt32(value);
			applyValueToBox(g.bLocalBlock, value, primary);
			if (primary && g.localBlock !== null) {
				if (g.region !== null && g.localChunk !== null && !g.bLocalChunk.active) {
					applyChunk(g, chunkFromLocalBlock(g.region, g.localChunk), false);
					applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
				} else {
					applyRegion(g, regionFromLocalBlock(), false);
					applyChunk(g, chunkFromLocalBlockAny(), false);
					applyBlock(g, blockFromLocalBlockAny(), false);
				}
			}
		}
		function makeGroup() {
			const g = {
				region: null,
				chunk: null,
				block: null,
				localChunk: null,
				localBlock: null,
				bRegion: mkBox(),
				bChunk: mkBox(),
				bBlock: mkBox(),
				bLocalChunk: mkBox(),
				bLocalBlock: mkBox()
			};
			applyRegion(g, "0", true);
			return g;
		}
		const gX = makeGroup();
		const gZ = makeGroup();
		const scopeRoot = search.dialog?.kind === "chunkfinder" ? search.dialog.root : -1;
		const canFind = derived(() => gX.localChunk !== null && gZ.localChunk !== null);
		async function onFind() {
			const rx = gX.region;
			const rz = gZ.region;
			if (rx === null || rz === null) {
				closeSearchDialog();
				showMessage("Chunk not found.");
				return;
			}
			await doFindChunk(scopeRoot, rx, rz, gX.localChunk, gZ.localChunk);
		}
		const d = derived(() => search.dialog);
		const sections = [
			{
				key: "region",
				label: "Region"
			},
			{
				key: "chunk",
				label: "Chunk"
			},
			{
				key: "block",
				label: "Block"
			},
			{
				key: "localChunk",
				label: "Local Chunk"
			},
			{
				key: "localBlock",
				label: "Local Block"
			}
		];
		if (d()?.kind === "chunkfinder") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Chunk Finder",
				width: 470,
				okLabel: "Find Chunk",
				okDisabled: !canFind(),
				onOk: onFind,
				onCancel: closeSearchDialog,
				children: ($$renderer) => {
					$$renderer.push(`<div class="grid svelte-18gnldj"><!--[-->`);
					const each_array = ensure_array_like(sections.slice(0, 3));
					for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
						let sec = each_array[$$index];
						$$renderer.push(`<fieldset class="grp svelte-18gnldj"><legend class="svelte-18gnldj">${escape_html(sec.label)}</legend> <div class="axis svelte-18gnldj"><label${attr("for", `cf-${stringify(sec.key)}-x`)} class="svelte-18gnldj">X:</label> <input${attr("id", `cf-${stringify(sec.key)}-x`)}${attr("data-cf-first", sec.key === "region" ? "" : void 0)}${attr("value", display(boxOf(gX, sec.key)))} class="svelte-18gnldj"/></div> <div class="axis svelte-18gnldj"><label${attr("for", `cf-${stringify(sec.key)}-z`)} class="svelte-18gnldj">Z:</label> <input${attr("id", `cf-${stringify(sec.key)}-z`)}${attr("value", display(boxOf(gZ, sec.key)))} class="svelte-18gnldj"/></div></fieldset>`);
					}
					$$renderer.push(`<!--]--> <div class="spacer svelte-18gnldj"></div> <!--[-->`);
					const each_array_1 = ensure_array_like(sections.slice(3));
					for (let $$index_1 = 0, $$length = each_array_1.length; $$index_1 < $$length; $$index_1++) {
						let sec = each_array_1[$$index_1];
						$$renderer.push(`<fieldset class="grp svelte-18gnldj"><legend class="svelte-18gnldj">${escape_html(sec.label)}</legend> <div class="axis svelte-18gnldj"><label${attr("for", `cf-${stringify(sec.key)}-x`)} class="svelte-18gnldj">X:</label> <input${attr("id", `cf-${stringify(sec.key)}-x`)}${attr("value", display(boxOf(gX, sec.key)))} class="svelte-18gnldj"/></div> <div class="axis svelte-18gnldj"><label${attr("for", `cf-${stringify(sec.key)}-z`)} class="svelte-18gnldj">Z:</label> <input${attr("id", `cf-${stringify(sec.key)}-z`)}${attr("value", display(boxOf(gZ, sec.key)))} class="svelte-18gnldj"/></div></fieldset>`);
					}
					$$renderer.push(`<!--]--></div>`);
				},
				$$slots: { default: true }
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/RuleEditorDialog.svelte
function RuleEditorDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { family, title, initialName = "", initialValue = "", initialOp = "Equals", onSubmit, onCancel } = $$props;
		const OPS = {
			numeric: [
				"Equals",
				"NotEquals",
				"GreaterThan",
				"LessThan",
				"Any"
			],
			string: [
				"Equals",
				"NotEquals",
				"Contains",
				"NotContains",
				"StartsWith",
				"EndsWith",
				"Any"
			],
			wildcard: [
				"Equals",
				"NotEquals",
				"Any"
			]
		};
		const ops = derived(() => OPS[family]);
		let name = initialName;
		let value = initialValue;
		let op = initialOp;
		let error = null;
		/** long.TryParse || double.TryParse (ValueRuleForm.TryParseValue). */
		function valueParses(t) {
			const s = t.trim();
			if (/^[+-]?\d+$/.test(s)) return true;
			return /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(s);
		}
		function onOk() {
			if (name === "") {
				error = family === "numeric" ? "Rule missing name or value" : "Rule missing name";
				return;
			}
			if (family === "numeric" && op !== "Any" && !valueParses(value)) {
				error = "Rule missing name or value";
				return;
			}
			onSubmit({
				name,
				value,
				op
			});
		}
		Dialog($$renderer, {
			title,
			width: 273,
			onOk,
			onCancel,
			children: ($$renderer) => {
				$$renderer.push(`<fieldset class="rule-group svelte-h67k97"><legend class="svelte-h67k97">Rule</legend> <div class="row svelte-h67k97"><label for="rule-name" class="svelte-h67k97">Tag Name:</label> <input id="rule-name" type="text"${attr("value", name)} class="svelte-h67k97"/></div> <div class="row svelte-h67k97"><span class="combo-spacer svelte-h67k97"></span> `);
				$$renderer.select({
					value: op,
					class: ""
				}, ($$renderer) => {
					$$renderer.push(`<!--[-->`);
					const each_array = ensure_array_like(ops());
					for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
						let o = each_array[$$index];
						$$renderer.option({ value: o }, ($$renderer) => {
							$$renderer.push(`${escape_html(o)}`);
						});
					}
					$$renderer.push(`<!--]-->`);
				}, "svelte-h67k97");
				$$renderer.push(`</div> <div class="row svelte-h67k97"><label for="rule-value" class="svelte-h67k97">Tag Value:</label> <input id="rule-value" type="text"${attr("value", value)} class="svelte-h67k97"/></div> `);
				if (error) $$renderer.push(`<!--[0--><div class="err svelte-h67k97">${escape_html(error)}</div>`);
				else $$renderer.push("<!--[-1-->");
				$$renderer.push(`<!--]--></fieldset>`);
			},
			$$slots: { default: true }
		});
	});
}
// src/lib/components/dialogs/ReplTagEditorDialog.svelte
function ReplTagEditorDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { tagType, initialName = "", initialValue = "", initialSize = "", 
		/** Nombres ya usados (otros entries) — check de duplicado. */
		otherNames = [], onSubmit, onCancel } = $$props;
		const SIZED = /* @__PURE__ */ new Set([
			TAG_TYPE.TagByteArray,
			TAG_TYPE.TagIntArray,
			TAG_TYPE.TagShortArray,
			TAG_TYPE.TagLongArray
		]);
		const sized = derived(() => SIZED.has(tagType));
		const isString = derived(() => tagType === TAG_TYPE.TagString);
		const containerType = derived(() => tagType === TAG_TYPE.TagList || tagType === TAG_TYPE.TagCompound);
		let name = initialName;
		let value = initialValue;
		let size = initialSize;
		let error = null;
		function elemBytes(tt) {
			switch (tt) {
				case TAG_TYPE.TagShortArray: return 2;
				case TAG_TYPE.TagIntArray: return 4;
				case TAG_TYPE.TagLongArray: return 8;
				default: return 1;
			}
		}
		/** Normaliza el valor de un escalar/string al submit (mirror de
		*  `search::build_repl_tag`: parseo por tipo con fallback al default). */
		function normalizeValue() {
			if (isString()) return value;
			const t = value.trim();
			const intOk = (lo, hi) => {
				if (!/^[+-]?\d+$/.test(t)) return "0";
				const v = Number(t);
				if (!Number.isSafeInteger(v) || v < lo || v > hi) return "0";
				return String(v);
			};
			switch (tagType) {
				case TAG_TYPE.TagByte: return intOk(-128, 127);
				case TAG_TYPE.TagShort: return intOk(-32768, 32767);
				case TAG_TYPE.TagInt: return intOk(-0x80000000, 0x7fffffff);
				case TAG_TYPE.TagLong: return intOk(Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER);
				case TAG_TYPE.TagFloat:
				case TAG_TYPE.TagDouble: {
					if (!/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(t)) return "0";
					const f = Number(t);
					return Number.isFinite(f) ? String(f) : "0";
				}
				default: return "0";
			}
		}
		function submit() {
			const n = name.trim();
			if (n === "") {
				error = "You must provide a nonempty name.";
				return;
			}
			if (otherNames.includes(n)) {
				error = "Duplicate name provided.";
				return;
			}
			let bytes = [];
			if (sized()) {
				const sz = parseInt32(size);
				if (sz === null) {
					error = "Size must be a valid integer value.";
					return;
				}
				bytes = new Array(Math.max(0, sz) * elemBytes(tagType)).fill(0);
			}
			onSubmit({
				name: n,
				tagType,
				value: normalizeValue(),
				bytes
			});
		}
		Dialog($$renderer, {
			title: initialName === "" ? "Create Tag..." : "Edit Value...",
			width: 293,
			onOk: submit,
			onCancel,
			children: ($$renderer) => {
				$$renderer.push(`<div class="row svelte-147tqx8"><label class="lbl svelte-147tqx8" for="rt-name">Name:</label> <input id="rt-name" class="field svelte-147tqx8"${attr("value", name)}/></div> `);
				if (!sized() && !containerType()) $$renderer.push(`<!--[0--><div class="row svelte-147tqx8"><label class="lbl svelte-147tqx8" for="rt-value">Value:</label> <input id="rt-value" class="field svelte-147tqx8"${attr("value", value)}/></div>`);
				else $$renderer.push("<!--[-1-->");
				$$renderer.push(`<!--]--> `);
				if (sized()) $$renderer.push(`<!--[0--><div class="row svelte-147tqx8"><label class="lbl svelte-147tqx8" for="rt-size">Size:</label> <input id="rt-size" class="field svelte-147tqx8"${attr("value", size)}/></div>`);
				else $$renderer.push("<!--[-1-->");
				$$renderer.push(`<!--]--> `);
				if (error) $$renderer.push(`<!--[0--><div class="error svelte-147tqx8">${escape_html(error)}</div>`);
				else $$renderer.push("<!--[-1-->");
				$$renderer.push(`<!--]-->`);
			},
			$$slots: { default: true }
		});
	});
}
// src/lib/components/dialogs/FindReplaceDialog.svelte
function FindReplaceDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		const d = derived(() => search.dialog);
		/** Normalizado: enteros/floats → texto del valor parseado; string/wildcard → crudo. */
		/** Operador como nombre de enum del combo (Equals, NotEquals, …, Any). */
		let scopeRoot = search.dialog?.kind === "findreplace" ? search.dialog.root : -1;
		const ruleRoot = {
			kind: "root",
			rules: [],
			name: "",
			value: "",
			op: "",
			expanded: true
		};
		let selRule = null;
		let repls = [];
		let selRepl = null;
		let deleteMatched = false;
		let ruleEditor = null;
		let replEditor = null;
		function isGroup(n) {
			return n.kind === "root" || n.kind === "union" || n.kind === "intersect";
		}
		function selectedOrRoot() {
			return selRule ?? ruleRoot;
		}
		function findParent(target, cur = ruleRoot) {
			for (const c of cur.rules) {
				if (c === target) return cur;
				const r = findParent(target, c);
				if (r) return r;
			}
			return null;
		}
		const ruleRows = derived(() => {
			const out = [];
			const walk = (n, depth) => {
				out.push({
					node: n,
					depth,
					hasChildren: n.rules.length > 0
				});
				if (n.expanded) for (const c of n.rules) walk(c, depth + 1);
			};
			walk(ruleRoot, 0);
			return out;
		});
		const NUM_OP = {
			Equals: "=",
			NotEquals: "!=",
			GreaterThan: ">",
			LessThan: "<",
			Any: "ANY"
		};
		const STR_OP = {
			Equals: "=",
			NotEquals: "!=",
			Contains: "Contains",
			NotContains: "Does not Contain",
			StartsWith: "Begins With",
			EndsWith: "Ends With",
			Any: "ANY"
		};
		const WILD_OP = {
			Equals: "=",
			NotEquals: "!=",
			Any: "ANY"
		};
		function opDisplay(kind, op) {
			return (kind === "string" ? STR_OP : kind === "wildcard" ? WILD_OP : NUM_OP)[op] ?? op;
		}
		/** `SearchRule.NodeDisplay` (string.Format "{0} {1} {2}"; Any omite el valor). */
		function ruleDisplay(n) {
			switch (n.kind) {
				case "root": return "Search Rules";
				case "union": return "Match Any";
				case "intersect": return "Match All";
				case "string": {
					const v = n.op === "Any" ? "" : `"${n.value}"`;
					return `${n.name} ${opDisplay(n.kind, n.op)} ${v}`;
				}
				default: {
					const v = n.op === "Any" ? "" : n.value;
					return `${n.name} ${opDisplay(n.kind, n.op)} ${v}`;
				}
			}
		}
		/** long.TryParse → double.TryParse → (long) → 0 (ValueRuleForm.TagValueAsLong). */
		function parseValueLong(s) {
			const t = s.trim();
			if (/^[+-]?\d+$/.test(t)) {
				const v = Number(t);
				if (Number.isSafeInteger(v)) return v;
				return v;
			}
			const f = Number(t);
			if (t !== "" && Number.isFinite(f)) return Math.trunc(f);
			return 0;
		}
		/** double.TryParse → 0 (ValueRuleForm.TagValueAsDouble). */
		function parseValueDouble(s) {
			const t = s.trim();
			if (/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(t)) return Number(t);
			return 0;
		}
		/** Normaliza el valor de una regla al submit (mirror de `search::to_search_rule`). */
		function normalizeRuleValue(kind, text) {
			switch (kind) {
				case "byte":
				case "short":
				case "int":
				case "long": return String(parseValueLong(text));
				case "float":
				case "double": return String(parseValueDouble(text));
				default: return text;
			}
		}
		const RULE_ICON = {
			byte: "document-attribute-b",
			short: "document-attribute-s",
			int: "document-attribute-i",
			long: "document-attribute-l",
			float: "document-attribute-f",
			double: "document-attribute-d",
			string: "edit-small-caps"
		};
		function addRule(parent, child) {
			parent.rules.push(child);
			parent.expanded = true;
		}
		function onEditRule() {
			const n = selRule;
			if (!n || isGroup(n)) return;
			ruleEditor = {
				mode: "edit",
				node: n
			};
		}
		function onDeleteRule() {
			const n = selRule;
			if (!n || n === ruleRoot) return;
			const p = findParent(n);
			if (!p) return;
			const i = p.rules.indexOf(n);
			if (i >= 0) p.rules.splice(i, 1);
			selRule = null;
		}
		function onCreateGroup(kind) {
			const p = selectedOrRoot();
			if (!isGroup(p)) return;
			addRule(p, {
				kind,
				rules: [],
				name: "",
				value: "",
				op: "",
				expanded: true
			});
		}
		const LEAF = {
			byte: {
				family: "numeric",
				title: "Edit Byte Tag Rule"
			},
			short: {
				family: "numeric",
				title: "Edit Short Tag Rule"
			},
			int: {
				family: "numeric",
				title: "Edit Int Tag Rule"
			},
			long: {
				family: "numeric",
				title: "Edit Long Tag Rule"
			},
			float: {
				family: "numeric",
				title: "Edit Float Tag Rule"
			},
			double: {
				family: "numeric",
				title: "Edit Double Tag Rule"
			},
			string: {
				family: "string",
				title: "Edit String Tag Rule"
			},
			wildcard: {
				family: "wildcard",
				title: "Edit Wildcard Rule"
			}
		};
		function onCreateLeaf(kind) {
			const p = selectedOrRoot();
			if (!isGroup(p)) return;
			ruleEditor = {
				mode: "create",
				parent: p,
				kind
			};
		}
		/** Familia + título del editor de reglas (create: kind nuevo; edit: kind de
		*  la hoja — siempre LeafKind porque onEditRule gatea grupos). */
		function ruleEdLeafKind() {
			const ed = ruleEditor;
			return ed ? ed.mode === "create" ? ed.kind : ed.node.kind : "byte";
		}
		function ruleEdFamily() {
			return LEAF[ruleEdLeafKind()].family;
		}
		function ruleEdTitle() {
			return ruleEditor === null ? "" : LEAF[ruleEdLeafKind()].title;
		}
		function onRuleSubmit(r) {
			const ed = ruleEditor;
			ruleEditor = null;
			if (!ed) return;
			if (ed.mode === "create") addRule(ed.parent, {
				kind: ed.kind,
				rules: [],
				name: r.name,
				value: normalizeRuleValue(ed.kind, r.value),
				op: r.op,
				expanded: true
			});
			else {
				ed.node.name = r.name;
				ed.node.value = normalizeRuleValue(ed.node.kind, r.value);
				ed.node.op = r.op;
			}
		}
		const SIZED = /* @__PURE__ */ new Set([
			TAG_TYPE.TagByteArray,
			TAG_TYPE.TagIntArray,
			TAG_TYPE.TagShortArray,
			TAG_TYPE.TagLongArray
		]);
		function elemBytes(tt) {
			switch (tt) {
				case TAG_TYPE.TagShortArray: return 2;
				case TAG_TYPE.TagIntArray: return 4;
				case TAG_TYPE.TagLongArray: return 8;
				default: return 1;
			}
		}
		/** Display de la fila (upstream `name: Tag.ToString()`; los arrays serían
		*  "System.Byte[]" — aquí un contador práctico, desviación cosmética). */
		function replDisplay(e) {
			const prefix = e.name === "" ? "" : `${e.name}: `;
			switch (e.tagType) {
				case TAG_TYPE.TagByteArray: return `${prefix}[${e.bytes?.length ?? 0} bytes]`;
				case TAG_TYPE.TagIntArray:
				case TAG_TYPE.TagShortArray:
				case TAG_TYPE.TagLongArray: return `${prefix}[${Math.floor((e.bytes?.length ?? 0) / elemBytes(e.tagType))}]`;
				case TAG_TYPE.TagList: return `${prefix}list`;
				case TAG_TYPE.TagCompound: return `${prefix}compound`;
				default: return `${prefix}${e.value ?? ""}`;
			}
		}
		function onEditRepl() {
			if (selRepl) replEditor = {
				mode: "edit",
				entry: selRepl
			};
		}
		function onDeleteRepl() {
			if (!selRepl) return;
			const i = repls.indexOf(selRepl);
			if (i >= 0) repls.splice(i, 1);
			selRepl = null;
		}
		function onCreateRepl(tagType) {
			replEditor = {
				mode: "create",
				tagType
			};
		}
		function onReplSubmit(tag) {
			const ed = replEditor;
			replEditor = null;
			if (!ed) return;
			if (ed.mode === "create") {
				repls.push(tag);
				selRepl = tag;
			} else {
				const i = repls.indexOf(ed.entry);
				if (i >= 0) repls[i] = tag;
				selRepl = tag;
			}
		}
		function replEditorInitial() {
			const ed = replEditor;
			if (!ed) return {
				name: "",
				value: "",
				size: "",
				otherNames: []
			};
			if (ed.mode === "edit") {
				const e = ed.entry;
				const size = SIZED.has(e.tagType) ? String(Math.floor((e.bytes?.length ?? 0) / elemBytes(e.tagType))) : "";
				return {
					name: e.name,
					value: e.value ?? "",
					size,
					otherNames: repls.filter((r) => r !== e).map((r) => r.name)
				};
			}
			const tt = ed.tagType;
			return {
				name: "",
				value: SIZED.has(tt) || tt === TAG_TYPE.TagList || tt === TAG_TYPE.TagCompound ? "" : "0",
				size: "",
				otherNames: repls.map((r) => r.name)
			};
		}
		function scopeChain() {
			const out = [];
			let cur = app.nodes.get(scopeRoot);
			while (cur) {
				out.unshift(cur);
				cur = cur.parent !== null ? app.nodes.get(cur.parent) : void 0;
			}
			return out;
		}
		const chain = derived(() => scopeChain());
		async function onCancel() {
			await ruleReset();
			closeSearchDialog();
		}
		const findTools = [
			{
				key: "edit",
				label: "Edit",
				icon: "tb-edit",
				tip: "Edit Selected Rule",
				fn: onEditRule
			},
			{
				key: "del",
				label: "Del",
				icon: "tb-delete",
				tip: "Delete Selected Rule",
				fn: onDeleteRule
			},
			{ key: "sep1" },
			{
				key: "and",
				label: "AND",
				tip: "Add Match-All Group",
				fn: () => onCreateGroup("intersect")
			},
			{
				key: "or",
				label: "OR",
				tip: "Add Match-Any Group",
				fn: () => onCreateGroup("union")
			},
			{ key: "sep2" },
			{
				key: "any",
				label: "ANY",
				tip: "Add Any-Type Tag Rule",
				fn: () => onCreateLeaf("wildcard")
			},
			{
				key: "byte",
				icon: "addtag-byte",
				tip: "Add Byte Tag Rule",
				fn: () => onCreateLeaf("byte")
			},
			{
				key: "short",
				icon: "addtag-short",
				tip: "Add Short Tag Rule",
				fn: () => onCreateLeaf("short")
			},
			{
				key: "int",
				icon: "addtag-int",
				tip: "Add Int Tag Rule",
				fn: () => onCreateLeaf("int")
			},
			{
				key: "long",
				icon: "addtag-long",
				tip: "Add Long Tag Rule",
				fn: () => onCreateLeaf("long")
			},
			{
				key: "float",
				icon: "addtag-float",
				tip: "Add Float Tag Rule",
				fn: () => onCreateLeaf("float")
			},
			{
				key: "double",
				icon: "addtag-double",
				tip: "Add Double Tag Rule",
				fn: () => onCreateLeaf("double")
			},
			{
				key: "string",
				icon: "addtag-string",
				tip: "Add Text Tag Rule",
				fn: () => onCreateLeaf("string")
			}
		];
		const replTools = [
			{
				key: "edit",
				label: "Edit",
				icon: "tb-edit",
				tip: "Edit Selected Tag",
				fn: onEditRepl
			},
			{
				key: "del",
				label: "Del",
				icon: "tb-delete",
				tip: "Delete Selected Tag",
				fn: onDeleteRepl
			},
			{ key: "sep1" },
			{
				key: "byte",
				icon: "addtag-byte",
				tip: "Add Byte Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagByte)
			},
			{
				key: "short",
				icon: "addtag-short",
				tip: "Add Short Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagShort)
			},
			{
				key: "int",
				icon: "addtag-int",
				tip: "Add Int Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagInt)
			},
			{
				key: "long",
				icon: "addtag-long",
				tip: "Add Long Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagLong)
			},
			{
				key: "float",
				icon: "addtag-float",
				tip: "Add Float Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagFloat)
			},
			{
				key: "double",
				icon: "addtag-double",
				tip: "Add Double Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagDouble)
			},
			{
				key: "bytearray",
				icon: "addtag-bytearray",
				tip: "Add Byte Array Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagByteArray)
			},
			{
				key: "intarray",
				icon: "addtag-intarray",
				tip: "Add Int Array Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagIntArray)
			},
			{
				key: "longarray",
				icon: "addtag-longarray",
				tip: "Add Long Array Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagLongArray)
			},
			{
				key: "string",
				icon: "addtag-string",
				tip: "Add String Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagString)
			},
			{
				key: "list",
				icon: "addtag-list",
				tip: "Add List Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagList)
			},
			{
				key: "compound",
				icon: "addtag-compound",
				tip: "Add Compound Tag",
				fn: () => onCreateRepl(TAG_TYPE.TagCompound)
			}
		];
		const edInit = derived(() => replEditorInitial());
		function footerButtons($$renderer) {
			$$renderer.push(`<button class="btn">Cancel</button> <div class="grow svelte-znqo87"></div> <button class="btn">Find Next</button> <button class="btn">Replace</button> <button class="btn">Replace All</button>`);
		}
		if (d()?.kind === "findreplace") {
			$$renderer.push("<!--[0-->");
			Dialog($$renderer, {
				title: "Find and Replace",
				width: 718,
				onOk: () => {},
				onCancel,
				footer: footerButtons,
				children: ($$renderer) => {
					$$renderer.push(`<div class="crumbs svelte-znqo87"><!--[-->`);
					const each_array = ensure_array_like(chain());
					for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
						let m = each_array[$$index];
						$$renderer.push(`<button${attr_class("crumb svelte-znqo87", void 0, { "cur": m.id === scopeRoot })}>${escape_html(m.pathName)}</button>`);
					}
					$$renderer.push(`<!--]--></div> <div class="panels svelte-znqo87"><fieldset class="panel svelte-znqo87"><legend class="svelte-znqo87">Find</legend> <div class="toolrow svelte-znqo87"><!--[-->`);
					const each_array_1 = ensure_array_like(findTools);
					for (let $$index_1 = 0, $$length = each_array_1.length; $$index_1 < $$length; $$index_1++) {
						let t = each_array_1[$$index_1];
						if (t.key.startsWith("sep")) $$renderer.push(`<!--[0--><span class="tsep svelte-znqo87"></span>`);
						else {
							$$renderer.push(`<!--[-1--><button class="tool svelte-znqo87"${attr("title", t.tip)}>`);
							if (t.icon) $$renderer.push(`<!--[0--><img${attr("src", `/icons/${stringify(t.icon)}.png`)} alt="" width="14" height="14"/>`);
							else $$renderer.push("<!--[-1-->");
							$$renderer.push(`<!--]--> ${escape_html(t.label)}</button>`);
						}
						$$renderer.push(`<!--]-->`);
					}
					$$renderer.push(`<!--]--></div> <div class="tree svelte-znqo87"><!--[-->`);
					const each_array_2 = ensure_array_like(ruleRows());
					for (let $$index_2 = 0, $$length = each_array_2.length; $$index_2 < $$length; $$index_2++) {
						let row = each_array_2[$$index_2];
						$$renderer.push(`<div${attr_class("trow svelte-znqo87", void 0, { "selected": selRule === row.node })}${attr_style(`padding-left: ${stringify(4 + row.depth * 14)}px`)}>`);
						if (isGroup(row.node)) $$renderer.push(`<!--[0--><button class="caret svelte-znqo87">${escape_html(row.node.expanded ? "▼" : "▶")}</button>`);
						else $$renderer.push(`<!--[-1--><span class="caret-spacer svelte-znqo87"></span>`);
						$$renderer.push(`<!--]--> `);
						if (RULE_ICON[row.node.kind]) $$renderer.push(`<!--[0--><img class="ricon svelte-znqo87"${attr("src", `/icons/${stringify(RULE_ICON[row.node.kind])}.png`)} alt="" width="14" height="14"/>`);
						else $$renderer.push("<!--[-1-->");
						$$renderer.push(`<!--]--> <span class="rtext svelte-znqo87">${escape_html(ruleDisplay(row.node))}</span></div>`);
					}
					$$renderer.push(`<!--]--></div></fieldset> <fieldset class="panel svelte-znqo87"><legend class="svelte-znqo87">Replace</legend> <div class="toolrow svelte-znqo87"><!--[-->`);
					const each_array_3 = ensure_array_like(replTools);
					for (let $$index_3 = 0, $$length = each_array_3.length; $$index_3 < $$length; $$index_3++) {
						let t = each_array_3[$$index_3];
						if (t.key.startsWith("sep")) $$renderer.push(`<!--[0--><span class="tsep svelte-znqo87"></span>`);
						else {
							$$renderer.push(`<!--[-1--><button class="tool svelte-znqo87"${attr("title", t.tip)}>`);
							if (t.icon) $$renderer.push(`<!--[0--><img${attr("src", `/icons/${stringify(t.icon)}.png`)} alt="" width="14" height="14"/>`);
							else $$renderer.push("<!--[-1-->");
							$$renderer.push(`<!--]--> ${escape_html(t.label)}</button>`);
						}
						$$renderer.push(`<!--]-->`);
					}
					$$renderer.push(`<!--]--></div> <div class="tree svelte-znqo87">`);
					const each_array_4 = ensure_array_like(repls);
					if (each_array_4.length !== 0) {
						$$renderer.push("<!--[-->");
						for (let $$index_4 = 0, $$length = each_array_4.length; $$index_4 < $$length; $$index_4++) {
							let e = each_array_4[$$index_4];
							$$renderer.push(`<div${attr_class("trow svelte-znqo87", void 0, { "selected": selRepl === e })}><span class="rtext svelte-znqo87">${escape_html(replDisplay(e))}</span></div>`);
						}
					} else $$renderer.push(`<!--[!--><div class="empty svelte-znqo87">Replacement Tags</div>`);
					$$renderer.push(`<!--]--></div> <label class="delcheck svelte-znqo87"><input type="checkbox"${attr("checked", deleteMatched, true)}/> Delete matched tags before applying replacements.</label></fieldset></div>`);
				},
				$$slots: { default: true }
			});
			$$renderer.push(`<!----> `);
			if (ruleEditor) {
				$$renderer.push("<!--[0-->");
				RuleEditorDialog($$renderer, {
					family: ruleEdFamily(),
					title: ruleEdTitle(),
					initialName: ruleEditor.mode === "edit" ? ruleEditor.node.name : "",
					initialValue: ruleEditor.mode === "edit" ? ruleEditor.node.value : "",
					initialOp: ruleEditor.mode === "edit" ? ruleEditor.node.op : "Equals",
					onSubmit: onRuleSubmit,
					onCancel: () => ruleEditor = null
				});
			} else $$renderer.push("<!--[-1-->");
			$$renderer.push(`<!--]--> `);
			if (replEditor) {
				$$renderer.push("<!--[0-->");
				ReplTagEditorDialog($$renderer, {
					tagType: replEditor.mode === "create" ? replEditor.tagType : replEditor.entry.tagType,
					initialName: edInit().name,
					initialValue: edInit().value,
					initialSize: edInit().size,
					otherNames: edInit().otherNames,
					onSubmit: onReplSubmit,
					onCancel: () => replEditor = null
				});
			} else $$renderer.push("<!--[-1-->");
			$$renderer.push(`<!--]-->`);
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/SearchDialogs.svelte
function SearchDialogs($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		if (search.dialog?.kind === "find") {
			$$renderer.push("<!--[0-->");
			FindDialog($$renderer, {});
		} else if (search.dialog?.kind === "chunkfinder") {
			$$renderer.push("<!--[1-->");
			ChunkFinderDialog($$renderer, {});
		} else if (search.dialog?.kind === "findreplace") {
			$$renderer.push("<!--[2-->");
			FindReplaceDialog($$renderer, {});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]--> `);
		if (search.message) $$renderer.push(`<!--[0--><div class="toast svelte-jrime3" role="status">${escape_html(search.message)}</div>`);
		else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
// src/lib/components/dialogs/AboutDialog.svelte
function AboutDialog($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let { onClose } = $$props;
		$$renderer.push(`<div class="overlay svelte-1gbmdtr"><div class="dialog svelte-1gbmdtr" role="dialog" aria-modal="true" aria-label="About NBTExplorer"><div class="titlebar svelte-1gbmdtr">About NBTExplorer</div> <div class="content svelte-1gbmdtr"><img class="logo svelte-1gbmdtr" src="/icons/about.png" alt="" width="78" height="78"/> <div class="text svelte-1gbmdtr"><div>NBTExplorer ${escape_html("0.0.0")}</div> <div>Copyright ©2011-2017 Justin Aquadro</div> <div> </div> <div>NBTExplorer is based on NBTEdit by copygirl</div> <div>Fugue icon set: p.yusukekamiyamane.com</div> <div> </div> <div>Email: jaquadro@gmail.com</div> <button class="link svelte-1gbmdtr">NBTExplorer Github Project Page</button></div></div></div></div>`);
	});
}
// src/routes/+page.svelte
function _page($$renderer, $$props) {
	$$renderer.component(($$renderer) => {
		let recents = {
			files: [],
			dirs: []
		};
		async function loadRecents() {
			recents = {
				files: await recentFiles(),
				dirs: await recentDirs()
			};
		}
		const UNSAVED_TITLE = "Unsaved Changes";
		async function confirmUnsaved(actionMessage) {
			if (!app.modified) return true;
			return confirm(`You currently have unsaved changes.  ${actionMessage}`, {
				title: UNSAVED_TITLE,
				kind: "warning"
			});
		}
		let ctx = null;
		function showCtx(id, x, y) {
			const meta = app.nodes.get(id);
			if (meta) ctx = {
				id,
				x,
				y,
				meta
			};
		}
		async function doOpen(paths) {
			if (paths.length === 0) return;
			resetSearch();
			resetTree();
			const res = await openPaths(paths);
			cacheMetas(res.nodes);
			app.hasTree = true;
			await rebuildVisible();
			app.modified = await checkModifications();
			await loadRecents();
			if (res.failures.length > 0) showMessage("One or more selected files failed to open.");
		}
		async function pickOpen() {
			if (!await confirmUnsaved("Open new file anyway?")) return;
			const sel = await open({
				multiple: true,
				filters: [{
					name: "NBT",
					extensions: [
						"dat",
						"nbt",
						"mca",
						"mcr",
						"schematic",
						"schem"
					]
				}]
			});
			if (sel) doOpen(Array.isArray(sel) ? sel : [sel]);
		}
		async function pickOpenFolder() {
			if (!await confirmUnsaved("Open new folder anyway?")) return;
			const sel = await open({ directory: true });
			if (sel) doOpen([sel]);
		}
		async function pickOpenSave() {
			if (!await confirmUnsaved("Open Minecraft save folder anyway?")) return;
			const dir = await minecraftSaveDir();
			if (dir !== null) doOpen([dir]);
			else {
				resetSearch();
				resetTree();
				showMessage("One or more selected files failed to open.");
			}
		}
		let aboutOpen = false;
		/** Meta de la selección simple (primer id), o undefined. */
		function selMeta() {
			const id = selectedId();
			return id !== void 0 ? app.nodes.get(id) : void 0;
		}
		/** Gate de cap sobre la selección (upstream UpdateUI). */
		function hasCap(bit) {
			const m = selMeta();
			return m !== void 0 && (m.caps & bit) !== 0;
		}
		/** Paste/Rename en ficheros: gate dinámico `_tree != null` (expandido). */
		function fileGateOk(m) {
			if (m.kind === "NbtFile" || m.kind === "Schematic") return m.expanded;
			return true;
		}
		async function refreshModified() {
			app.modified = await checkModifications();
		}
		const actions = {
			open: pickOpen,
			openFolder: pickOpenFolder,
			openSave: pickOpenSave,
			save: async () => {
				await saveAll();
				app.modified = false;
			},
			refresh: async () => {
				if (!await confirmUnsaved("Refresh data anyway?")) return;
				const id = selectedId();
				if (id !== void 0) {
					await refreshNode$1(id);
					await rebuildVisible();
				}
			},
			exit: () => getCurrentWindow().close(),
			cut: async () => {
				if (!hasCap(CAP.CUT)) return;
				const id = selectedId();
				if (id === void 0) return;
				await cutNode(id);
				app.selection = /* @__PURE__ */ new Set();
				await rebuildVisible();
				await refreshModified();
			},
			copy: async () => {
				if (!hasCap(CAP.COPY)) return;
				const id = selectedId();
				if (id !== void 0) await copyNode(id);
			},
			paste: async () => {
				if (!hasCap(CAP.PASTE_INTO)) return;
				const m = selMeta();
				const id = selectedId();
				if (m === void 0 || id === void 0) return;
				if (m.kind === "RegionChunk" || !fileGateOk(m)) return;
				if (await pasteInto(id)) {
					await rebuildVisible();
					await refreshModified();
				}
			},
			rename: async () => {
				const id = selectedId();
				if (id !== void 0) await openRename(id);
			},
			edit: async () => {
				const id = selectedId();
				if (id !== void 0) await openEdit(id);
			},
			delete: async () => {
				const ids = [...app.selection].filter((i) => {
					const m = app.nodes.get(i);
					return m !== void 0 && (m.caps & CAP.DELETE) !== 0;
				});
				if (ids.length === 0) return;
				await deleteNodes(ids);
				app.selection = /* @__PURE__ */ new Set();
				await rebuildVisible();
				await refreshModified();
			},
			moveUp: () => moveSelected(-1),
			moveDown: () => moveSelected(1),
			find: () => openFindDialog(),
			findNext: () => doFindNext(),
			replace: () => openFindReplace(),
			findChunk: () => openChunkFinder(),
			about: () => aboutOpen = true,
			openInExplorer: async () => {
				const id = selectedId();
				const m = id !== void 0 ? app.nodes.get(id) : void 0;
				if (id === void 0 || m === void 0 || m.kind !== "Directory") return;
				try {
					await openInExplorer(id);
				} catch (err) {
					showMessage(String(err));
				}
			},
			openRecent: (p) => doOpen([p]),
			expand: async () => {
				if (ctx) {
					await expandNode(ctx.id);
					await rebuildVisible();
					ctx = null;
				}
			},
			collapse: async () => {
				if (ctx) {
					await collapseNode(ctx.id);
					await rebuildVisible();
					ctx = null;
				}
			},
			expandChildren: async () => {
				if (ctx) {
					await expandNode(ctx.id);
					await rebuildVisible();
					ctx = null;
				}
			},
			expandTree: async () => {
				if (ctx) {
					await expandTree(ctx.id);
					await rebuildVisible();
					ctx = null;
				}
			}
		};
		/** Move Up/Down (ítems de lista, cap REORDER). */
		async function moveSelected(offset) {
			if (!hasCap(CAP.REORDER)) return;
			const id = selectedId();
			if (id === void 0) return;
			if (await moveNode(id, offset)) {
				await rebuildVisible();
				await refreshModified();
			}
		}
		$$renderer.push(`<div class="app svelte-1uha8ag">`);
		MenuBar($$renderer, {
			actions,
			recents
		});
		$$renderer.push(`<!----> `);
		Toolbar($$renderer, {
			onOpen: pickOpen,
			onOpenFolder: pickOpenFolder,
			onSave: actions.save,
			onRefresh: actions.refresh,
			onCut: actions.cut,
			onCopy: actions.copy,
			onPaste: actions.paste,
			onDelete: actions.delete,
			onRename: actions.rename,
			onEdit: actions.edit,
			onFind: findNextOrOpen
		});
		$$renderer.push(`<!----> <div class="body svelte-1uha8ag">`);
		TreeView($$renderer, { onContextMenu: showCtx });
		$$renderer.push(`<!----></div> `);
		StatusBar($$renderer, { count: app.visible.length });
		$$renderer.push(`<!----></div> `);
		if (ctx) {
			$$renderer.push("<!--[0-->");
			ContextMenu($$renderer, {
				x: ctx.x,
				y: ctx.y,
				meta: ctx.meta,
				actions: {
					expand: actions.expand,
					collapse: actions.collapse,
					expandChildren: actions.expandChildren,
					expandTree: actions.expandTree,
					moveUp: actions.moveUp,
					moveDown: actions.moveDown
				}
			});
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]--> `);
		EditDialogs($$renderer, {});
		$$renderer.push(`<!----> `);
		SearchDialogs($$renderer, {});
		$$renderer.push(`<!----> `);
		if (aboutOpen) {
			$$renderer.push("<!--[0-->");
			AboutDialog($$renderer, { onClose: () => aboutOpen = false });
		} else $$renderer.push("<!--[-1-->");
		$$renderer.push(`<!--]-->`);
	});
}
export { _page as default };
