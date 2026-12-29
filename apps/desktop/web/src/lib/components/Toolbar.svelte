<script lang="ts">
  // Toolbar — port de MainForm.toolStrip1 (orden + tooltips del Designer).
  // Iconos auténticos: resx `_button*.Image.png` → static/icons (tb-*/addtag-*).
  //
  // Gating (MainForm.UpdateUI): botones de nodo según caps de la selección;
  // Save según `check_modifications`; Add Tag ×12 según `createMask`
  // (port de `CanCreateTag(type)`); FindNext = `CanSearchNode || _searchState
  // != null` (MainForm.cs:485).
  import { app } from "$lib/app.svelte";
  import { selectedId, openCreate } from "$lib/editing.svelte";
  import { search } from "$lib/search.svelte";
  import { CAP, TAG_TYPE } from "$lib/types";

  let {
    onOpen,
    onOpenFolder,
    onSave,
    onRefresh,
    onCut,
    onCopy,
    onPaste,
    onDelete,
    onRename,
    onEdit,
    onFind,
  }: {
    onOpen: () => void;
    onOpenFolder: () => void;
    onSave: () => void;
    onRefresh: () => void;
    onCut: () => void;
    onCopy: () => void;
    onPaste: () => void;
    onDelete: () => void;
    onRename: () => void;
    onEdit: () => void;
    onFind: () => void;
  } = $props();

  const sel = $derived.by(() => {
    const id = selectedId();
    return id !== undefined ? app.nodes.get(id) : undefined;
  });

  const has = (bit: number) => sel !== undefined && (sel.caps & bit) !== 0;
  const canCreate = (tagType: number) =>
    sel !== undefined && (sel.createMask & (1 << tagType)) !== 0;
  /** Paste/Rename en ficheros: gate dinámico (CanPasteIntoNode/CanRenameNode
   *  = `_tree != null` → expandido). RegionChunk nunca pastea. */
  const fileExpanded = (m: NonNullable<typeof sel>) =>
    m.kind !== "NbtFile" && m.kind !== "Schematic" ? true : m.expanded;
  const canPaste = $derived(has(CAP.PASTE_INTO) && sel !== undefined && sel.kind !== "RegionChunk" && fileExpanded(sel));
  const canRename = $derived(has(CAP.RENAME) && sel !== undefined && fileExpanded(sel));
  /** Edit: caps EDIT y kind editable (3b: escalares + string; 3c: arrays → HexEditor). */
  const canEdit = $derived(
    has(CAP.EDIT) &&
      sel !== undefined &&
      [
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
        "LongArray",
      ].includes(sel.kind),
  );

  const icon = (name: string) => `/icons/${name}.png`;

  // Orden exacto de toolStrip1.Items (MainForm.Designer.cs).
  const buttons = $derived([
    { key: "open", icon: "tb-open", title: "Open NBT Data Source", fn: onOpen, enabled: true },
    { key: "openFolder", icon: "tb-openfolder", title: "Open Folder", fn: onOpenFolder, enabled: true },
    { key: "save", icon: "tb-save", title: "Save All Modified Tags", fn: onSave, enabled: app.modified },
    { key: "refresh", icon: "tb-refresh", title: "Refresh Content From Disk", fn: onRefresh, enabled: has(CAP.REFRESH) },
    { sep: "s1" },
    { key: "cut", icon: "tb-cut", title: "Cut", fn: onCut, enabled: has(CAP.CUT) },
    { key: "copy", icon: "tb-copy", title: "Copy", fn: onCopy, enabled: has(CAP.COPY) },
    { key: "paste", icon: "tb-paste", title: "Paste", fn: onPaste, enabled: canPaste },
    { sep: "s2" },
    { key: "rename", icon: "tb-rename", title: "Rename Tag", fn: onRename, enabled: canRename },
    { key: "edit", icon: "tb-edit", title: "Edit Tag Value", fn: onEdit, enabled: canEdit },
    { key: "delete", icon: "tb-delete", title: "Delete Tag", fn: onDelete, enabled: has(CAP.DELETE) },
    { sep: "s3" },
    { key: "addByte", icon: "addtag-byte", title: "Add Byte Tag", fn: () => openCreate(TAG_TYPE.TagByte), enabled: canCreate(TAG_TYPE.TagByte) },
    { key: "addShort", icon: "addtag-short", title: "Add Short Tag", fn: () => openCreate(TAG_TYPE.TagShort), enabled: canCreate(TAG_TYPE.TagShort) },
    { key: "addInt", icon: "addtag-int", title: "Add Int Tag", fn: () => openCreate(TAG_TYPE.TagInt), enabled: canCreate(TAG_TYPE.TagInt) },
    { key: "addLong", icon: "addtag-long", title: "Add Long Tag", fn: () => openCreate(TAG_TYPE.TagLong), enabled: canCreate(TAG_TYPE.TagLong) },
    { key: "addFloat", icon: "addtag-float", title: "Add Float Tag", fn: () => openCreate(TAG_TYPE.TagFloat), enabled: canCreate(TAG_TYPE.TagFloat) },
    { key: "addDouble", icon: "addtag-double", title: "Add Double Tag", fn: () => openCreate(TAG_TYPE.TagDouble), enabled: canCreate(TAG_TYPE.TagDouble) },
    { key: "addByteArray", icon: "addtag-bytearray", title: "Add Byte Array Tag", fn: () => openCreate(TAG_TYPE.TagByteArray), enabled: canCreate(TAG_TYPE.TagByteArray) },
    { key: "addIntArray", icon: "addtag-intarray", title: "Add Int Array Tag", fn: () => openCreate(TAG_TYPE.TagIntArray), enabled: canCreate(TAG_TYPE.TagIntArray) },
    { key: "addLongArray", icon: "addtag-longarray", title: "Add Long Array Tag", fn: () => openCreate(TAG_TYPE.TagLongArray), enabled: canCreate(TAG_TYPE.TagLongArray) },
    { key: "addString", icon: "addtag-string", title: "Add String Tag", fn: () => openCreate(TAG_TYPE.TagString), enabled: canCreate(TAG_TYPE.TagString) },
    { key: "addList", icon: "addtag-list", title: "Add List Tag", fn: () => openCreate(TAG_TYPE.TagList), enabled: canCreate(TAG_TYPE.TagList) },
    { key: "addCompound", icon: "addtag-compound", title: "Add Compound Tag", fn: () => openCreate(TAG_TYPE.TagCompound), enabled: canCreate(TAG_TYPE.TagCompound) },
    { sep: "s4" },
    { key: "findNext", icon: "tb-findnext", title: "Find / Find Next", fn: onFind, enabled: has(CAP.SEARCH) || search.nvActive },
  ]);
</script>

<div class="toolbar">
  {#each buttons as b (b.key ?? b.sep)}
    {#if "sep" in b}
      <span class="sep" />
    {:else}
      <button
        class="tb"
        title={b.title}
        disabled={!b.enabled}
        onclick={b.fn}
      >
        <img src={icon(b.icon)} alt="" width="16" height="16" />
      </button>
    {/if}
  {/each}
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 1px;
    height: 30px;
    padding: 0 4px;
    background: #f0f0f0;
    border-bottom: 1px solid #d0d0d0;
    flex: none;
  }
  .tb {
    min-width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
    background: transparent;
    border-radius: 2px;
    cursor: default;
    padding: 0;
  }
  .tb:hover:not(:disabled) {
    background: #e0e0e0;
    border-color: #c8c8c8;
  }
  .tb:active:not(:disabled) {
    background: #d0d0d0;
  }
  .tb:disabled {
    cursor: default;
  }
  .tb:disabled img {
    opacity: 0.4;
  }
  .sep {
    width: 1px;
    height: 18px;
    background: #d0d0d0;
    margin: 0 3px;
    flex: none;
  }
</style>