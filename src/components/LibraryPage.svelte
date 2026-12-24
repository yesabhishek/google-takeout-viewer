<script lang="ts">
  import { FolderPlus, RefreshCw, X, HardDrive, Folder, FolderOpen, Pause, Play, TriangleAlert } from "lucide";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";
  import { app, refreshStatus, toast } from "../lib/state.svelte";
  import { theme, setTheme, type ThemeChoice } from "../lib/theme.svelte";
  import { call, revealPath, isTauri, isMac, confirmDialog, openUrl, WEBSITE, REPO, type DriveInfo, type Source } from "../lib/api";
  import { addFolder } from "../lib/actions";
  import { describeFolder, fmtAgo, fmtBytes, fmtCount, plural, shortPath } from "../lib/format";

  const s = $derived(app.status);
  const finder = isMac ? "Finder" : "File Explorer";
  const computer = isMac ? "Mac" : "computer";
  let cache = $state<{ bytes: number; files: number; path: string } | null>(null);
  let measuring = $state(false);

  async function measure() {
    measuring = true;
    cache = await call("cache_info");
    measuring = false;
  }
  async function rescan() {
    const started = await call<boolean>("rescan");
    toast(started ? "Rescanning your library…" : "A scan is already running");
    refreshStatus();
  }
  async function remove(id: number, path: string) {
    const name = describeFolder(path).name;
    const ok = await confirmDialog(
      `Remove “${name}” from Takeout Viewer?\n\nThis only forgets the index and thumbnails list. Your photos and the folder itself are not touched.`,
      "Remove",
    );
    if (!ok) return;
    await call("remove_source", { id });
    refreshStatus();
  }
  async function togglePause() {
    await call("thumbs_pause", { paused: !s?.thumbs.paused });
    refreshStatus();
  }
  async function clearCache() {
    if (!(await confirmDialog("Delete all cached thumbnails? They will be made again from your originals.", "Clear cache"))) return;
    await call("clear_cache");
    cache = null;
    app.generation++;
    refreshStatus();
  }
  async function setDrive(choice: DriveInfo["choice"]) {
    if (!s || s.drive.choice === choice) return;
    const drive = await call<DriveInfo>("set_drive_mode", { mode: choice });
    app.status = { ...s, drive };
  }

  function sourceStatus(src: Source): string {
    const parts = [src.online ? "Connected" : "Drive not connected", plural(src.files, "file")];
    if (s?.scan.running) parts.push("indexing now");
    else if (src.lastScan) parts.push(`indexed ${fmtAgo(src.lastScan)}`);
    else if (src.files) parts.push("indexing didn’t finish, press Rescan");
    else parts.push("not indexed yet");
    return parts.join(", ");
  }

  const driveModes: { id: DriveInfo["choice"]; label: string; text: string }[] = [
    { id: "auto", label: "Auto", text: "Picks a safe pace for each drive." },
    { id: "gentle", label: "Gentle", text: "One file at a time, with rests. For old or external hard drives." },
    { id: "balanced", label: "Balanced", text: "A couple of files at a time. For SSDs and newer drives." },
    { id: "fast", label: "Fast", text: `As fast as your ${computer} allows. For internal SSDs only.` },
  ];
  const themes: { id: ThemeChoice; label: string }[] = [
    { id: "system", label: "System" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
  ];
  const modeName = (m: string) => driveModes.find((d) => d.id === m)?.label ?? m;
  const pct = (d: number, t: number) => (t > 0 ? Math.min(100, (d / t) * 100) : 0);
</script>

<div class="page">
  <div class="band">
    <div class="band-title">
      <h1 class="display">Library</h1>
      <div class="band-sub">
        {#if s}
          <span>{plural(s.counts.photos, "photo")}</span>
          <span>{plural(s.counts.videos, "video")}</span>
          {#if s.counts.people}<span>{plural(s.counts.people, "person", "people")}</span>{/if}
          {#if s.counts.albums}<span>{plural(s.counts.albums, "album")}</span>{/if}
        {/if}
      </div>
    </div>
  </div>

  {#if s}
    <div class="page-body">
      <section>
        <div class="about">
          <h2 class="h2">Takeout folders</h2>
          <p>Your folders are only ever read. Nothing in them is changed, moved or deleted.</p>
        </div>
        <div>
          {#each s.sources as src (src.id)}
            {const f = $derived(describeFolder(src.path))}
            <div class="source">
              <span class="src-icon"><Icon icon={f.external ? HardDrive : Folder} size={20} /></span>
              <div class="grow" title={src.path}>
                <div class="name">{f.name}</div>
                <div class="sub">{f.where}</div>
                <div class={["sub", { off: !src.online }]}>{sourceStatus(src)}</div>
              </div>
              {#if isTauri && src.online}
                <button class="icon-btn" title="Show in {finder}" aria-label="Show in {finder}" onclick={() => revealPath(src.path)}><Icon icon={FolderOpen} /></button>
              {/if}
              <button class="icon-btn" title="Remove from Takeout Viewer. The files stay where they are." aria-label="Remove from Takeout Viewer" onclick={() => remove(src.id, src.path)}>
                <Icon icon={X} />
              </button>
            </div>
          {:else}
            <p class="none">No folders yet. Add the folder where you unzipped your Takeout.</p>
          {/each}

          {#if s.scan.running}
            <div class="job">
              <div class="row"><span>{s.scan.message || "Looking through your folders"}</span><button class="link" onclick={() => call("cancel_scan")}>Stop</button></div>
              <div class="meter"><div style="width:{s.scan.total ? pct(s.scan.done, s.scan.total) : 4}%"></div></div>
            </div>
          {:else if s.scan.error}
            <p class="note warn"><Icon icon={TriangleAlert} /> {s.scan.error}</p>
          {:else if s.scan.warning}
            <p class="note warn"><Icon icon={TriangleAlert} /> {s.scan.message}. {s.scan.warning}</p>
          {:else if s.scan.message}
            <p class="note">{s.scan.message}</p>
          {/if}

          <div class="acts">
            <button class="btn solid" onclick={addFolder}><Icon icon={FolderPlus} size={16} /> Add folder</button>
            <button class="btn" onclick={rescan} disabled={s.scan.running || !s.sources.length}>
              <Icon icon={RefreshCw} size={15} class={s.scan.running ? "spin" : ""} />
              {s.scan.running ? "Scanning" : "Rescan"}
            </button>
          </div>
        </div>
      </section>

      <section>
        <div class="about">
          <h2 class="h2">Drive care</h2>
          <p>How hard your drive is read while photos are imported. Slower is kinder to old disks.</p>
        </div>
        <div>
          <div class="seg" role="radiogroup" aria-label="Drive care">
            {#each driveModes as m (m.id)}
              <button class={{ on: s.drive.choice === m.id }} role="radio" aria-checked={s.drive.choice === m.id} onclick={() => setDrive(m.id)}>{m.label}</button>
            {/each}
          </div>
          <p class="note">{driveModes.find((m) => m.id === s.drive.choice)?.text} Reading at {modeName(s.drive.mode).toLowerCase()} pace now. {s.drive.reason}</p>
          {#if s.drive.struggling}
            <p class="note warn">
              <Icon icon={TriangleAlert} />
              Some files couldn’t be read, so reading has slowed down to protect the drive. Check the cable, try another
              port, or choose Gentle.
            </p>
          {/if}
        </div>
      </section>

      <section>
        <div class="about">
          <h2 class="h2">Previews</h2>
          <p>Small copies kept on this {computer}, so scrolling is instant and works with the drive unplugged.</p>
        </div>
        <div>
          {#if s.thumbs.total > 0}
            <div class="job">
              <div class="row">
                <span>
                  {#if s.thumbs.done >= s.thumbs.total}
                    All previews are ready
                  {:else if s.scan.running}
                    Waiting for the import to finish, {fmtCount(s.thumbs.done)} of {fmtCount(s.thumbs.total)} ready
                  {:else}
                    {fmtCount(s.thumbs.done)} of {fmtCount(s.thumbs.total)} ready{s.thumbs.paused ? ", paused" : ""}
                  {/if}
                </span>
                {#if cache}<span class="muted">{fmtBytes(cache.bytes)} in {plural(cache.files, "file")}</span>{/if}
              </div>
              {#if s.thumbs.done < s.thumbs.total}
                <div class="meter"><div style="width:{pct(s.thumbs.done, s.thumbs.total)}%"></div></div>
              {/if}
            </div>
          {/if}
          <div class="acts">
            {#if s.thumbs.total > s.thumbs.done}
              <button class="btn" onclick={togglePause}>
                <Icon icon={s.thumbs.paused ? Play : Pause} size={15} />
                {s.thumbs.paused ? "Resume" : "Pause"}
              </button>
            {/if}
            {#if !cache}
              <button class="btn" onclick={measure} disabled={measuring}>{measuring ? "Measuring" : "Measure size"}</button>
            {/if}
            <button class="btn" onclick={clearCache}>Clear previews</button>
          </div>
          <p class="note">
            {s.ffmpeg ? "AVI, MKV and WMV videos get previews too, using ffmpeg on this " + computer + "." : "Install ffmpeg to get previews for AVI, MKV and WMV videos."}
          </p>
          <p class="note path" title={s.dataDir}>Kept in {shortPath(s.dataDir, 64)}</p>
        </div>
      </section>

      <section>
        <div class="about">
          <h2 class="h2">Appearance</h2>
        </div>
        <div>
          <div class="seg" role="radiogroup" aria-label="Appearance">
            {#each themes as t (t.id)}
              <button class={{ on: theme.choice === t.id }} role="radio" aria-checked={theme.choice === t.id} onclick={() => setTheme(t.id)}>{t.label}</button>
            {/each}
          </div>
        </div>
      </section>

      <section>
        <div class="about">
          <h2 class="h2">How your originals stay safe</h2>
        </div>
        <ul>
          <li>Takeout files are opened for reading only. They are never modified, moved or deleted.</li>
          <li>Exports are new files, checked against the original after copying. Nothing is ever overwritten.</li>
          <li>Opening a photo in another app opens a read-only copy, so an editor can’t change the original.</li>
          <li>If the drive disconnects during a scan, the scan stops and your library stays as it was.</li>
        </ul>
      </section>

      <section>
        <div class="about">
          <Logo size={48} />
        </div>
        <div>
          <h2 class="h2">Takeout Viewer {s.version}</h2>
          <p class="why">
            Google Takeout hands you your whole photo library as a pile of zip files. That is great for owning your
            memories and terrible for looking at them. I built this to make the pile a place you can browse again, on your
            own {computer}, offline, without putting the originals at risk.
          </p>
          <p class="why">Abhishek Choudhury</p>
          <div class="links">
            <button class="link" onclick={() => openUrl(WEBSITE)}>abhishekchoudhury.com</button>
            <button class="link" onclick={() => openUrl(REPO)}>Source code on GitHub</button>
          </div>
        </div>
      </section>
    </div>
  {/if}
</div>

<style>
  section {
    max-width: 980px;
    display: grid;
    grid-template-columns: 260px minmax(0, 1fr);
    gap: 14px 48px;
    padding: 28px 0;
    border-top: 1px solid var(--line);
  }
  .about p {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--text-3);
  }
  .source {
    display: flex;
    align-items: center;
    gap: 14px;
    padding-bottom: 16px;
  }
  .src-icon {
    align-self: flex-start;
    margin-top: 2px;
    color: var(--text-2);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-size: 15px;
    font-weight: 620;
  }
  .name,
  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    font-size: 13px;
    color: var(--text-3);
  }
  .sub.off {
    color: var(--text);
    font-weight: 560;
  }
  .none {
    margin: 0 0 14px;
    color: var(--text-2);
  }
  .job {
    margin: 2px 0 16px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 8px;
    font-size: 13px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .note {
    max-width: 620px;
    margin: 12px 0 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .note + .acts {
    margin-top: 14px;
  }
  .source ~ .note {
    margin-top: 0;
  }
  .note.path {
    margin-top: 2px;
    color: var(--text-3);
    -webkit-user-select: text;
    user-select: text;
  }
  .note.warn {
    display: flex;
    gap: 10px;
    padding: 11px 13px;
    border-radius: var(--r);
    background: var(--warn-bg);
    color: var(--text);
  }
  ul {
    max-width: 620px;
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 9px;
    color: var(--text-2);
  }
  .why {
    max-width: 620px;
    margin: 8px 0 0;
    line-height: 1.55;
    color: var(--text-2);
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin-top: 14px;
  }
  @media (max-width: 860px) {
    section {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
