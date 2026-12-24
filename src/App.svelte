<script lang="ts">
  import { onMount } from "svelte";
  import { ArrowLeft, Download, FolderPlus } from "lucide";
  import TopBar from "./components/TopBar.svelte";
  import TimelineTools from "./components/TimelineTools.svelte";
  import SelectionBar from "./components/SelectionBar.svelte";
  import PhotoGrid from "./components/PhotoGrid.svelte";
  import Viewer from "./components/Viewer.svelte";
  import PeoplePage from "./components/PeoplePage.svelte";
  import AlbumsPage from "./components/AlbumsPage.svelte";
  import LibraryPage from "./components/LibraryPage.svelte";
  import Welcome from "./components/Welcome.svelte";
  import ExportProblems from "./components/ExportProblems.svelte";
  import ExportDialog from "./components/ExportDialog.svelte";
  import Icon from "./components/Icon.svelte";
  import { app, back, filterOf, refreshStatus, toast, viewKey, TIMELINE_VIEWS } from "./lib/state.svelte";
  import { isTauri, isMac, onEvent, revealPath, call, type ExportStatus, type ScanStatus } from "./lib/api";
  import { addSource } from "./lib/actions";
  import { fmtCount, fmtRange, plural } from "./lib/format";

  const s = $derived(app.status);
  const hasSources = $derived(!!s && s.sources.length > 0);
  const scanning = $derived(!!s?.scan.running);

  const names: Record<string, string> = {
    photos: "Photos",
    favorites: "Favorites",
    videos: "Videos",
    live: "Live photos",
    archive: "Archive",
    trash: "Trash",
  };
  const isTimeline = $derived((TIMELINE_VIEWS as readonly string[]).includes(app.view.kind));
  const title = $derived.by(() => {
    const v = app.view;
    if (v.kind === "album") return v.title;
    if (v.kind === "person") return v.name;
    if (v.kind === "search") return `“${v.q}”`;
    return (count && app.place) || names[v.kind] || "";
  });

  const empty = $derived.by(() => {
    const v = app.view;
    switch (v.kind) {
      case "photos":
        return scanning
          ? { t: "Importing your library…", x: "Photos appear here as they are found, newest first." }
          : { t: "No photos found", x: "Check that the folder contains your unzipped Google Takeout export." };
      case "favorites":
        return { t: "No favorites yet", x: "Favorites from Google Photos show up here. Press F while viewing a photo to add one." };
      case "videos":
        return { t: "No videos", x: "" };
      case "live":
        return { t: "No Live or motion photos", x: "iPhone Live Photos and Pixel/Samsung motion photos appear here." };
      case "archive":
        return { t: "Nothing archived", x: "Items you archived in Google Photos are kept out of All and shown here." };
      case "trash":
        return { t: "Trash is empty", x: "Items that were in your Google Photos trash when you exported show up here." };
      case "search":
        return { t: `No results for “${v.q}”`, x: "Try a file name, a person, an album, a camera, a year like 2019 or a month like July." };
      default:
        return { t: "Nothing here yet", x: "" };
    }
  });

  const count = $derived(app.current?.n ?? 0);
  const range = $derived.by(() => {
    const t = app.current;
    if (!t || t.n === 0) return "";
    return fmtRange(t.ts[t.n - 1], t.ts[0]);
  });

  function exportAll() {
    if (app.current) app.exporting = Array.from(app.current.ids);
  }

  // ---- live updates -------------------------------------------------------
  let lastExport: ExportStatus | null = null;
  $effect(() => {
    const e = s?.export;
    if (!e) return;
    if (lastExport?.running && !e.running) {
      const ok = e.done - e.failed;
      const msg = e.failed
        ? `Exported ${fmtCount(ok)} of ${fmtCount(e.total)}. ${plural(e.failed, "item")} failed`
        : e.cancelled
          ? `Export stopped after ${fmtCount(ok)} of ${fmtCount(e.total)}`
          : `Exported ${plural(ok, "item")}`;
      toast(msg, isTauri ? { label: isMac ? "Show in Finder" : "Show folder", run: () => revealPath(e.dest) } : undefined, 9000);
      // Never let a missing photo go unnoticed: say exactly which ones failed.
      if (e.errors.length) app.problems = e.errors;
    }
    lastExport = e;
  });

  onMount(() => {
    refreshStatus();
    const unlisten: Array<() => void> = [];
    onEvent<ScanStatus>("scan-progress", (p) => {
      if (app.status) app.status = { ...app.status, scan: p };
    }).then((u) => unlisten.push(u));
    onEvent<ExportStatus>("export-progress", (p) => {
      if (app.status) app.status = { ...app.status, export: p };
    }).then((u) => unlisten.push(u));
    onEvent("library-changed", () => refreshStatus()).then((u) => unlisten.push(u));

    const timer = setInterval(() => refreshStatus(), isTauri ? 3000 : 1500);

    if (isTauri) {
      import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const p = e.payload;
            if (p.type === "enter" || p.type === "over") app.dragging = true;
            else if (p.type === "leave") app.dragging = false;
            else if (p.type === "drop") {
              app.dragging = false;
              if (p.paths.length) addSource(p.paths[0]);
            }
          })
          .then((u) => unlisten.push(u)),
      );
    }
    return () => {
      clearInterval(timer);
      unlisten.forEach((u) => u());
    };
  });
