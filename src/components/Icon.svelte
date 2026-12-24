<script lang="ts">
  import type { IconNode } from "lucide";

  let {
    icon,
    size = 18,
    fill = false,
    class: cls = "",
  }: { icon: IconNode; size?: number; fill?: boolean; class?: string } = $props();
</script>

<svg
  class={["icon", cls]}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={fill ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width="1.75"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each icon as [tag, attrs], i (i)}
    <svelte:element this={tag} {...attrs} />
  {/each}
</svg>

<style>
  .icon {
    flex: none;
    display: block;
  }
</style>
