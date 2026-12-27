<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { addPrivateLibraryLocation, movePrivateLibraryLocation, privateLibrary, refreshPrivateLibrary, removePrivateLibraryLocation, type ReaderLocation } from "../lib/privateReader";
  import { libraryLocationName, libraryLocations } from "../lib/libraryLocations";
  import { androidReaderRequest, isAndroidReader } from "../lib/privateReaderAndroid";
  import SettingsHelp from "./SettingsHelp.svelte";
  let { expanded = false }: { expanded?: boolean } = $props();
  const android = isAndroidReader();
  const locations = $derived(libraryLocations($privateLibrary));
  let busy = $state(false);
  let error = $state("");
  let message = $state("");
  let removing = $state("");

  async function run(action: () => Promise<void>) {
    busy = true; error = ""; message = "";
    try { await action(); } catch (cause) { error = String(cause); }
    finally { busy = false; }
  }
  /** Ask for a folder and add it: the Library page's quick action. */
  export async function add(): Promise<void> {
    if (busy) return;
    await run(async () => {
      if (android) {
        const before = new Set(locations.map(location => location.path));
        if (!await androidReaderRequest("pickLocation")) return;
        await refreshPrivateLibrary();
        const added = libraryLocations($privateLibrary).find(location => !before.has(location.path));
        message = added ? addedMessage(added.path) : "That folder is already a Library location.";
        return;
      }
      const path = await open({ directory: true, multiple: false, title: "Add a Library location" });
      if (typeof path !== "string") return;
      await addPrivateLibraryLocation(path);
      message = addedMessage(path);
    });
  }
  function addedMessage(path: string): string {
    return `Added ${libraryLocationName(path)}. Originals stay in that folder; nothing is copied into your graph.`;
  }
  async function changeFolder(location: ReaderLocation) {
    const path = await open({ directory: true, multiple: false, defaultPath: location.path,
      title: `Choose where ${libraryLocationName(location.path)} is now` });
    if (typeof path !== "string") return;
    await movePrivateLibraryLocation(location.path, path);
    message = `${libraryLocationName(path)} now uses ${path}. Its items kept their progress and bookmarks.`;
  }
  async function confirmRemove(location: ReaderLocation, index: number) {
    removing = location.path;
    await tick();
    document.getElementById(`location-cancel-${index}`)?.focus();
  }
  async function removeLocation(location: ReaderLocation) {
    await removePrivateLibraryLocation(location.path);
    removing = "";
    message = `Removed ${libraryLocationName(location.path)} from Library. The files in it were not touched.`;
  }
</script>

{#if expanded}
  <section class="library-locations" aria-label="Manage Library locations">
    <div class="help-row">
      <h2>Library locations</h2>
      <SettingsHelp title="Library locations">
        <p>{android ? "Add folders on this device or on an SD card." : "Add folders on this computer, external drives, SD cards, or file-server shares mounted as folders."} Grafium finds EPUBs, audiobooks, and videos in each. An audiobook folder may contain nested disc folders; each loose audio file is a separate item.</p>
        <p>When a drive is unplugged or a share is not mounted, its items stay in Library, marked Disconnected, with their progress, bookmarks, and search index. Reconnect it and choose Rescan to open them again.{android ? "" : " If the drive is now mounted at a different path, use Change folder; its items keep their history."}</p>
        <p>Device-local books, listening progress, and automatic bookmarks never enter graph sync or AI.
          Intentionally written journal [[Book title]] notes are ordinary shared graph content.
          Do not choose a cloud-backed folder if you need originals to remain only on this device; external backup and whole-device policies are outside Grafium’s control.</p>
      </SettingsHelp>
    </div>
    {#if locations.length}
      <ul class="locations" aria-label="Library locations">
        {#each locations as location, index (location.path)}
          <li>
            <div class="location-head">
              <strong>{libraryLocationName(location.path)}</strong>
              <span class="location-state" class:offline={!location.connected}>{location.connected ? "Connected" : "Disconnected"}</span>
            </div>
            <span class="location-detail">{location.path} · {location.items} {location.items === 1 ? "item" : "items"}{!location.connected && location.reason ? ` · ${location.reason}` : ""}</span>
            {#if location.connected && location.reason}<span class="error">{location.reason}</span>{/if}
            {#if removing === location.path}
              <div class="remove-location" role="group" aria-label={`Confirm removing ${libraryLocationName(location.path)}`}>
                <p class="warning">Remove “{libraryLocationName(location.path)}” from Library?{location.items ? ` Its ${location.items} ${location.items === 1 ? "item leaves Library with its" : "items leave Library with their"} reading progress, bookmarks, and search index.` : ""} The files in the folder are not touched.</p>
                <div class="actions"><button id={`location-cancel-${index}`} disabled={busy} onclick={() => removing = ""}>Cancel</button>
                  <button disabled={busy} onclick={() => run(() => removeLocation(location))}>Remove location</button></div>
              </div>
            {:else}
              <div class="actions">{#if !android}<button disabled={busy} onclick={() => run(() => changeFolder(location))}>Change folder…</button>{/if}
                <button disabled={busy} onclick={() => confirmRemove(location, index)}>Remove…</button></div>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p>No Library locations yet. Use Add location to choose a folder.</p>
    {/if}
  </section>
{/if}
{#if busy}<p class="status" role="status">Updating Library locations…</p>{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if message}<p class="status" role="status">{message}</p>{/if}

<style>
  .library-locations { margin: 18px 0; padding: 14px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg-primary); font-size: 13px; }
  .help-row, .actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; } h2 { margin: 0; font-size: 15px; }
  .status { font-size: 13px; }
  button { font: inherit; color: var(--text-primary); padding: 7px 10px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg-primary); cursor: pointer; }
  button:disabled { opacity: .5; } button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .error { color: var(--danger, #c44); overflow-wrap: anywhere; } .warning { color: var(--danger, #c44); font-weight: 600; }
  .locations { list-style: none; padding: 0; margin: 12px 0 0; display: flex; flex-direction: column; gap: 10px; }
  .locations li { display: flex; flex-direction: column; gap: 6px; padding: 10px; border: 1px solid var(--border); border-radius: 6px; }
  .location-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .location-head strong { overflow-wrap: anywhere; }
  .location-state { flex-shrink: 0; font-size: 12px; font-weight: 600; color: var(--accent); }
  .location-state.offline { color: var(--task-todo-fg, var(--text-secondary)); }
  .location-detail { color: var(--text-secondary); font-size: 12px; overflow-wrap: anywhere; }
  .remove-location p { margin: 0 0 8px; }
  @media (pointer: coarse) { button { min-height: 44px; } }
</style>
