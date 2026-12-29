<script lang="ts">
  // Layout raíz: importa el reset global (Fase 5b) y renderiza la página.
  import "../app.css";
  let { children } = $props();
</script>

{@render children()}