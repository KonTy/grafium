<script lang="ts">
  import type { GameProps } from "../../lib/gameRegistry";
  import { nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import { isGameSoundMuted, playLevelUp, playMiss, playRunComplete, playTone } from "../../lib/gameAudio";
  import SingingGame from "./singing/SingingGame.svelte";
  import type { SingingHost } from "./singing/host";
  let { records, onScore }: GameProps = $props();
  const host: SingingHost = {
    get records() { return records; },
    saveRecord: (score, recordId) => onScore(score, recordId),
    storage: {
      get(key) { try { return localStorage.getItem(key); } catch { return null; } },
      set(key, value) { try { localStorage.setItem(key, value); } catch { /* The game continues; only this memory is lost. */ } },
    },
    levels: {
      start: startingLevel,
      next: nextLevel,
      remember: rememberLevel,
    },
    sound: { muted: isGameSoundMuted, tone: playTone, success: playLevelUp, miss: playMiss, finished: playRunComplete },
  };
</script>

<SingingGame {host} />
