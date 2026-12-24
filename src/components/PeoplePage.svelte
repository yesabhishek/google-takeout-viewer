<script lang="ts">
  import { untrack } from "svelte";
  import { User } from "lucide";
  import Icon from "./Icon.svelte";
  import { call, mediaUrl, type Person } from "../lib/api";
  import { app, navigate } from "../lib/state.svelte";
  import { plural } from "../lib/format";

  let people = $state<Person[] | null>(null);
  $effect(() => {
    void app.generation;
    untrack(async () => (people = await call<Person[]>("people")));
  });
</script>

<div class="page">
  <div class="band">
    <div class="band-title">
      <h1 class="display">People</h1>
      <div class="band-sub">{#if people?.length}<span>{plural(people.length, "person", "people")}</span>{/if}</div>
    </div>
  </div>
  <div class="page-body">
    {#if people && people.length === 0}
      <div class="empty-note">
        <div class="h2">No people yet</div>
        <p>Takeout includes only the people you named in Google Photos. Anyone with a name shows up here with their photos.</p>
      </div>
    {:else if people}
      <div class="grid">
        {#each people as p (p.id)}
          <button class="person" onclick={() => navigate({ kind: "person", id: p.id, name: p.name })}>
            <span class="pic">
              {#if p.cover}
                <img src={mediaUrl("thumb", p.cover)} alt="" loading="lazy" />
              {:else}
                <Icon icon={User} size={28} />
              {/if}
            </span>
            <span class="name">{p.name}</span>
            <span class="count">{plural(p.count, "item")}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 26px 16px;
  }
  .person {
    min-width: 0;
    display: flex;
    flex-direction: column;
    text-align: left;
  }
  .pic {
    aspect-ratio: 4 / 5;
    margin-bottom: 9px;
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
  .person:hover .name {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .name {
    font-weight: 620;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-size: 13px;
    color: var(--text-3);
  }
</style>
