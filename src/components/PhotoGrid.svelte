<script lang="ts">
  import { untrack } from "svelte";
  import { Check, Heart, CircleDot, Play, ImageOff } from "lucide";
  import Icon from "./Icon.svelte";
  import { callBin, mediaUrl } from "../lib/api";
  import {
    decode,
    layout,
    firstVisible,
    lastVisible,
    HEADER_H,
    FLAG_VIDEO,
    FLAG_LIVE,
    FLAG_FAV,
    type Timeline,
    type Layout,
  } from "../lib/timeline";
  import { app, setRowHeight } from "../lib/state.svelte";
  import { dayLabel, fmtDuration, monthYear } from "../lib/format";

  let {
    filter,
    emptyTitle = "No photos here yet",
    emptyText = "",
  }: { filter: Record<string, unknown>; emptyTitle?: string; emptyText?: string } = $props();

  const PAD_L = 24;
  const PAD_R = 60;
  const PAD_TOP = 4;

  let scroller: HTMLDivElement | undefined = $state();
  let clientW = $state(0);
  let viewH = $state(0);
  let scrollTop = $state(0);
  let tl = $state.raw<Timeline | null>(null);
  let loading = $state(true);
  let error = $state("");

  // Re-layout at most every ~90ms while the window is being resized: a full
  // justified layout of 100k+ items costs tens of milliseconds.
  let layoutW = $state(0);
  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const w = clientW;
    if (layoutW === 0 || !tl || tl.n < 5000) {
      layoutW = w;
      return;
    }
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => (layoutW = w), 90);
  });

  const gridTop = PAD_TOP;
  const rowH = $derived(Math.max(90, Math.min(app.rowHeight, (layoutW - PAD_L - PAD_R) / 2.2)));
  const L = $derived.by<Layout | null>(() => {
    if (!tl || layoutW <= 0) return null;
    return layout(tl, layoutW - PAD_L - PAD_R, rowH);
  });
  const totalH = $derived(gridTop + (L?.height ?? 0) + 48);
  const maxScroll = $derived(Math.max(1, totalH - viewH));

  // ---- data -------------------------------------------------------------
  let seq = 0;
  async function load() {
    const my = ++seq;
    try {
      const buf = await callBin("timeline", { filter });
      if (my !== seq) return;
      const t = decode(buf);
      tl = t;
      app.current = t;
      error = "";
      // drop selected ids that vanished
      for (const id of app.selection) if (!t.index.has(id)) app.selection.delete(id);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void app.generation;
    untrack(load);
  });

  // ---- scroll anchoring: keep the top item steady across relayouts -------
  let anchor: { id: number; ratio: number } | null = null;
  function remember() {
    if (!L || !tl || !scroller || scroller.scrollTop < 4) {
      anchor = null;
      return;
    }
    const top = scroller.scrollTop - gridTop;
    const i = firstVisible(L, top);
    anchor = i < tl.n ? { id: tl.ids[i], ratio: (top - L.y[i]) / L.th[i] } : null;
  }
  $effect(() => {
    const l = L;
    const t = tl;
    untrack(() => {
      if (!l || !t || !scroller || !anchor) return;
      const i = t.index.get(anchor.id);
      if (i !== undefined) scroller.scrollTop = l.y[i] + gridTop + anchor.ratio * l.th[i];
    });
  });

  let raf = 0;
  function onScroll() {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      if (!scroller) return;
      scrollTop = scroller.scrollTop;
      remember();
    });
  }

  // ---- virtualization ------------------------------------------------------
  const range = $derived.by(() => {
    if (!L) return [0, 0];
    const top = scrollTop - gridTop - viewH * 0.75;
    const bottom = scrollTop - gridTop + viewH * 1.75;
    return [firstVisible(L, top), lastVisible(L, bottom)];
  });
  const visible = $derived.by(() => {
    const [a, b] = range;
    const out: number[] = [];
    for (let i = a; i < b; i++) out.push(i);
    return out;
  });
  const visibleHeaders = $derived.by(() => {
    if (!L) return [];
    const top = scrollTop - gridTop - viewH * 0.75;
    const bottom = scrollTop - gridTop + viewH * 1.75;
    return L.headers.filter((h) => h.y + HEADER_H + rowH * 1.6 >= top && h.y <= bottom);
  });

  // ---- reveal the item the viewer was showing ------------------------------
  $effect(() => {
    const id = app.revealId;
    if (id === null || !L || !tl || !scroller) return;
    untrack(() => {
      const i = tl!.index.get(id);
      app.revealId = null;
      if (i === undefined) return;
      const y = L!.y[i] + gridTop;
      if (y < scroller!.scrollTop || y + L!.th[i] > scroller!.scrollTop + viewH) {
        scroller!.scrollTop = y - viewH / 3;
      }
    });
  });

  // ---- interaction -----------------------------------------------------------
  let lastClicked = -1;
  function toggle(i: number, shift: boolean) {
    if (!tl) return;
    const id = tl.ids[i];
    if (shift && lastClicked >= 0) {
      const [a, b] = lastClicked < i ? [lastClicked, i] : [i, lastClicked];
      for (let k = a; k <= b; k++) app.selection.add(tl.ids[k]);
    } else if (app.selection.has(id)) {
      app.selection.delete(id);
    } else {
      app.selection.add(id);
    }
    lastClicked = i;
  }

  function onClick(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (!tl) return;
    const head = target.closest<HTMLElement>("[data-first]");
    if (head && target.closest(".hcheck")) {
      const a = Number(head.dataset.first);
      const b = Number(head.dataset.last);
      let all = true;
      for (let k = a; k < b; k++) if (!app.selection.has(tl.ids[k])) all = false;
      for (let k = a; k < b; k++) {
        if (all) app.selection.delete(tl.ids[k]);
        else app.selection.add(tl.ids[k]);
      }
      return;
    }
    const tile = target.closest<HTMLElement>("[data-i]");
    if (!tile) return;
    const i = Number(tile.dataset.i);
    if (target.closest(".check") || app.selection.size > 0 || e.metaKey || e.ctrlKey) {
      toggle(i, e.shiftKey);
      return;
    }
    lastClicked = i;
    app.viewer = { timeline: tl, index: i };
  }

  function dayAllSelected(a: number, b: number): boolean {
    if (!tl || app.selection.size === 0) return false;
    for (let k = a; k < b; k++) if (!app.selection.has(tl.ids[k])) return false;
    return true;
  }

  function onKey(e: KeyboardEvent) {
    if (app.viewer || app.exporting) return;
    const el = e.target as HTMLElement;
    if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA")) return;
    if (e.key === "Escape" && app.selection.size) {
      app.selection.clear();
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a" && tl) {
      e.preventDefault();
      for (let i = 0; i < tl.n; i++) app.selection.add(tl.ids[i]);
    } else if (e.key === "+" || e.key === "=") {
      setRowHeight(app.rowHeight * 1.2);
    } else if (e.key === "-") {
      setRowHeight(app.rowHeight / 1.2);
    }
  }

  function onWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      setRowHeight(app.rowHeight * Math.exp(-e.deltaY * 0.01));
    }
  }

  function imgLoaded(e: Event) {
    (e.currentTarget as HTMLImageElement).classList.add("ok");
  }
  function imgError(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    const n = Number(img.dataset.retry || 0);
    if (n >= 5) {
      img.classList.add("broken");
      return;
    }
    img.dataset.retry = String(n + 1);
    setTimeout(() => {
      if (img.isConnected) img.src = mediaUrl("thumb", Number(img.dataset.id), `r${n + 1}`);
    }, 250 * (n + 1) * (n + 1));
  }

  // ---- scrubber ------------------------------------------------------------
  const showScrubber = $derived(!!L && totalH > viewH * 2.5);
  const yearMarks = $derived.by(() => {
    if (!L || viewH <= 0) return [];
    const marks: { year: number; top: number }[] = [];
    let last = -100;
    for (const y of L.years) {
      const top = Math.max(12, Math.min(viewH - 16, ((y.y + gridTop) / maxScroll) * viewH));
      if (top - last >= 20) {
        marks.push({ year: y.year, top });
        last = top;
      }
    }
    return marks;
  });
  const thumbTop = $derived(Math.min(viewH - 2, (scrollTop / maxScroll) * viewH));
  let hoverY = $state<number | null>(null);
  let dragging = $state(false);

  function labelAt(scrollPos: number): string {
    if (!L || !tl || tl.n === 0) return "";
    const i = Math.min(tl.n - 1, firstVisible(L, scrollPos - gridTop + 1));
    return monthYear(tl.ts[i]);
  }
  const hoverLabel = $derived(hoverY === null ? "" : labelAt((hoverY / viewH) * maxScroll));
  // The page title follows the timeline.
  $effect(() => {
    if (L && tl) app.place = labelAt(scrollTop);
  });

  function scrubTo(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const y = Math.max(0, Math.min(r.height, e.clientY - r.top));
    hoverY = y;
    if (scroller) scroller.scrollTop = (y / r.height) * maxScroll;
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="wrap">
  <div
    class={["scroller", { selecting: app.selection.size > 0 }]}
    bind:this={scroller}
    bind:clientWidth={clientW}
    bind:clientHeight={viewH}
    onscroll={onScroll}
    onwheel={onWheel}
  >
    {#if error}
      <div class="empty"><div class="h2">Couldn’t load this view</div><p>{error}</p></div>
    {:else if tl && tl.n === 0 && !loading}
      <div class="empty">
        <div class="h2">{emptyTitle}</div>
        {#if emptyText}<p>{emptyText}</p>{/if}
      </div>
    {/if}

    {#if L && tl}
      {const t = $derived(tl)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="canvas" style="height:{L.height + 48}px; margin-left:{PAD_L}px; width:{L.width}px" onclick={onClick}>
        {#each visibleHeaders as h (h.first)}
          {const all = $derived(dayAllSelected(h.first, h.last))}
          {const label = $derived(dayLabel(h.day, h.newYear))}
          <div class={["dh", { all }]} style="left:{h.x}px; top:{h.y}px; max-width:{Math.max(h.width, 160)}px" data-first={h.first} data-last={h.last}>
            <span class="date">{label.date}</span>
            <span class="wd">{label.weekday}</span>
            <button class="hcheck">{all ? "Deselect" : "Select"}</button>
          </div>
        {/each}
        {#each visible as i (t.ids[i])}
          {const id = $derived(t.ids[i])}
          {const f = $derived(t.flags[i])}
          {const sel = $derived(app.selection.has(id))}
          <div
            class={["tile", { sel }]}
            data-i={i}
            style="transform:translate({L.x[i]}px,{L.y[i]}px); width:{L.tw[i]}px; height:{L.th[i]}px"
          >
            <img
              src={mediaUrl("thumb", id)}
              alt=""
              draggable="false"
              decoding="async"
              data-id={id}
              onload={imgLoaded}
              onerror={imgError}
            />
            <span class="brokenmark"><Icon icon={ImageOff} size={22} /></span>
            {#if f & FLAG_VIDEO}
              <span class="badge"><Icon icon={Play} size={11} fill />{fmtDuration(t.dur[i])}</span>
            {:else if f & FLAG_LIVE}
              <span class="badge"><Icon icon={CircleDot} size={13} />Live</span>
            {/if}
            {#if f & FLAG_FAV}
              <span class="fav"><Icon icon={Heart} size={15} fill /></span>
            {/if}
            <button class="check" title="Select" aria-label="Select" tabindex="-1">
              <Icon icon={Check} size={15} />
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if showScrubber}
    <div
      class={["scrub", { active: dragging || hoverY !== null }]}
      role="scrollbar"
      aria-controls="grid"
      aria-valuenow={Math.round((scrollTop / maxScroll) * 100)}
      tabindex="-1"
      onpointerdown={(e) => {
        dragging = true;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        scrubTo(e);
      }}
      onpointermove={(e) => {
        if (dragging) scrubTo(e);
        else {
          const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
          hoverY = e.clientY - r.top;
        }
      }}
      onpointerup={() => (dragging = false)}
      onpointerleave={() => {
        if (!dragging) hoverY = null;
      }}
    >
      {#each yearMarks as m (m.year)}
        <div class="yr" style="top:{m.top}px">{m.year}</div>
      {/each}
      <div class="pos" style="top:{thumbTop}px"></div>
      {#if hoverY !== null}
        <div class="hline" style="top:{hoverY}px"></div>
        <div class="bubble" style="top:{hoverY}px">{hoverLabel}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .scroller {
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
  }
  .scroller::-webkit-scrollbar {
    display: none;
  }
  .canvas {
    position: relative;
    contain: strict;
  }
  .empty {
    max-width: 460px;
    padding: 36px var(--pad);
    color: var(--text-2);
  }
  .empty .h2 {
    color: var(--text);
  }
  .empty p {
    margin: 6px 0 0;
  }

  .dh {
    position: absolute;
    height: 38px;
    padding-bottom: 8px;
    display: flex;
    align-items: flex-end;
    gap: 7px;
    font-size: 13px;
    line-height: 20px;
    white-space: nowrap;
    overflow: hidden;
  }
  .date {
    font-weight: 640;
  }
  .wd {
    color: var(--text-3);
  }
  .hcheck {
    padding: 0 7px;
    border-radius: 5px;
    background: var(--fill);
    color: var(--text-2);
    font-size: 12px;
    font-weight: 600;
    opacity: 0;
  }
  .hcheck:hover {
    background: var(--fill-2);
    color: var(--text);
  }
  .hcheck:focus-visible {
    outline-offset: -2px;
  }
  .dh:hover .hcheck,
  .hcheck:focus-visible,
  .selecting .hcheck {
    opacity: 1;
  }

  .tile {
    position: absolute;
    left: 0;
    top: 0;
    overflow: hidden;
    border-radius: 3px;
    background: var(--placeholder);
    cursor: pointer;
    will-change: transform;
  }
  .tile img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0;
    transition: opacity 0.2s ease;
  }
  .tile img:global(.ok) {
    opacity: 1;
  }
  .brokenmark {
    position: absolute;
    inset: 0;
    display: none;
    place-items: center;
    color: var(--text-3);
  }
  .tile img:global(.broken) + .brokenmark {
    display: grid;
  }
  /* Picked photos keep their size and get a marigold frame, like a grease
     pencil mark on a contact sheet. */
  .tile::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
  }
  .tile:hover::after {
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.5);
  }
  .tile.sel::after {
    box-shadow: inset 0 0 0 4px var(--mark), inset 0 0 0 5px rgba(0, 0, 0, 0.35);
  }
  .check {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 2;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgba(18, 21, 22, 0.55);
    color: #fff;
    opacity: 0;
  }
  .check:hover {
    background: rgba(18, 21, 22, 0.85);
  }
  .tile:hover .check,
  .selecting .check {
    opacity: 1;
  }
  /* While picking, an empty box means "not picked". */
  .selecting .check {
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.9);
  }
  .selecting .check :global(svg) {
    visibility: hidden;
  }
  .selecting .tile.sel .check {
    background: var(--mark);
    color: var(--on-mark);
    box-shadow: none;
  }
  .selecting .tile.sel .check :global(svg) {
    visibility: visible;
  }
  .badge {
    position: absolute;
    right: 7px;
    bottom: 7px;
    z-index: 1;
    height: 20px;
    padding: 0 7px;
    display: flex;
    align-items: center;
    gap: 4px;
    border-radius: 5px;
    background: rgba(18, 21, 22, 0.62);
    color: #fff;
    font-size: 11.5px;
    font-weight: 600;
    pointer-events: none;
  }
  .fav {
    position: absolute;
    left: 9px;
    bottom: 9px;
    z-index: 1;
    color: #fff;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.7));
    pointer-events: none;
  }

  .scrub {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 56px;
    cursor: row-resize;
    touch-action: none;
    z-index: 5;
  }
  .yr {
    position: absolute;
    right: 16px;
    font-size: 11.5px;
    font-weight: 520;
    color: var(--text-3);
    transform: translateY(-50%);
    pointer-events: none;
  }
  .scrub.active .yr {
    color: var(--text);
  }
  .pos {
    position: absolute;
    right: 0;
    width: 12px;
    height: 3px;
    border-radius: 2px 0 0 2px;
    background: var(--mark);
    pointer-events: none;
  }
  .hline {
    position: absolute;
    right: 0;
    width: 12px;
    height: 1px;
    background: var(--text);
    pointer-events: none;
  }
  .bubble {
    position: absolute;
    right: 60px;
    transform: translateY(-50%);
    padding: 5px 10px;
    border-radius: 7px;
    background: var(--text);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
  }
</style>
