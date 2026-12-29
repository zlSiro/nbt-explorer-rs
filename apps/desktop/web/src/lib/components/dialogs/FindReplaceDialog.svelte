<script lang="ts">
  // FindReplace form — port de NBTExplorer.Windows.FindReplace
  // ("Find and Replace", 718×314; upstream no-modal `form.Show()` → aquí
  // modal, misma conducta funcional).
  //
  // Layout upstream: ExplorerBar (breadcrumb de scope) arriba; groupBox
  // "Find" (árbol de reglas + toolStrip1) a la izquierda; groupBox "Replace"
  // (árbol de tags + toolStrip2 + checkbox "Delete matched tags…") a la
  // derecha; Cancel a la izquierda y Find Next/Replace/Replace All a la
  // derecha abajo.
  //
  // Sesión de búsqueda (backend `rule_session`): Find Next crea la sesión si
  // no hay + avanza; al agotarse muestra "End of Results" y la sesión
  // **persiste** (C# solo la nulla en Reset). Replace aplica sobre el
  // contenedor del último match (`last_found`); Replace All barre todos y
  // muestra "End of Results" al final (SearchEndCallback).
  //
  // Desviaciones documentadas (3d):
  // - El breadcrumb no incluye el dropdown de hijos-contenedor de cada
  //   ancestro (ExplorerBarController); solo la cadena de ancestros.
  // - El árbol de reemplazo es plano (no permite edición anidada de
  //   list/compound — esos se crean vacíos, como `new TagNodeList(TAG_BYTE)`).
  // - Cancel/cambio de scope llaman `rule_reset` (nulla sólo la sesión de
  //   reglas, fiel a `FindReplace.Reset`).
  import Dialog from "./Dialog.svelte";
  import RuleEditorDialog from "./RuleEditorDialog.svelte";
  import ReplTagEditorDialog from "./ReplTagEditorDialog.svelte";
  import * as ipc from "$lib/ipc";
  import { app, rebuildVisible } from "$lib/app.svelte";
  import { search, revealNode, showMessage, closeSearchDialog } from "$lib/search.svelte";
  import { TAG_TYPE } from "$lib/types";
  import type { RuleJson, ReplTag, NodeMeta } from "$lib/types";

  const d = $derived(search.dialog);

  // -- estado ----------------------------------------------------------------

  type RuleKind =
    | "root" | "union" | "intersect"
    | "byte" | "short" | "int" | "long" | "float" | "double" | "string" | "wildcard";
  type LeafKind = Exclude<RuleKind, "root" | "union" | "intersect">;

  interface RuleNode {
    kind: RuleKind;
    rules: RuleNode[];
    name: string;
    /** Normalizado: enteros/floats → texto del valor parseado; string/wildcard → crudo. */
    value: string;
    /** Operador como nombre de enum del combo (Equals, NotEquals, …, Any). */
    op: string;
    expanded: boolean;
  }

  type RuleEditorState =
    | { mode: "create"; parent: RuleNode; kind: LeafKind }
    | { mode: "edit"; node: RuleNode };
  type ReplEditorState = { mode: "create"; tagType: number } | { mode: "edit"; entry: ReplTag };

  // El scope inicial es la selección al abrir (el form se monta con el dialog
  // ya abierto → initializer perezoso).
  let scopeRoot = $state<number>(
    search.dialog?.kind === "findreplace" ? search.dialog.root : -1,
  );
  const ruleRoot = $state<RuleNode>({ kind: "root", rules: [], name: "", value: "", op: "", expanded: true });
  let selRule = $state<RuleNode | null>(null);
  let repls = $state<ReplTag[]>([]);
  let selRepl = $state<ReplTag | null>(null);
  let deleteMatched = $state(false);
  let ruleEditor = $state<RuleEditorState | null>(null);
  let replEditor = $state<ReplEditorState | null>(null);

  // -- helpers de reglas ------------------------------------------------------

  function isGroup(n: RuleNode): boolean {
    return n.kind === "root" || n.kind === "union" || n.kind === "intersect";
  }
  function selectedOrRoot(): RuleNode {
    return selRule ?? ruleRoot;
  }
  function findParent(target: RuleNode, cur: RuleNode = ruleRoot): RuleNode | null {
    for (const c of cur.rules) {
      if (c === target) return cur;
      const r = findParent(target, c);
      if (r) return r;
    }
    return null;
  }

  interface RuleRow { node: RuleNode; depth: number; hasChildren: boolean }
  const ruleRows = $derived.by(() => {
    const out: RuleRow[] = [];
    const walk = (n: RuleNode, depth: number) => {
      out.push({ node: n, depth, hasChildren: n.rules.length > 0 });
      if (n.expanded) for (const c of n.rules) walk(c, depth + 1);
    };
    walk(ruleRoot, 0);
    return out;
  });

  const NUM_OP: Record<string, string> = { Equals: "=", NotEquals: "!=", GreaterThan: ">", LessThan: "<", Any: "ANY" };
  const STR_OP: Record<string, string> = { Equals: "=", NotEquals: "!=", Contains: "Contains", NotContains: "Does not Contain", StartsWith: "Begins With", EndsWith: "Ends With", Any: "ANY" };
  const WILD_OP: Record<string, string> = { Equals: "=", NotEquals: "!=", Any: "ANY" };
  function opDisplay(kind: RuleKind, op: string): string {
    const m = kind === "string" ? STR_OP : kind === "wildcard" ? WILD_OP : NUM_OP;
    return m[op] ?? op;
  }

  /** `SearchRule.NodeDisplay` (string.Format "{0} {1} {2}"; Any omite el valor). */
  function ruleDisplay(n: RuleNode): string {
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
  function parseValueLong(s: string): number {
    const t = s.trim();
    if (/^[+-]?\d+$/.test(t)) {
      const v = Number(t);
      if (Number.isSafeInteger(v)) return v;
      return v; // i64 fuera de 2^53: JS approxima (edge documentado)
    }
    const f = Number(t);
    if (t !== "" && Number.isFinite(f)) return Math.trunc(f);
    return 0;
  }
  /** double.TryParse → 0 (ValueRuleForm.TagValueAsDouble). */
  function parseValueDouble(s: string): number {
    const t = s.trim();
    if (/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(t)) return Number(t);
    return 0;
  }
  /** Normaliza el valor de una regla al submit (mirror de `search::to_search_rule`). */
  function normalizeRuleValue(kind: RuleKind, text: string): string {
    switch (kind) {
      case "byte": case "short": case "int": case "long":
        return String(parseValueLong(text));
      case "float": case "double":
        return String(parseValueDouble(text));
      default:
        return text; // string / wildcard: texto crudo
    }
  }

  function toRuleJson(n: RuleNode): RuleJson {
    if (isGroup(n)) return { kind: n.kind, rules: n.rules.map(toRuleJson) };
    return { kind: n.kind, name: n.name, value: n.value, op: opDisplay(n.kind, n.op) };
  }

  const RULE_ICON: Partial<Record<RuleKind, string>> = {
    byte: "document-attribute-b",
    short: "document-attribute-s",
    int: "document-attribute-i",
    long: "document-attribute-l",
    float: "document-attribute-f",
    double: "document-attribute-d",
    string: "edit-small-caps",
    // root/union/intersect/wildcard: índice 18-21 fuera del ImageList (0-17)
    // → sin icono upstream; aquí tampoco.
  };

  // -- operaciones de reglas ---------------------------------------------------

  function addRule(parent: RuleNode, child: RuleNode) {
    parent.rules.push(child);
    parent.expanded = true;
  }
  function onEditRule() {
    const n = selRule;
    if (!n || isGroup(n)) return; // EditNode: sólo hojas (SearchRule concretas)
    ruleEditor = { mode: "edit", node: n };
  }
  function onDeleteRule() {
    const n = selRule;
    if (!n || n === ruleRoot) return; // root (virtual) no se borra
    const p = findParent(n);
    if (!p) return;
    const i = p.rules.indexOf(n);
    if (i >= 0) p.rules.splice(i, 1);
    selRule = null;
  }
  function onCreateGroup(kind: "union" | "intersect") {
    const p = selectedOrRoot();
    if (!isGroup(p)) return; // CreateUnionNode/IntersectNode exige GroupRule
    addRule(p, { kind, rules: [], name: "", value: "", op: "", expanded: true });
  }
  const LEAF: Record<LeafKind, { family: "numeric" | "string" | "wildcard"; title: string }> = {
    byte: { family: "numeric", title: "Edit Byte Tag Rule" },
    short: { family: "numeric", title: "Edit Short Tag Rule" },
    int: { family: "numeric", title: "Edit Int Tag Rule" },
    long: { family: "numeric", title: "Edit Long Tag Rule" },
    float: { family: "numeric", title: "Edit Float Tag Rule" },
    double: { family: "numeric", title: "Edit Double Tag Rule" },
    string: { family: "string", title: "Edit String Tag Rule" },
    wildcard: { family: "wildcard", title: "Edit Wildcard Rule" },
  };
  function onCreateLeaf(kind: LeafKind) {
    const p = selectedOrRoot();
    if (!isGroup(p)) return;
    ruleEditor = { mode: "create", parent: p, kind };
  }
  /** Familia + título del editor de reglas (create: kind nuevo; edit: kind de
   *  la hoja — siempre LeafKind porque onEditRule gatea grupos). */
  function ruleEdLeafKind(): LeafKind {
    const ed = ruleEditor;
    // En modo edit el nodo es hoja (onEditRule rechaza grupos) → cast seguro.
    return (ed ? (ed.mode === "create" ? ed.kind : ed.node.kind) : "byte") as LeafKind;
  }
  function ruleEdFamily(): "numeric" | "string" | "wildcard" {
    return LEAF[ruleEdLeafKind()].family;
  }
  function ruleEdTitle(): string {
    return ruleEditor === null ? "" : LEAF[ruleEdLeafKind()].title;
  }
  function onRuleSubmit(r: { name: string; value: string; op: string }) {
    const ed = ruleEditor;
    ruleEditor = null;
    if (!ed) return;
    if (ed.mode === "create") {
      addRule(ed.parent, {
        kind: ed.kind, rules: [], name: r.name,
        value: normalizeRuleValue(ed.kind, r.value), op: r.op, expanded: true,
      });
    } else {
      ed.node.name = r.name;
      ed.node.value = normalizeRuleValue(ed.node.kind, r.value);
      ed.node.op = r.op;
    }
  }

  // -- árbol de reemplazo ------------------------------------------------------

  const SIZED = new Set<number>([TAG_TYPE.TagByteArray, TAG_TYPE.TagIntArray, TAG_TYPE.TagShortArray, TAG_TYPE.TagLongArray]);
  function elemBytes(tt: number): number {
    switch (tt) {
      case TAG_TYPE.TagShortArray: return 2;
      case TAG_TYPE.TagIntArray: return 4;
      case TAG_TYPE.TagLongArray: return 8;
      default: return 1;
    }
  }
  /** Display de la fila (upstream `name: Tag.ToString()`; los arrays serían
   *  "System.Byte[]" — aquí un contador práctico, desviación cosmética). */
  function replDisplay(e: ReplTag): string {
    const prefix = e.name === "" ? "" : `${e.name}: `;
    switch (e.tagType) {
      case TAG_TYPE.TagByteArray: return `${prefix}[${e.bytes?.length ?? 0} bytes]`;
      case TAG_TYPE.TagIntArray:
      case TAG_TYPE.TagShortArray:
      case TAG_TYPE.TagLongArray:
        return `${prefix}[${Math.floor((e.bytes?.length ?? 0) / elemBytes(e.tagType))}]`;
      case TAG_TYPE.TagList: return `${prefix}list`;
      case TAG_TYPE.TagCompound: return `${prefix}compound`;
      default: return `${prefix}${e.value ?? ""}`;
    }
  }
  function onEditRepl() {
    if (selRepl) replEditor = { mode: "edit", entry: selRepl };
  }
  function onDeleteRepl() {
    if (!selRepl) return;
    const i = repls.indexOf(selRepl);
    if (i >= 0) repls.splice(i, 1);
    selRepl = null;
  }
  function onCreateRepl(tagType: number) {
    replEditor = { mode: "create", tagType };
  }
  function onReplSubmit(tag: ReplTag) {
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

  // valores iniciales del editor de reemplazo
  function replEditorInitial(): { name: string; value: string; size: string; otherNames: string[] } {
    const ed = replEditor;
    if (!ed) return { name: "", value: "", size: "", otherNames: [] };
    if (ed.mode === "edit") {
      const e = ed.entry;
      const size = SIZED.has(e.tagType) ? String(Math.floor((e.bytes?.length ?? 0) / elemBytes(e.tagType))) : "";
      return {
        name: e.name,
        value: e.value ?? "",
        size,
        otherNames: repls.filter((r) => r !== e).map((r) => r.name),
      };
    }
    const tt = ed.tagType;
    const value = SIZED.has(tt) || tt === TAG_TYPE.TagList || tt === TAG_TYPE.TagCompound ? "" : "0";
    return { name: "", value, size: "", otherNames: repls.map((r) => r.name) };
  }

  // -- breadcrumb (ExplorerBar) ------------------------------------------------

  function scopeChain(): NodeMeta[] {
    const out: NodeMeta[] = [];
    let cur: NodeMeta | undefined = app.nodes.get(scopeRoot);
    while (cur) {
      out.unshift(cur);
      cur = cur.parent !== null ? app.nodes.get(cur.parent) : undefined;
    }
    return out;
  }
  const chain = $derived(scopeChain());

  async function onScopeChange(id: number) {
    if (id === scopeRoot) return;
    scopeRoot = id;
    await ipc.ruleReset(); // FindReplace.Reset: _searchState = null
    await ipc.expandAncestors(id, false);
    await rebuildVisible();
  }

  // -- acciones del form -------------------------------------------------------

  async function onCancel() {
    await ipc.ruleReset(); // cerrar el form descarta _searchState
    closeSearchDialog();
  }
  async function onFindNext() {
    const found = await ipc.ruleFind(scopeRoot, toRuleJson(ruleRoot));
    if (found !== null) {
      // SearchDiscoveryCallback: SelectNode + ExpandSelectedNode
      await revealNode(found, true);
    } else {
      showMessage("End of Results");
    }
  }
  async function onReplace() {
    const ok = await ipc.replaceCurrent(toRuleJson(ruleRoot), repls, deleteMatched);
    if (ok) {
      await rebuildVisible();
      app.modified = await ipc.checkModifications();
    }
    // !ok → no-op (C#: _currentFindNode null o no-Compound → return, sin mensaje)
  }
  async function onReplaceAll() {
    await ipc.replaceAll(scopeRoot, toRuleJson(ruleRoot), repls, deleteMatched);
    await rebuildVisible();
    app.modified = await ipc.checkModifications();
    // SearchEndCallback tras el barrido completo (TerminateOnDiscover=false →
    // el iterador no cede → MoveNext()=false → EndCallback).
    showMessage("End of Results");
  }

  // toolbar Find (toolStrip1) y Replace (toolStrip2) — orden + separators +
  // tooltips del Designer (FindReplace.Designer.cs:155/360).
  interface Tool {
    key: string;
    label?: string;
    icon?: string;
    tip?: string;
    fn?: () => void;
  }
  const findTools: Tool[] = [
    { key: "edit", label: "Edit", icon: "tb-edit", tip: "Edit Selected Rule", fn: onEditRule },
    { key: "del", label: "Del", icon: "tb-delete", tip: "Delete Selected Rule", fn: onDeleteRule },
    { key: "sep1" },
    { key: "and", label: "AND", tip: "Add Match-All Group", fn: () => onCreateGroup("intersect") },
    { key: "or", label: "OR", tip: "Add Match-Any Group", fn: () => onCreateGroup("union") },
    { key: "sep2" },
    { key: "any", label: "ANY", tip: "Add Any-Type Tag Rule", fn: () => onCreateLeaf("wildcard") },
    { key: "byte", icon: "addtag-byte", tip: "Add Byte Tag Rule", fn: () => onCreateLeaf("byte") },
    { key: "short", icon: "addtag-short", tip: "Add Short Tag Rule", fn: () => onCreateLeaf("short") },
    { key: "int", icon: "addtag-int", tip: "Add Int Tag Rule", fn: () => onCreateLeaf("int") },
    { key: "long", icon: "addtag-long", tip: "Add Long Tag Rule", fn: () => onCreateLeaf("long") },
    { key: "float", icon: "addtag-float", tip: "Add Float Tag Rule", fn: () => onCreateLeaf("float") },
    { key: "double", icon: "addtag-double", tip: "Add Double Tag Rule", fn: () => onCreateLeaf("double") },
    { key: "string", icon: "addtag-string", tip: "Add Text Tag Rule", fn: () => onCreateLeaf("string") },
  ];
  const replTools: Tool[] = [
    { key: "edit", label: "Edit", icon: "tb-edit", tip: "Edit Selected Tag", fn: onEditRepl },
    { key: "del", label: "Del", icon: "tb-delete", tip: "Delete Selected Tag", fn: onDeleteRepl },
    { key: "sep1" },
    { key: "byte", icon: "addtag-byte", tip: "Add Byte Tag", fn: () => onCreateRepl(TAG_TYPE.TagByte) },
    { key: "short", icon: "addtag-short", tip: "Add Short Tag", fn: () => onCreateRepl(TAG_TYPE.TagShort) },
    { key: "int", icon: "addtag-int", tip: "Add Int Tag", fn: () => onCreateRepl(TAG_TYPE.TagInt) },
    { key: "long", icon: "addtag-long", tip: "Add Long Tag", fn: () => onCreateRepl(TAG_TYPE.TagLong) },
    { key: "float", icon: "addtag-float", tip: "Add Float Tag", fn: () => onCreateRepl(TAG_TYPE.TagFloat) },
    { key: "double", icon: "addtag-double", tip: "Add Double Tag", fn: () => onCreateRepl(TAG_TYPE.TagDouble) },
    { key: "bytearray", icon: "addtag-bytearray", tip: "Add Byte Array Tag", fn: () => onCreateRepl(TAG_TYPE.TagByteArray) },
    { key: "intarray", icon: "addtag-intarray", tip: "Add Int Array Tag", fn: () => onCreateRepl(TAG_TYPE.TagIntArray) },
    { key: "longarray", icon: "addtag-longarray", tip: "Add Long Array Tag", fn: () => onCreateRepl(TAG_TYPE.TagLongArray) },
    { key: "string", icon: "addtag-string", tip: "Add String Tag", fn: () => onCreateRepl(TAG_TYPE.TagString) },
    { key: "list", icon: "addtag-list", tip: "Add List Tag", fn: () => onCreateRepl(TAG_TYPE.TagList) },
    { key: "compound", icon: "addtag-compound", tip: "Add Compound Tag", fn: () => onCreateRepl(TAG_TYPE.TagCompound) },
  ];

  const edInit = $derived(replEditorInitial());
</script>

{#snippet footerButtons()}
  <button class="btn" onclick={onCancel}>Cancel</button>
  <div class="grow"></div>
  <button class="btn" onclick={onFindNext}>Find Next</button>
  <button class="btn" onclick={onReplace}>Replace</button>
  <button class="btn" onclick={onReplaceAll}>Replace All</button>
{/snippet}

{#if d?.kind === "findreplace"}
  <Dialog
    title="Find and Replace"
    width={718}
    onOk={() => {}}
    onCancel={onCancel}
    footer={footerButtons}
  >
    <!-- breadcrumb de scope (ExplorerBar) -->
    <div class="crumbs">
      {#each chain as m (m.id)}
        <button class="crumb" class:cur={m.id === scopeRoot} onclick={() => onScopeChange(m.id)}>
          {m.pathName}
        </button>
      {/each}
    </div>

    <div class="panels">
      <!-- Find -->
      <fieldset class="panel">
        <legend>Find</legend>
        <div class="toolrow">
          {#each findTools as t (t.key)}
            {#if t.key.startsWith("sep")}
              <span class="tsep"></span>
            {:else}
              <button class="tool" title={t.tip} onclick={t.fn}>
                {#if t.icon}<img src="/icons/{t.icon}.png" alt="" width="14" height="14" />{/if}
                {t.label}
              </button>
            {/if}
          {/each}
        </div>
        <div class="tree">
          {#each ruleRows as row (row.node)}
            <div
              class="trow"
              class:selected={selRule === row.node}
              style="padding-left: {4 + row.depth * 14}px"
              onclick={() => (selRule = row.node)}
              ondblclick={() => { selRule = row.node; onEditRule(); }}
            >
              {#if isGroup(row.node)}
                <button
                  class="caret"
                  onclick={(e) => { e.stopPropagation(); row.node.expanded = !row.node.expanded; }}
                >{row.node.expanded ? "▼" : "▶"}</button>
              {:else}
                <span class="caret-spacer"></span>
              {/if}
              {#if RULE_ICON[row.node.kind]}
                <img class="ricon" src="/icons/{RULE_ICON[row.node.kind]}.png" alt="" width="14" height="14" />
              {/if}
              <span class="rtext">{ruleDisplay(row.node)}</span>
            </div>
          {/each}
        </div>
      </fieldset>

      <!-- Replace -->
      <fieldset class="panel">
        <legend>Replace</legend>
        <div class="toolrow">
          {#each replTools as t (t.key)}
            {#if t.key.startsWith("sep")}
              <span class="tsep"></span>
            {:else}
              <button class="tool" title={t.tip} onclick={t.fn}>
                {#if t.icon}<img src="/icons/{t.icon}.png" alt="" width="14" height="14" />{/if}
                {t.label}
              </button>
            {/if}
          {/each}
        </div>
        <div class="tree">
          {#each repls as e (e)}
            <div
              class="trow"
              class:selected={selRepl === e}
              onclick={() => (selRepl = e)}
              ondblclick={() => { selRepl = e; onEditRepl(); }}
            >
              <span class="rtext">{replDisplay(e)}</span>
            </div>
          {:else}
            <div class="empty">Replacement Tags</div>
          {/each}
        </div>
        <label class="delcheck">
          <input type="checkbox" bind:checked={deleteMatched} />
          Delete matched tags before applying replacements.
        </label>
      </fieldset>
    </div>
  </Dialog>

  {#if ruleEditor}
    <RuleEditorDialog
      family={ruleEdFamily()}
      title={ruleEdTitle()}
      initialName={ruleEditor.mode === "edit" ? ruleEditor.node.name : ""}
      initialValue={ruleEditor.mode === "edit" ? ruleEditor.node.value : ""}
      initialOp={ruleEditor.mode === "edit" ? ruleEditor.node.op : "Equals"}
      onSubmit={onRuleSubmit}
      onCancel={() => (ruleEditor = null)}
    />
  {/if}

  {#if replEditor}
    <ReplTagEditorDialog
      tagType={replEditor.mode === "create" ? replEditor.tagType : replEditor.entry.tagType}
      initialName={edInit.name}
      initialValue={edInit.value}
      initialSize={edInit.size}
      otherNames={edInit.otherNames}
      onSubmit={onReplSubmit}
      onCancel={() => (replEditor = null)}
    />
  {/if}
{/if}

<style>
  .crumbs {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-wrap: wrap;
    padding: 2px 0 6px;
    border-bottom: 1px solid #d0d0d0;
    margin-bottom: 6px;
  }
  .crumb {
    border: 1px solid transparent;
    background: transparent;
    font: inherit;
    font-size: 12px;
    padding: 1px 6px;
    cursor: default;
    border-radius: 2px;
  }
  .crumb:hover { background: #e5f1fb; border-color: #7eb4ea; }
  .crumb.cur { font-weight: 600; }
  .panels {
    display: flex;
    gap: 10px;
  }
  .panel {
    flex: 1;
    border: 1px solid #c0c0c0;
    border-radius: 2px;
    margin: 0;
    padding: 6px 8px 8px;
    min-width: 0;
  }
  .panel legend { font-size: 12px; padding: 0 4px; }
  .toolrow {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding-bottom: 6px;
    border-bottom: 1px solid #e0e0e0;
    margin-bottom: 4px;
  }
  .tool {
    min-width: 22px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    border: 1px solid transparent;
    background: transparent;
    border-radius: 2px;
    font: inherit;
    font-size: 10px;
    padding: 0 3px;
    cursor: default;
  }
  .tool:hover { background: #e0e0e0; border-color: #c8c8c8; }
  .tsep {
    width: 1px;
    align-self: stretch;
    background: #c8c8c8;
    margin: 2px 3px;
    flex: none;
  }
  .tree {
    height: 150px;
    overflow: auto;
    border: 1px solid #d0d0d0;
    background: #fff;
  }
  .trow {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 1px 4px;
    white-space: nowrap;
    cursor: default;
    user-select: none;
  }
  .trow.selected { background: #cce8ff; }
  .caret {
    border: none;
    background: transparent;
    font-size: 8px;
    width: 12px;
    cursor: default;
    padding: 0;
  }
  .caret-spacer { width: 12px; flex: none; }
  .ricon { flex: none; }
  .rtext { font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
  .empty { color: #a0a0a0; font-size: 12px; padding: 4px; font-style: italic; }
  .delcheck {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-top: 6px;
    font-size: 12px;
    user-select: none;
  }
  .grow { flex: 1 1 auto; }
</style>