</script>

<div class="app">
  <TopBar />
  <main>
    {#if !s}
      <div></div>
    {:else if !hasSources && app.view.kind !== "library"}
      <Welcome />
    {:else if app.view.kind === "people"}
      <PeoplePage />
    {:else if app.view.kind === "albums"}
      <AlbumsPage />
    {:else if app.view.kind === "library"}
      <LibraryPage />
    {:else}
      <div class="page">
        <div class="band">
          {#if app.view.kind === "album" || app.view.kind === "person"}
            <button class="icon-btn back" title="Back" aria-label="Back" onclick={back}><Icon icon={ArrowLeft} /></button>
          {/if}
          <div class="band-title">
            <h1 class="display">{title}</h1>
            <div class="band-sub">
              {#if count}<span>{plural(count, "item")}</span><span>{range}</span>{/if}
            </div>
          </div>
          <div class="band-tools">
            <TimelineTools filters={isTimeline} />
            {#if !isTimeline && count}
              <button class="btn" onclick={exportAll}><Icon icon={Download} size={16} /> Export all</button>
            {/if}
          </div>
        </div>
        {#key viewKey(app.view)}
          <PhotoGrid filter={filterOf(app.view)} emptyTitle={empty.t} emptyText={empty.x} />
        {/key}
      </div>
    {/if}
  </main>

  {#if app.selection.size > 0 && !app.viewer}
    <SelectionBar />
  {/if}
  {#if app.viewer}
    <Viewer />
  {/if}
  {#if app.exporting}
    <ExportDialog />
  {/if}

  {#if app.problems}
    <ExportProblems />
  {/if}

  <div class="toasts">
    {#if s?.export.running}
      <div class="toast progress">
        <div class="tt">Exporting {fmtCount(s.export.done)} of {fmtCount(s.export.total)}</div>
        <div class="meter"><div style="width:{(s.export.done / Math.max(1, s.export.total)) * 100}%"></div></div>
        <button class="act" onclick={() => call("cancel_export")}>Cancel</button>
      </div>
    {/if}
    {#each app.toasts as t (t.id)}
      <div class="toast">
        <span>{t.text}</span>
        {#if t.action}<button class="act" onclick={t.action.run}>{t.action.label}</button>{/if}
      </div>
    {/each}
  </div>

  {#if app.dragging}
    <div class="dropzone">
      <div class="dz">
        <Icon icon={FolderPlus} size={36} />
        <div class="display">Drop your Takeout folder</div>
      </div>
    </div>
  {/if}
</div>

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  main {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  .back {
    margin: 0 -14px 24px -8px;
  }
  .toasts {
    position: fixed;
    left: var(--pad);
    bottom: 22px;
    z-index: 300;
    display: flex;
    flex-direction: column;
    gap: 8px;
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    max-width: min(420px, calc(100vw - 48px));
    min-height: 44px;
    padding: 6px 6px 6px 14px;
    display: flex;
    align-items: center;
    gap: 14px;
    border-radius: 10px;
    background: var(--raised);
    color: var(--text);
    box-shadow: var(--shadow);
    font-size: 13px;
    animation: up 0.18s ease;
  }
  .toast > span {
    flex: 1;
    padding: 6px 8px 6px 0;
  }
  @keyframes up {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
  }
  .toast.progress {
    width: 300px;
    flex-wrap: wrap;
    gap: 4px 14px;
    padding-bottom: 12px;
  }
  .tt {
    flex: 1;
  }
  .toast .meter {
    order: 3;
    flex-basis: 100%;
    margin-right: 8px;
  }
  .act {
    height: 32px;
    padding: 0 10px;
    border-radius: 7px;
    font-weight: 600;
    white-space: nowrap;
  }
  .act:hover {
    background: var(--fill);
  }
  .dropzone {
    position: fixed;
    inset: 0;
    z-index: 400;
    padding: 20px;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
  }
  .dz {
    height: 100%;
    border: 2px dashed var(--mark);
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
  }
</style>
