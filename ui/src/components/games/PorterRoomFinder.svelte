<script lang="ts">
  import { courseNumber, findMaps, mapCredit, mapName, PORTER_MAPS, type PorterMap } from "../../lib/porter";
  let { recent, bests, solved, onPick }: {
    recent: readonly string[]; bests: Readonly<Record<string, number>>; solved: ReadonlySet<string>; onPick: (map: PorterMap) => void;
  } = $props();
  const SHOWN = 40;
  let query = $state("");
  const searching = $derived(query.trim() !== "");
  const found = $derived(searching ? findMaps(query) : recent.flatMap(id => PORTER_MAPS.find(map => map.id === id) ?? []));
  function status(map: PorterMap): string {
    const room = courseNumber(map);
    return [room && `Adventure room ${room}`, `Level ${map.level}`,
      bests[map.id] ? `Best ${bests[map.id]} moves` : solved.has(map.id) ? "Solved" : recent.includes(map.id) ? "Played" : ""].filter(Boolean).join(" · ");
  }
</script>

<section class="porter-finder" aria-label="Find a room">
  <label>Play a room by name<input type="search" bind:value={query} placeholder="Part of a name, e.g. golden or tower" autocomplete="off" spellcheck="false" /></label>
  {#if searching || found.length}
    <p role="status">{!searching ? "Played recently" : !found.length ? "No room has that name." : found.length > SHOWN ? `First ${SHOWN} of ${found.length} rooms` : `${found.length} ${found.length === 1 ? "room" : "rooms"}`}</p>
    <ul>
      {#each found.slice(0, SHOWN) as map (map.id)}
        <li><button onclick={() => onPick(map)}><strong>{mapName(map)}</strong><span>{status(map)}</span><small>{mapCredit(map)}</small></button></li>
      {/each}
    </ul>
  {/if}
</section>
