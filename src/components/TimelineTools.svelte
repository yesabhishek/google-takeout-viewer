<script lang="ts">
  import { Grid2x2, Grid3x3 } from "lucide";
  import Icon from "./Icon.svelte";
  import { app, navigate, setRowHeight, ROW_MIN, ROW_MAX, type TimelineView } from "../lib/state.svelte";

  let { filters = false }: { filters?: boolean } = $props();

  const items: { kind: TimelineView; label: string }[] = [
    { kind: "photos", label: "All" },
    { kind: "favorites", label: "Favorites" },
    { kind: "videos", label: "Videos" },
    { kind: "live", label: "Live" },
    { kind: "archive", label: "Archive" },
    { kind: "trash", label: "Trash" },
  ];
</script>

{#if filters}
  <div class="filters" role="group" aria-label="Show">
    {#each items as f (f.kind)}
      {const on = $derived(app.view.kind === f.kind)}
      <button class={{ on }} aria-pressed={on} onclick={() => navigate({ kind: f.kind })}>{f.label}</button>
    {/each}
  </div>
{/if}
<label class="size" title="Photo size (+ and −)">
  <Icon icon={Grid3x3} size={15} />
  <input
    type="range"
    min={ROW_MIN}
    max={ROW_MAX}
    value={app.rowHeight}
    aria-label="Photo size"
    oninput={(e) => setRowHeight(Number(e.currentTarget.value))}
  />
  <Icon icon={Grid2x2} size={17} />
</label>

<style>
  .filters {
    display: flex;
    gap: 2px;
  }
  .filters button {
    height: 30px;
    padding: 0 10px;
    border-radius: 7px;
    font-size: 13px;
    font-weight: 560;
    color: var(--text-3);
  }
  .filters button:hover {
    color: var(--text);
  }
  .filters button.on {
    background: var(--fill);
    color: var(--text);
  }
  .size {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--text-3);
  }
  .size input {
    width: 88px;
  }
</style>
