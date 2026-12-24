<script lang="ts">
  // What the app is doing in the background, in one quiet line. Problems with
  // the drive come first.
  import { TriangleAlert } from "lucide";
  import Icon from "./Icon.svelte";
  import { app, navigate } from "../lib/state.svelte";

  const s = $derived(app.status);
  const pct = (d: number, t: number) => (t > 0 ? Math.min(100, Math.floor((d / t) * 100)) : 0);

  const now = $derived.by<{ text: string; title: string; warn?: boolean; pct?: number } | null>(() => {
    if (!s) return null;
    const { scan, thumbs, drive, sources } = s;
    if (sources.some((x) => !x.online))
      return { text: "Drive not connected", title: "Small previews still work. Connect the drive to open originals.", warn: true };
    if (drive.struggling)
      return { text: "Drive is having trouble", title: "Some files couldn’t be read, so reading has slowed down to protect the drive.", warn: true };
    if (scan.running) {
      const p = pct(scan.done, scan.total);
      return { text: scan.total ? `Importing ${p}%` : "Importing", title: scan.message || "Importing your library", pct: p };
    }
    if (thumbs.total > 0 && thumbs.done < thumbs.total) {
      const p = pct(thumbs.done, thumbs.total);
      return {
        text: thumbs.paused ? "Previews paused" : `Preparing previews ${p}%`,
        title: "Small previews are made once and kept on this computer",
        pct: p,
      };
    }
    return null;
  });
</script>

{#if now}
  <button class={["activity", { warn: now.warn }]} title={now.title} onclick={() => navigate({ kind: "library" })}>
    {#if now.warn}<Icon icon={TriangleAlert} size={15} />{/if}
    <span>{now.text}</span>
    {#if now.pct !== undefined}<span class="meter"><div style="width:{now.pct}%"></div></span>{/if}
  </button>
{/if}

<style>
  .activity {
    height: 34px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    border-radius: var(--r);
    font-size: 13px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .activity:hover {
    background: var(--fill);
    color: var(--text);
  }
  .activity.warn {
    background: var(--warn-bg);
    color: var(--text);
    font-weight: 560;
  }
  .meter {
    width: 56px;
  }
  @media (max-width: 860px) {
    .meter {
      display: none;
    }
  }
</style>
