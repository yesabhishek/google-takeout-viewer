<script lang="ts">
  import { X, Copy } from "lucide";
  import Icon from "./Icon.svelte";
  import { navigate } from "../lib/state.svelte";
  import { call, isTauri, isMac, openUrl, type ItemDetails } from "../lib/api";
  import { fmtBytes, fmtDuration, fmtLongDate, fmtTime } from "../lib/format";

  let {
    details,
    onclose,
    onnavigate,
  }: { details: ItemDetails | null; onclose: () => void; onnavigate: () => void } = $props();

  const d = $derived(details);
  const mp = $derived(d && d.kind === 0 && d.width ? ((d.width * d.height) / 1e6).toFixed(1) : null);
  const dateSource = $derived(
    d?.dateSource === "takeout" ? "From Google Takeout" : d?.dateSource === "exif" ? "From the photo itself" : "From the file, no other date found",
  );

  function go(v: Parameters<typeof navigate>[0]) {
    onnavigate();
    navigate(v);
  }
</script>

<aside class="info" aria-label="Details">
  <div class="ihead">
    <span class="h2">Details</span>
    <button class="icon-btn" title="Close (i)" aria-label="Close details" onclick={onclose}><Icon icon={X} /></button>
  </div>
  {#if d}
    <div class="body">
      {#if d.description}<p class="desc">{d.description}</p>{/if}
      <dl>
        <dt>Taken</dt>
        <dd>
          {fmtLongDate(d.taken)}, {fmtTime(d.taken)}
          <small>{dateSource}</small>
        </dd>

        <dt>File</dt>
        <dd>
          <span class="wrapany">{d.name}</span>
          <small>
            {fmtBytes(d.size)}{#if d.width}, {d.width} × {d.height}{/if}{#if mp}, {mp} MP{/if}{#if d.kind === 1 && d.durationMs}, {fmtDuration(d.durationMs / 1000)}{/if}
          </small>
          {#if d.live}<small>Includes a short clip (Live or motion photo)</small>{/if}
        </dd>

        {#if d.camera}
          <dt>Camera</dt>
          <dd>{d.camera}</dd>
        {/if}

        {#if d.lat !== null && d.lon !== null}
          <dt>Place</dt>
          <dd>
            {d.lat.toFixed(5)}, {d.lon.toFixed(5)}
            <button class="link" onclick={() => openUrl(`https://maps.apple.com/?ll=${d.lat},${d.lon}&q=Photo`)}>Open in Maps</button>
          </dd>
        {/if}

        {#if d.people.length}
          <dt>People</dt>
          <dd class="names">
            {#each d.people as p (p.id)}
              <button class="link" onclick={() => go({ kind: "person", id: p.id, name: p.name })}>{p.name}</button>
            {/each}
          </dd>
        {/if}

        {#if d.albums.length}
          <dt>Albums</dt>
          <dd class="names">
            {#each d.albums as a (a.id)}
              <button class="link" onclick={() => go({ kind: "album", id: a.id, title: a.title })}>{a.title}</button>
            {/each}
          </dd>
        {/if}

        <dt>Original</dt>
        <dd>
          <span class="wrapany">{d.path}</span>
          {#if d.duplicates > 0}
            <small>Also in {d.duplicates} other {d.duplicates === 1 ? "folder" : "folders"} of your Takeout</small>
          {/if}
          <span class="names">
            {#if isTauri}
              <button class="link" onclick={() => call("reveal", { id: d.id })}>Show in {isMac ? "Finder" : "File Explorer"}</button>
            {/if}
            <button class="link" onclick={() => navigator.clipboard?.writeText(d.path)}><Icon icon={Copy} size={13} /> Copy path</button>
          </span>
        </dd>
      </dl>
    </div>
  {/if}
</aside>

<style>
  .info {
    width: 320px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--text);
  }
  .ihead {
    height: var(--bar-h);
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px 0 22px;
  }
  .body {
    overflow-y: auto;
    padding: 4px 22px 32px;
    -webkit-user-select: text;
    user-select: text;
  }
  .desc {
    margin: 0 0 20px;
    font-size: 16px;
    line-height: 1.5;
  }
  dl {
    margin: 0;
  }
  dt {
    font-size: 12.5px;
    color: var(--text-3);
  }
  dd {
    margin: 1px 0 18px;
    font-weight: 540;
  }
  small {
    display: block;
    margin-top: 1px;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--text-3);
  }
  .wrapany {
    overflow-wrap: anywhere;
  }
  dd > .link {
    display: flex;
    margin-top: 4px;
  }
  .names {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin-top: 4px;
  }
</style>
