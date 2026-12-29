<script lang="ts">
  // Dispatcher de los forms de edición (3b/3c): monta el form según
  // `editor.current.kind`. Cada form se auto-gatea por kind.
  import EditValueDialog from "./EditValueDialog.svelte";
  import EditStringDialog from "./EditStringDialog.svelte";
  import EditNameDialog from "./EditNameDialog.svelte";
  import CreateNodeDialog from "./CreateNodeDialog.svelte";
  import HexEditorDialog from "./HexEditorDialog.svelte";
</script>

<EditValueDialog />
<EditStringDialog />
<EditNameDialog />
<CreateNodeDialog />
<HexEditorDialog />