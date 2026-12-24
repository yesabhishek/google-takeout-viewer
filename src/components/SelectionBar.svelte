<script lang="ts">
  import { X, Heart, Download } from "lucide";
  import Icon from "./Icon.svelte";
  import { app, toast } from "../lib/state.svelte";
  import { call } from "../lib/api";
  import { FLAG_FAV } from "../lib/timeline";
  import { fmtCount, plural } from "../lib/format";

  const allFav = $derived.by(() => {
    const t = app.current;
    if (!t || app.selection.size === 0) return false;
    for (const id of app.selection) {
      const i = t.index.get(id);
      if (i === undefined || !(t.flags[i] & FLAG_FAV)) return false;
    }
    return true;
  });

  async function toggleFav() {
    const ids = [...app.selection];
    const value = !allFav;
    await call("set_favorite", { ids, value });
    toast(value ? `Added ${plural(ids.length, "item")} to favorites` : `Removed ${plural(ids.length, "item")} from favorites`);
  }
</script>

<div class="sel" role="toolbar" aria-label="Selected photos">
  <span class="n">{fmtCount(app.selection.size)} selected</span>
  <button onclick={toggleFav}><Icon icon={Heart} size={16} fill={allFav} /> {allFav ? "Unfavorite" : "Favorite"}</button>
  <button onclick={() => (app.exporting = [...app.selection])}><Icon icon={Download} size={16} /> Export</button>
  <button class="x" title="Clear selection (Esc)" aria-label="Clear selection" onclick={() => app.selection.clear()}><Icon icon={X} size={17} /></button>
</div>

<style>
  .sel {
    position: fixed;
    left: 50%;
    bottom: 22px;
    transform: translateX(-50%);
    z-index: 50;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px;
    border-radius: 12px;
    background: var(--text);
    color: var(--bg);
    box-shadow: var(--shadow);
    white-space: nowrap;
    animation: rise 0.16s ease;
  }
  @keyframes rise {
    from {
      transform: translate(-50%, 10px);
      opacity: 0;
    }
  }
  .n {
    padding: 0 14px 0 10px;
    font-weight: 600;
  }
  button {
    height: 34px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: 7px;
    font-size: 13px;
    font-weight: 600;
  }
  button:hover {
    background: color-mix(in srgb, var(--bg) 16%, transparent);
  }
  button:focus-visible {
    outline-color: var(--mark);
    outline-offset: -2px;
  }
  .x {
    padding: 0 9px;
  }
</style>
