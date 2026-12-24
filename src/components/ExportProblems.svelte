<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { plural } from "../lib/format";

  const failed = $derived(app.status?.export.failed ?? 0);
  const more = $derived(Math.max(0, failed - (app.problems?.length ?? 0)));

  function close() {
    app.problems = null;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    close();
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="scrim">
  <div class="dialog" role="alertdialog" tabindex="-1" aria-modal="true" aria-labelledby="prob-title">
    <h2 id="prob-title">{plural(failed, "item")} couldn’t be exported</h2>
    <p>Your originals are unchanged. Everything else in this export was copied and checked.</p>
    <ul>
      {#each app.problems ?? [] as line, i (i)}
        <li>{line}</li>
      {/each}
      {#if more}<li>…and {plural(more, "more item")}</li>{/if}
    </ul>
    <div class="dialog-actions"><button class="btn solid" onclick={close}>Close</button></div>
  </div>
</div>

<style>
  p {
    margin: 6px 0 16px;
    color: var(--text-2);
  }
  ul {
    max-height: 40vh;
    overflow: auto;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    -webkit-user-select: text;
    user-select: text;
  }
  li {
    padding: 8px 0;
    border-top: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
</style>
