<script lang="ts">
  import { Search, X, Sun, Moon, HardDrive, User, Images } from "lucide";
  import Icon from "./Icon.svelte";
  import Activity from "./Activity.svelte";
  import { app, navigate, back, TIMELINE_VIEWS, type View } from "../lib/state.svelte";
  import { theme, setTheme } from "../lib/theme.svelte";
  import { call, isTauri, isMac, mediaUrl, type Person, type Album } from "../lib/api";
  import { plural } from "../lib/format";

  let focused = $state(false);
  let input: HTMLInputElement | undefined = $state();
  let people = $state<Person[]>([]);
  let albums = $state<Album[]>([]);
  let loadedGen = -1;
  let debounce: ReturnType<typeof setTimeout> | undefined;

  const hasSources = $derived(!!app.status?.sources.length);
  const places: { label: string; view: View; kinds: string[] }[] = [
    { label: "Photos", view: { kind: "photos" }, kinds: [...TIMELINE_VIEWS] },
    { label: "People", view: { kind: "people" }, kinds: ["people", "person"] },
    { label: "Albums", view: { kind: "albums" }, kinds: ["albums", "album"] },
  ];

  async function loadLists() {
    if (loadedGen === app.generation) return;
    loadedGen = app.generation;
    [people, albums] = await Promise.all([call<Person[]>("people"), call<Album[]>("albums")]);
  }

  const q = $derived(app.query.trim().toLowerCase());
  const peopleHits = $derived(q ? people.filter((p) => p.name.toLowerCase().includes(q)).slice(0, 4) : people.slice(0, 5));
  const albumHits = $derived(q ? albums.filter((a) => a.title.toLowerCase().includes(q)).slice(0, 4) : []);

  function onInput() {
    clearTimeout(debounce);
    debounce = setTimeout(() => {
      const v = app.query.trim();
      if (v) navigate({ kind: "search", q: v });
      else if (app.view.kind === "search") back();
    }, 280);
  }

  function submit(e: Event) {
    e.preventDefault();
    clearTimeout(debounce);
    const v = app.query.trim();
    if (v) navigate({ kind: "search", q: v });
    focused = false;
    input?.blur();
  }

  function clearSearch() {
    clearTimeout(debounce);
    app.query = "";
    if (app.view.kind === "search") back();
    input?.focus();
  }

  function onKey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f" && !app.viewer) {
      e.preventDefault();
      input?.focus();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<header class={["topbar", { inset: isTauri && isMac }]} data-tauri-drag-region>
  {#if hasSources}
    <nav aria-label="Main">
      {#each places as p (p.label)}
        {const on = $derived(p.kinds.includes(app.view.kind))}
        <button class={["place", { on }]} aria-current={on ? "page" : undefined} onclick={() => navigate(p.view)}>{p.label}</button>
      {/each}
    </nav>
  {/if}
  <div class="drag" data-tauri-drag-region></div>

  {#if hasSources}
    <Activity />
    <form class={["search", { focused }]} onsubmit={submit} role="search">
      <Icon icon={Search} size={16} />
      <input
        bind:this={input}
        bind:value={app.query}
        oninput={onInput}
        onfocus={() => {
          focused = true;
          loadLists();
        }}
        onblur={() => setTimeout(() => (focused = false), 150)}
        placeholder="Search"
        aria-label="Search photos, people, albums, cameras and dates"
        spellcheck="false"
        autocomplete="off"
      />
      {#if app.query}
        <button type="button" class="clear" title="Clear search" onclick={clearSearch}><Icon icon={X} size={15} /></button>
      {/if}

      {#if focused && (peopleHits.length || albumHits.length)}
        <div class="suggest">
          {#each peopleHits as p (p.id)}
            <button type="button" class="sg" onmousedown={() => navigate({ kind: "person", id: p.id, name: p.name })}>
              <span class="pic">{#if p.cover}<img src={mediaUrl("thumb", p.cover)} alt="" />{:else}<Icon icon={User} size={16} />{/if}</span>
              <span class="nm">{p.name}</span>
              <span class="muted">Person</span>
            </button>
          {/each}
          {#each albumHits as a (a.id)}
            <button type="button" class="sg" onmousedown={() => navigate({ kind: "album", id: a.id, title: a.title })}>
              <span class="pic">{#if a.cover}<img src={mediaUrl("thumb", a.cover)} alt="" />{:else}<Icon icon={Images} size={16} />{/if}</span>
              <span class="nm">{a.title}</span>
              <span class="muted">Album, {plural(a.count, "item")}</span>
            </button>
          {/each}
        </div>
      {/if}
    </form>
  {/if}

  <button
    class="icon-btn"
    title={theme.dark ? "Switch to light" : "Switch to dark"}
    aria-label={theme.dark ? "Switch to light theme" : "Switch to dark theme"}
    onclick={() => setTheme(theme.dark ? "light" : "dark")}
  >
    <Icon icon={theme.dark ? Sun : Moon} />
  </button>
  <button
    class={["icon-btn", { on: app.view.kind === "library" }]}
    title="Library and settings"
    aria-label="Library and settings"
    aria-current={app.view.kind === "library" ? "page" : undefined}
    onclick={() => navigate({ kind: "library" })}
  >
    <Icon icon={HardDrive} />
  </button>
</header>

<style>
  .topbar {
    flex: none;
    height: var(--bar-h);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 calc(var(--pad) - 8px) 0 var(--pad);
    position: relative;
    z-index: 20;
  }
  .topbar.inset {
    padding-left: 92px;
  }
  nav {
    display: flex;
    gap: 22px;
    align-self: stretch;
  }
  .place {
    position: relative;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-3);
  }
  .place:hover,
  .place.on {
    color: var(--text);
  }
  .place.on::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 13px;
    height: 2px;
    border-radius: 1px;
    background: var(--mark);
  }
  .drag {
    flex: 1;
    align-self: stretch;
    min-width: 12px;
  }
  .search {
    position: relative;
    width: 220px;
    flex: 0 1 auto;
    height: 34px;
    margin: 0 6px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: var(--r);
    background: var(--fill);
    color: var(--text-3);
    transition: width 0.18s ease;
  }
  .search.focused {
    width: 340px;
    box-shadow: 0 0 0 2px var(--text);
  }
  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    -webkit-user-select: text;
    user-select: text;
  }
  .search input::placeholder {
    color: var(--text-3);
    opacity: 1;
  }
  .clear {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 5px;
  }
  .clear:hover {
    background: var(--fill-2);
    color: var(--text);
  }
  .suggest {
    position: absolute;
    top: 42px;
    left: 0;
    right: 0;
    padding: 6px;
    border-radius: 12px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }
  .sg {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px;
    border-radius: 7px;
    text-align: left;
    font-size: 13px;
    color: var(--text);
  }
  .sg:hover {
    background: var(--fill);
  }
  .pic {
    width: 30px;
    height: 30px;
    flex: none;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: 4px;
    background: var(--placeholder);
    color: var(--text-3);
  }
  .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .nm {
    flex: 1;
    min-width: 0;
    font-weight: 560;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sg .muted {
    flex: none;
    font-size: 12px;
  }
</style>
