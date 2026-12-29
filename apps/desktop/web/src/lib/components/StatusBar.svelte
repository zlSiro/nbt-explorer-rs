<script lang="ts">
  import { app } from "$lib/app.svelte";

  let { count }: { count: number } = $props();
</script>

<div class="statusbar">
  <span class="seg">{count} node{count === 1 ? "" : "s"}</span>
  <span class="seg">{app.selection.size} selected</span>
  <span class="seg flex" />
  <span class="seg">{app.modified ? "● modified" : ""}</span>
</div>

<style>
  .statusbar {
    display: flex;
    align-items: center;
    height: 22px;
    padding: 0 8px;
    background: #f0f0f0;
    border-top: 1px solid #d0d0d0;
    font-size: 12px;
    color: #555;
    flex: none;
    user-select: none;
  }
  .seg {
    padding: 0 8px;
  }
  .seg.flex {
    flex: 1;
  }
</style>