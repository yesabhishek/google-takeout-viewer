<script lang="ts">
  import { FolderPlus } from "lucide";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";
  import { addFolder } from "../lib/actions";
  import { isTauri, isMac, openUrl, WEBSITE } from "../lib/api";

  const computer = isMac ? "Mac" : "computer";
</script>

<div class="welcome">
  <div class="inner">
    <Logo size={92} />
    <h1>Every photo you took out of Google, back in one place.</h1>
    <p class="lede">
      Choose the folder where you unzipped your Google Takeout, or the drive it is on. Takeout Viewer reads it where it
      is and never changes a file.
    </p>
    <div class="go">
      <button class="btn solid big" onclick={addFolder}><Icon icon={FolderPlus} /> Choose Takeout folder</button>
      {#if isTauri}<span class="muted">or drop it on this window</span>{/if}
    </div>

    <dl>
      <div>
        <dt>More than one zip?</dt>
        <dd>Unzip every <b>takeout-*.zip</b> into the same folder. Split albums are joined for you.</dd>
      </div>
      <div>
        <dt>Old external drive?</dt>
        <dd>It is read gently, and small previews are kept on this {computer} so you can browse with the drive unplugged.</dd>
      </div>
      <div>
        <dt>Private photos?</dt>
        <dd>Nothing is uploaded. No account, no tracking, just this {computer}.</dd>
      </div>
    </dl>

    <button class="link" onclick={() => openUrl(WEBSITE)}>Made by Abhishek Choudhury</button>
  </div>
</div>

<style>
  .welcome {
    height: 100%;
    overflow-y: auto;
    display: grid;
    align-items: center;
    padding: 24px clamp(24px, 9vw, 140px) 56px;
  }
  .inner {
    max-width: 820px;
  }
  h1 {
    max-width: 700px;
    margin: 26px 0 16px;
    font-size: clamp(34px, 4.4vw, 52px);
    line-height: 1.06;
    font-weight: 660;
    font-stretch: 118%;
    letter-spacing: -0.035em;
    text-wrap: balance;
  }
  .lede {
    max-width: 560px;
    margin: 0 0 26px;
    font-size: 17px;
    line-height: 1.5;
    color: var(--text-2);
    text-wrap: pretty;
  }
  .go {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 16px;
  }
  .big {
    height: 46px;
    padding: 0 20px;
    border-radius: 10px;
    font-size: 15px;
  }
  dl {
    margin: 56px 0 30px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 22px 32px;
  }
  dt {
    font-weight: 640;
  }
  dd {
    margin: 3px 0 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-2);
  }
  dd b {
    font-weight: 600;
  }
</style>
