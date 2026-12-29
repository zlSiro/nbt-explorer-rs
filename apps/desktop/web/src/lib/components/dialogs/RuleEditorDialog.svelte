<script lang="ts">
  // Editor de reglas — port de ValueRuleForm / StringRuleForm /
  // WildcardRuleForm (NBTExplorer.Windows.Search, 273×151, group "Rule":
  // Tag Name / combo de operador / Tag Value; AcceptButton=OK).
  //
  // El título lo fija RuleTreeController: "Edit {Type} Tag Rule" (Byte,
  // Short, Int, Long, Float, Double, String) o "Edit Wildcard Rule". El combo
  // muestra los **nombres del enum** (Equals, NotEquals, …, Any —
  // `_selectOperator.Items.Add(op.Key)`), no los símbolos de NodeDisplay;
  // el mapeo enum→símbolo (=, !=, Contains, …) lo hace FindReplaceDialog al
  // construir el RuleJson.
  //
  // Validación (MessageBox upstream → error dentro del form, convención del
  // shell):
  // - numeric: name no vacío + (op != Any → value parsea como long/double)
  //   → "Rule missing name or value" (ValueRuleForm).
  // - string/wildcard: sólo name → "Rule missing name".
  import Dialog from "./Dialog.svelte";

  let {
    family,
    title,
    initialName = "",
    initialValue = "",
    initialOp = "Equals",
    onSubmit,
    onCancel,
  }: {
    family: "numeric" | "string" | "wildcard";
    title: string;
    initialName?: string;
    initialValue?: string;
    initialOp?: string;
    onSubmit: (r: { name: string; value: string; op: string }) => void;
    onCancel: () => void;
  } = $props();

  const OPS: Record<string, readonly string[]> = {
    numeric: ["Equals", "NotEquals", "GreaterThan", "LessThan", "Any"],
    string: ["Equals", "NotEquals", "Contains", "NotContains", "StartsWith", "EndsWith", "Any"],
    wildcard: ["Equals", "NotEquals", "Any"],
  };
  const ops = $derived(OPS[family]);

  let name = $state(initialName);
  let value = $state(initialValue);
  let op = $state(initialOp);
  let error = $state<string | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);

  $effect(() => {
    nameInput?.focus();
  });

  /** long.TryParse || double.TryParse (ValueRuleForm.TryParseValue). */
  function valueParses(t: string): boolean {
    const s = t.trim();
    if (/^[+-]?\d+$/.test(s)) return true; // long (aprox.: i64)
    // double: entero/decimal opcional + exponente (sin hex/Infinity de JS)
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
    onSubmit({ name, value, op });
  }
</script>

<Dialog {title} width={273} onOk={onOk} onCancel={onCancel}>
  <fieldset class="rule-group">
    <legend>Rule</legend>
    <div class="row">
      <label for="rule-name">Tag Name:</label>
      <input id="rule-name" type="text" bind:this={nameInput} bind:value={name} />
    </div>
    <div class="row">
      <span class="combo-spacer"></span>
      <select bind:value={op}>
        {#each ops as o}
          <option value={o}>{o}</option>
        {/each}
      </select>
    </div>
    <div class="row">
      <label for="rule-value">Tag Value:</label>
      <input id="rule-value" type="text" bind:value={value} />
    </div>
    {#if error}
      <div class="err">{error}</div>
    {/if}
  </fieldset>
</Dialog>

<style>
  .rule-group {
    border: 1px solid #c0c0c0;
    border-radius: 2px;
    margin: 0 0 4px;
    padding: 6px 8px 8px;
  }
  .rule-group legend {
    padding: 0 4px;
    font-size: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }
  .row label {
    width: 68px;
    flex: none;
  }
  .combo-spacer {
    width: 68px;
    flex: none;
  }
  .row input,
  .row select {
    flex: 1;
    padding: 2px 4px;
    border: 1px solid #adadad;
    font: inherit;
    background: #fff;
  }
  .err {
    color: #a40000;
    font-size: 12px;
    margin-top: 2px;
  }
</style>