<script lang="ts">
  import { untrack } from "svelte";
  import {
    X,
    ChevronLeft,
    ChevronRight,
    Info,
    Heart,
    Download,
    Ellipsis,
    CircleDot,
    ExternalLink,
    FolderOpen,
    History,
    TriangleAlert,
    Maximize,
    Play,
  } from "lucide";
  import Icon from "./Icon.svelte";
  import InfoPanel from "./InfoPanel.svelte";
  import { app, toast } from "../lib/state.svelte";
  import { call, mediaUrl, isTauri, isMac, type ItemDetails } from "../lib/api";
  import { FLAG_VIDEO, FLAG_LIVE } from "../lib/timeline";
  import { fmtCount, fmtLongDate, fmtTime } from "../lib/format";

  const v = $derived(app.viewer!);
  const t = $derived(v.timeline);
  const index = $derived(v.index);
  const id = $derived(t.ids[index]);
  const isVideo = $derived(!!(t.flags[index] & FLAG_VIDEO));
  const isLive = $derived(!!(t.flags[index] & FLAG_LIVE));

  let info = $state(loadInfoPref());
  let details = $state<ItemDetails | null>(null);
  let showOriginal = $state(false);
  let fullLoaded = $state(false);
  let fullFailed = $state(false);
  /** The web view couldn't decode the original, so ask the app to decode it. */
  let viaPreview = $state(false);
  let menu = $state(false);
  /** Only the photo: no bar, strip or arrows. */
  let bare = $state(false);

  // A strip of neighbours. These are the cached previews the grid already made,
  // so it costs the drive nothing.
  const STRIP = 9;
  const strip = $derived.by(() => {
    const out: number[] = [];
    for (let i = Math.max(0, index - STRIP); i <= Math.min(t.n - 1, index + STRIP); i++) out.push(i);
    return out;
  });

  function loadInfoPref() {
    try {
      return localStorage.getItem("viewerInfo") === "1";
    } catch {
      return false;
    }
  }
  $effect(() => {
    try {
      localStorage.setItem("viewerInfo", info ? "1" : "0");
    } catch {
      /* ignore */
    }
  });

  // details for the current item
  const cache = new Map<number, ItemDetails>();
  async function fetchDetails(i: number) {
    const hit = cache.get(i);
    if (hit) return hit;
    const d = await call<ItemDetails>("item", { id: i });
    cache.set(i, d);
    return d;
  }
  $effect(() => {
    const cur = id;
    untrack(() => {
      fullLoaded = false;
      fullFailed = false;
      viaPreview = false;
      showOriginal = false;
      resetZoom();
      details = cache.get(cur) ?? null;
      fetchDetails(cur).then((d) => {
        if (cur === id) details = d;
      });
    });
    // Only once you settle on a photo: skimming with the arrow keys shouldn't
    // make an old drive read three originals per step.
    const timer = setTimeout(prefetch, 250);
    return () => clearTimeout(timer);
  });

  const shownId = $derived(showOriginal && details?.originalId ? details.originalId : id);
  const fullSrc = $derived.by(() => {
    if (!details || details.id !== id) return null;
    if (!details.online) return null;
    if (isVideo) return details.playable ? mediaUrl("media", shownId) : null;
    return details.displayable && !viaPreview ? mediaUrl("media", shownId) : mediaUrl("preview", shownId);
  });

  // neighbours: warm the cache so stepping through feels instant
  function prefetch() {
    for (const d of [1, -1, 2]) {
      const j = index + d;
      if (j < 0 || j >= t.n) continue;
      const nid = t.ids[j];
      new Image().src = mediaUrl("thumb", nid);
      if (!(t.flags[j] & FLAG_VIDEO)) {
        fetchDetails(nid).then((nd) => {
          if (nd.online && nd.displayable) new Image().src = mediaUrl("media", nid);
        });
      }
    }
  }

  function go(d: number) {
    const j = index + d;
    if (j < 0 || j >= t.n) return;
    app.viewer = { timeline: t, index: j };
  }

  function close() {
    app.revealId = id;
    app.viewer = null;
  }

  // ---- stage geometry & zoom ---------------------------------------------
  let stageW = $state(0);
  let stageH = $state(0);
  const box = $derived.by(() => {
    const w = t.w[index] || 4;
    const h = t.h[index] || 3;
    const a = w / h;
    // never upscale beyond the native size (videos may scale to fit)
    const maxW = isVideo ? stageW : Math.min(stageW, Math.max(w, 320));
    let bw = Math.min(maxW, stageH * a);
    let bh = bw / a;
    if (bh > stageH) {
      bh = stageH;
      bw = bh * a;
    }
    return { w: bw, h: bh };
  });
  let zoom = $state(1);
  let tx = $state(0);
  let ty = $state(0);
  function resetZoom() {
    zoom = 1;
    tx = 0;
    ty = 0;
  }
  function zoomAt(nz: number, cx: number, cy: number) {
    nz = Math.min(8, Math.max(1, nz));
    // keep the point under the cursor fixed
    const k = nz / zoom;
    tx = cx - (cx - tx) * k;
    ty = cy - (cy - ty) * k;
    zoom = nz;
    if (zoom === 1) {
      tx = 0;
      ty = 0;
    }
  }
  function stageCoords(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2];
  }
  function onWheel(e: WheelEvent) {
    if (isVideo) return;
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      const [cx, cy] = stageCoords(e);
      zoomAt(zoom * Math.exp(-e.deltaY * 0.01), cx, cy);
    } else if (zoom > 1) {
      e.preventDefault();
      tx -= e.deltaX;
      ty -= e.deltaY;
    }
  }
  function onDbl(e: MouseEvent) {
    if (isVideo) return;
    const [cx, cy] = stageCoords(e);
    zoomAt(zoom > 1 ? 1 : 2.5, cx, cy);
  }
  let drag = $state<{ x: number; y: number; tx: number; ty: number } | null>(null);
  function onDown(e: PointerEvent) {
    if (zoom <= 1 || isVideo) return;
    drag = { x: e.clientX, y: e.clientY, tx, ty };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    tx = drag.tx + e.clientX - drag.x;
    ty = drag.ty + e.clientY - drag.y;
  }

  // ---- Live Photos ------------------------------------------------------------
  let motionEl: HTMLVideoElement | undefined = $state();
  let motionPlaying = $state(false);
  function playMotion() {
    if (!motionEl) return;
    motionEl.currentTime = 0;
    motionEl.play().then(
      () => (motionPlaying = true),
      () => (motionPlaying = false),
    );
  }
  $effect(() => {
    if (isLive && motionEl && details?.online) {
      // play once when opened
      const el = motionEl;
      if (el.readyState >= 3) playMotion();
      else el.addEventListener("canplay", () => playMotion(), { once: true });
    }
  });

  // ---- actions ----------------------------------------------------------------
  async function toggleFav() {
    if (!details) return;
    const value = !details.favorite;
    await call("set_favorite", { ids: [id], value });
    details = { ...details, favorite: value };
    cache.set(id, details);
    toast(value ? "Added to favorites" : "Removed from favorites", undefined, 2000);
  }

  async function reveal() {
    menu = false;
    await call("reveal", { id: shownId }).catch((e) => toast(String(e)));
  }
  async function openExternal() {
    menu = false;
    toast("Opening a read-only copy, so the original can’t be changed", undefined, 4000);
    await call("open_external", { id: shownId }).catch((e) => toast(String(e)));
  }

  function onKey(e: KeyboardEvent) {
    if (app.exporting) return;
    const el = e.target as HTMLElement;
    if (el && el.tagName === "INPUT") return;
    if (e.key === "Escape") {
      if (menu) menu = false;
      else if (zoom > 1) resetZoom();
      else if (bare) bare = false;
      else close();
    } else if (e.key === "ArrowRight") go(1);
    else if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "i") info = !info;
    else if (e.key === "h") bare = !bare;
    else if (e.key === "f" || e.key === "s") toggleFav();
    else if (e.key === "+" || e.key === "=") zoomAt(zoom * 1.5, 0, 0);
    else if (e.key === "-") zoomAt(zoom / 1.5, 0, 0);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class={["viewer", { bare }]} role="dialog" tabindex="-1" aria-modal="true" aria-label="Photo viewer">
  <div class="main">
    <div class={["bar", { inset: isTauri && isMac }]} data-tauri-drag-region>
      <button class="icon-btn" title="Close (Esc)" aria-label="Close" onclick={close}><Icon icon={X} size={20} /></button>
      <div class="when" data-tauri-drag-region>
        <b>{fmtLongDate(t.ts[index])}</b>
        <span>{fmtTime(t.ts[index])}</span>
      </div>
      <span class="count" data-tauri-drag-region>{fmtCount(index + 1)} of {fmtCount(t.n)}</span>
      {#if isLive}
        <button class={["icon-btn", { on: motionPlaying }]} onmouseenter={playMotion} onclick={playMotion} title="Play the live photo" aria-label="Play the live photo">
          <Icon icon={CircleDot} />
        </button>
      {/if}
      <button class="icon-btn" title="Favorite (F)" aria-label="Favorite" aria-pressed={!!details?.favorite} onclick={toggleFav}>
        <Icon icon={Heart} fill={!!details?.favorite} />
      </button>
      <button class="icon-btn" title="Export" aria-label="Export" onclick={() => (app.exporting = [id])}><Icon icon={Download} /></button>
      <button class={["icon-btn", { on: info }]} title="Details (I)" aria-label="Details" aria-pressed={info} onclick={() => (info = !info)}>
        <Icon icon={Info} />
      </button>
      <button class="icon-btn" title="Only the photo (H)" aria-label="Show only the photo" onclick={() => (bare = true)}><Icon icon={Maximize} /></button>
      {#if isTauri || details?.originalId}
        <div class="menuwrap">
          <button class="icon-btn" title="More" aria-label="More" aria-expanded={menu} onclick={() => (menu = !menu)}><Icon icon={Ellipsis} /></button>
          {#if menu}
            <div class="menu">
              {#if isTauri}
                <button onclick={reveal}><Icon icon={FolderOpen} size={16} /> Show in {isMac ? "Finder" : "File Explorer"}</button>
                <button onclick={openExternal}><Icon icon={ExternalLink} size={16} /> Open a copy in the default app</button>
              {/if}
              {#if details?.originalId}
                <button
                  onclick={() => {
                    showOriginal = !showOriginal;
                    fullLoaded = false;
                    fullFailed = false;
                    viaPreview = false;
                    menu = false;
                  }}
                >
                  <Icon icon={History} size={16} />
                  {showOriginal ? "Show the edited version" : "Show it before edits"}
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="stage"
      bind:clientWidth={stageW}
      bind:clientHeight={stageH}
      onwheel={onWheel}
      ondblclick={onDbl}
      onpointerdown={onDown}
      onpointermove={onMove}
      onpointerup={() => (drag = null)}
      onclick={() => (menu = false)}
    >
      <div
        class={["box", { zoomed: zoom > 1, dragging: drag !== null }]}
        style="width:{box.w}px; height:{box.h}px; transform: translate({tx}px, {ty}px) scale({zoom})"
      >
        <img class="thumb" src={mediaUrl("thumb", shownId)} alt="" draggable="false" />
        {#if isVideo}
          {#if fullSrc}
            {#key fullSrc}
              <!-- svelte-ignore a11y_media_has_caption, a11y_autoplay -->
              <video class="full show" src={fullSrc} controls autoplay playsinline poster={mediaUrl("thumb", shownId)} onerror={() => (fullFailed = true)}></video>
            {/key}
          {/if}
        {:else if fullSrc}
          {#key fullSrc}
            <img
              class={["full", { show: fullLoaded }]}
              src={fullSrc}
              alt={details?.name ?? ""}
              draggable="false"
              onload={() => (fullLoaded = true)}
              onerror={() => {
                if (details?.displayable && !viaPreview) viaPreview = true;
                else fullFailed = true;
              }}
            />
          {/key}
          {#if isLive && !showOriginal}
            {#key id}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video
                class={["motion", { show: motionPlaying }]}
                bind:this={motionEl}
                src={mediaUrl("motion", id)}
                muted
                playsinline
                preload="auto"
                onended={() => (motionPlaying = false)}
                onerror={() => (motionPlaying = false)}
              ></video>
            {/key}
          {/if}
        {/if}
      </div>

      {#if details && !details.online}
        <div class="notice"><Icon icon={TriangleAlert} size={16} /> The drive with the original isn’t connected. This is a small preview.</div>
      {:else if isVideo && details && !details.playable}
        <div class="notice">
          <Icon icon={TriangleAlert} size={16} /> This video format ({details.ext.toUpperCase()}) can’t play here.
          {#if isTauri}<button class="link" onclick={openExternal}>Open in the default app</button>{/if}
        </div>
      {:else if fullFailed}
        <div class="notice"><Icon icon={TriangleAlert} size={16} /> The original file couldn’t be opened. It may be damaged.</div>
      {/if}

      {#if index > 0}
        <button class="nav prev" title="Previous (←)" aria-label="Previous" onclick={(e) => { e.stopPropagation(); go(-1); }}>
          <Icon icon={ChevronLeft} size={24} />
        </button>
      {/if}
      {#if index < t.n - 1}
        <button class="nav next" title="Next (→)" aria-label="Next" onclick={(e) => { e.stopPropagation(); go(1); }}>
          <Icon icon={ChevronRight} size={24} />
        </button>
      {/if}
    </div>

    {#if t.n > 1 && !bare}
      <div class="strip">
        {#each strip as i (t.ids[i])}
          <button class={{ here: i === index }} aria-label="Photo {i + 1}" aria-current={i === index} tabindex="-1" onclick={() => (app.viewer = { timeline: t, index: i })}>
            <img src={mediaUrl("thumb", t.ids[i])} alt="" draggable="false" />
            {#if t.flags[i] & FLAG_VIDEO}<Icon icon={Play} size={12} fill />{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if info && !bare}
    <InfoPanel {details} onclose={() => (info = false)} onnavigate={close} />
  {/if}
</div>

<style>
  .viewer {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    background: var(--stage);
    color: var(--text);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .bar {
    height: var(--bar-h);
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 12px;
    position: relative;
    z-index: 3;
  }
  .bar.inset {
    padding-left: 84px;
  }
  .bare .bar {
    display: none;
  }
  .when {
    flex: 1;
    min-width: 0;
    padding-left: 8px;
    display: flex;
    gap: 10px;
    white-space: nowrap;
    overflow: hidden;
  }
  .when b {
    font-weight: 640;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .when span,
  .count {
    color: var(--text-3);
  }
  .count {
    padding: 0 10px;
    font-size: 13px;
    white-space: nowrap;
  }
  .bar .icon-btn:hover,
  .bar .icon-btn.on {
    background: var(--fill-2);
  }
  .menuwrap {
    position: relative;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 40px;
    min-width: 250px;
    padding: 6px;
    border-radius: 12px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }
  .menu button {
    width: 100%;
    padding: 8px 10px;
    display: flex;
    align-items: center;
    gap: 11px;
    border-radius: 7px;
    font-size: 13px;
    font-weight: 540;
    text-align: left;
    white-space: nowrap;
  }
  .menu button:hover {
    background: var(--fill);
  }
  .stage {
    flex: 1;
    min-height: 0;
    position: relative;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
  .box {
    position: relative;
    transition: transform 0.12s ease-out;
    will-change: transform;
  }
  .box.zoomed {
    cursor: grab;
  }
  .box.dragging {
    transition: none;
  }
  .box.zoomed:active {
    cursor: grabbing;
  }
  .box img,
  .box video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    -webkit-user-select: none;
    user-select: none;
  }
  .full,
  .motion {
    opacity: 0;
    transition: opacity 0.2s;
  }
  .full:global(.show),
  .motion:global(.show) {
    opacity: 1;
  }
  .nav {
    position: absolute;
    top: 50%;
    z-index: 2;
    width: 40px;
    height: 56px;
    transform: translateY(-50%);
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: color-mix(in srgb, var(--raised) 78%, transparent);
    color: var(--text);
    opacity: 0;
    transition: opacity 0.15s;
  }
  .stage:hover .nav,
  .nav:focus-visible {
    opacity: 1;
  }
  .nav:hover {
    background: var(--raised);
  }
  .bare .nav {
    display: none;
  }
  .prev {
    left: 14px;
  }
  .next {
    right: 14px;
  }
  .strip {
    height: 76px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    overflow: hidden;
  }
  .strip button {
    position: relative;
    width: 38px;
    height: 48px;
    flex: none;
    overflow: hidden;
    border-radius: 3px;
    background: var(--placeholder);
    opacity: 0.55;
  }
  .strip button:hover {
    opacity: 1;
  }
  .strip .here {
    width: 56px;
    margin: 0 6px;
    opacity: 1;
    box-shadow: 0 0 0 2px var(--stage), 0 0 0 4px var(--mark);
  }
  .strip img {
    width: 100%;
    height: 100%;
    display: block;
    object-fit: cover;
  }
  .strip button :global(svg) {
    position: absolute;
    left: 5px;
    bottom: 5px;
    color: #fff;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.8));
  }
  .notice {
    position: absolute;
    bottom: 20px;
    left: 50%;
    z-index: 2;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 14px;
    border-radius: 10px;
    background: var(--raised);
    box-shadow: var(--shadow);
    font-size: 13px;
    white-space: nowrap;
  }
</style>
