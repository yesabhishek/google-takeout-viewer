<script lang="ts">
  import { untrack } from "svelte";
  import { Images } from "lucide";
  import Icon from "./Icon.svelte";
  import { call, mediaUrl, type Album } from "../lib/api";
  import { app, navigate } from "../lib/state.svelte";
  import { plural, fmtRange } from "../lib/format";

  let albums = $state<Album[] | null>(null);
  $effect(() => {
    void app.generation;
    untrack(async () => (albums = await call<Album[]>("albums")));
  });
</script>

<div class="page">
  <div class="band">
    <div class="band-title">
      <h1 class="display">Albums</h1>
      <div class="band-sub">{#if albums?.length}<span>{plural(albums.length, "album")}</span>{/if}</div>
    </div>
  </div>
  <div class="page-body">
    {#if albums && albums.length === 0}
      <div class="empty-note">
        <div class="h2">No albums yet</div>
        <p>Albums from your Takeout export appear here once their folders have been imported.</p>
      </div>
    {:else if albums}
      <div class="grid">
        {#each albums as a (a.id)}
          <button class="card" onclick={() => navigate({ kind: "album", id: a.id, title: a.title })}>
            <span class="cover">
              {#if a.cover}
                <img src={mediaUrl("thumb", a.cover)} alt="" loading="lazy" />
              {:else}
                <Icon icon={Images} size={28} />
              {/if}
            </span>
            <span class="title">{a.title}</span>
            <span class="meta">{plural(a.count, "item")}{#if a.start}, {fmtRange(a.start, a.end)}{/if}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 28px 20px;
  }
  .card {
    min-width: 0;
    text-align: left;
    display: flex;
    flex-direction: column;
  }
  .cover {
    aspect-ratio: 4 / 3;
    margin-bottom: 10px;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: 4px;
    background: var(--placeholder);
    color: var(--text-3);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .card:hover .title {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .title {
    font-size: 15px;
    font-weight: 620;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    margin-top: 1px;
    font-size: 13px;
    color: var(--text-3);
  }
</style>
