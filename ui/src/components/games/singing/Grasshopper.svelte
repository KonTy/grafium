<script module lang="ts">
  export type GrasshopperPose = "stand" | "crouch" | "leap" | "fall" | "grumpy" | "cheer";
</script>
<script lang="ts">
  let { pose, mouth = 0, look = 0 }: {
    pose: GrasshopperPose;
    /** How wide the mouth is open, from 0 to 1. */
    mouth?: number;
    /** Where the eyes point, from -1 (up) to 1 (down). */
    look?: number;
  } = $props();
  const id = $props.id();
  /** Joint angles in degrees. A limb hangs straight down at 0; negative swings it forward. */
  interface Joints { near: [thigh: number, shin: number, foot: number]; far: [number, number, number]; nearArm: [upper: number, lower: number]; farArm: [number, number]; sink: number; lean: number; head: number; feelers: number; brows: number }
  const POSES: Record<GrasshopperPose, Joints> = {
    stand: { near: [4, 2, -6], far: [-7, 5, 2], nearArm: [16, -26], farArm: [-34, -58], sink: 0, lean: 0, head: 0, feelers: 0, brows: 0 },
    crouch: { near: [-54, 108, -54], far: [-57, 114, -57], nearArm: [58, -38], farArm: [42, -30], sink: 21, lean: 20, head: -14, feelers: 16, brows: 0 },
    leap: { near: [48, 14, 26], far: [16, 44, 24], nearArm: [-128, -22], farArm: [-150, -14], sink: 0, lean: 20, head: -16, feelers: -34, brows: -3 },
    fall: { near: [-58, 64, 12], far: [42, 40, 12], nearArm: [128, 38], farArm: [-138, -44], sink: 0, lean: -16, head: 12, feelers: 30, brows: -5 },
    grumpy: { near: [4, 2, -6], far: [-7, 5, 2], nearArm: [34, -104], farArm: [-18, -92], sink: 0, lean: 3, head: 7, feelers: 26, brows: 4 },
    cheer: { near: [6, 2, -8], far: [-9, 5, 4], nearArm: [138, 26], farArm: [-138, -24], sink: 0, lean: -4, head: -8, feelers: -10, brows: -4 },
  };
  const joints = $derived(POSES[pose]);
  const shocked = $derived(pose === "fall"), cross = $derived(pose === "grumpy");
  const open = $derived(shocked ? 1 : pose === "leap" || pose === "cheer" ? 0.7 : mouth);
  const turn = (degrees: number, x: number, y: number) => `transform-origin:${x}px ${y}px;transform:rotate(${degrees}deg)`;
</script>

{#snippet leg([thigh, shin, foot]: [number, number, number], far: boolean)}
  <g class="hopper-joint" style={turn(thigh, 0, -52)}>
    <path d="M-4.6-54C-6-44-4-34-2.6-27H2.8C4.4-35 6-45 4.8-54Z" fill={`url(#${id}-${far ? "deep" : "dark"})`} />
    <g class="hopper-joint" style={turn(shin, 0, -28)}>
      <path d="M0-30C-5-28-5.6-18-2-4H2.2C5.6-17 5-28 0-30Z" fill={`url(#${id}-${far ? "mid" : "lime"})`} />
      <g class="hopper-joint" style={turn(foot, 0, -4)}>
        <path d="M-3.6-6H3C4-4 7-4.4 10-2.8C12-1.6 12 0 11 0H-4C-5-2-4.6-4-3.6-6Z" fill={`url(#${id}-${far ? "ochre" : "gold"})`} /><path d="M-4.4-1.2H11.6L11 0H-4Z" fill="#7a5a12" />
      </g>
    </g>
  </g>
{/snippet}
{#snippet arm([upper, lower]: [number, number], far: boolean)}
  <g class="hopper-joint" style={turn(upper, 0, -80)}>
    <path d="M-3-81C-4.4-74-3-67-1.8-62H2.2C3.6-68 4.2-75 3-81Q0-84-3-81Z" fill={`url(#${id}-${far ? "deep" : "dark"})`} />
    <g class="hopper-joint" style={turn(lower, 0, -63)}>
      <path d="M0-65C-3.6-62-3.6-54-1.6-47H1.8C3.8-54 3.6-62 0-65Z" fill={`url(#${id}-${far ? "mid" : "lime"})`} />
      <path d="M-2.2-48.6C-4-45-4-42-2.6-39.6M0-48V-37.8M2-48.4C3.8-45 4-42 3-39.2M2.4-48C5-47 6-45.6 6.4-43.8" fill="none" stroke={far ? "#c9a91c" : "#ffd92e"} stroke-width="2.3" stroke-linecap="round" /><circle cx=".2" cy="-46.4" r="3.1" fill={far ? "#c9a91c" : "#ffd92e"} />
    </g>
  </g>
{/snippet}

<!-- Drawn standing on 0,0 and facing right. Joints turn, so every change of pose is one smooth movement. -->
<defs>
  {#each [["deep", "#1d6b35", "#124a26"], ["dark", "#3a9a45", "#1f7036"], ["mid", "#6fb53a", "#4a8f30"], ["lime", "#b4e458", "#74bd38"], ["gold", "#ffe95c", "#eeb81c"], ["ochre", "#d9b526", "#a88312"], ["coat", "#2f8a42", "#175c30"]] as [name, from, to]}
    <linearGradient id={`${id}-${name}`} x2=".7" y2="1"><stop stop-color={from} /><stop offset="1" stop-color={to} /></linearGradient>
  {/each}
  <radialGradient id={`${id}-face`} cx=".62" cy=".34" r=".8"><stop stop-color="#8edb52" /><stop offset=".55" stop-color="#4fb043" /><stop offset="1" stop-color="#267a39" /></radialGradient>
</defs>
<g class="hopper-joint" style={`transform:translateY(${joints.sink}px)`}>
  {@render leg(joints.far, true)}
  <g class="hopper-joint" style={turn(joints.lean, 0, -52)}>
    <path d="M-5-60C-12-54-17-44-17-36C-10-39-3-47 0-55ZM-3-58C-7-50-8-42-6-35C0-41 3-50 3-57Z" fill={`url(#${id}-coat)`} />
    {@render arm(joints.farArm, true)}
    <path d="M-7-52C-9-62-8-76-4-84H4C9-76 10-62 7-52Q0-46-7-52Z" fill={`url(#${id}-coat)`} />
    <path d="M-1-84H4C9-76 9.6-65 7.8-56Q3-52-2-55C-4-64-3-76-1-84Z" fill={`url(#${id}-gold)`} />
    <path d="M-2.6-66Q3-63 8.8-66" fill="none" stroke="#d69c12" stroke-width=".8" /><circle cx="4.8" cy="-73" r=".9" fill="#a86f0c" /><circle cx="5.2" cy="-61" r=".9" fill="#a86f0c" />
    <path d="M-2-92H3L3.4-83H-2.4Z" fill="#1f7036" />
    <g class="hopper-joint" style={turn(joints.head, 0, -88)}>
      <g class="hopper-joint" style={turn(joints.feelers, -1, -112)}>
        <path d="M-4-111C-6-124-9-136-17-137C-21-137-22-133-20-131M1-112C1-126 0-139-6-143C-10-145-13-142-12-139" fill="none" stroke="#1f7036" stroke-width="1.5" stroke-linecap="round" />
      </g>
      <path d="M-13-102C-13-111-6-115 1-114.5C9-114 14-109 14.6-102C18-99 18-93 13-90.5C8-86-2-86-7-90C-11-93-13-97-13-102Z" fill={`url(#${id}-face)`} />
      <path d="M8-99C14-101 18-98 16.6-94C15-91 9-90 6-92.5C4-95 5-98 8-99Z" fill="#b9e868" opacity=".75" /><ellipse cx="-8" cy="-96" rx="2.8" ry="2" fill="#c8ee77" opacity=".6" />
      <ellipse cx="-.6" cy="-104" rx={shocked ? 6.4 : 5.6} ry={shocked ? 7.2 : 6.2} fill="#fff" /><ellipse cx="9.8" cy="-104.4" rx={shocked ? 5 : 4.3} ry={shocked ? 6.8 : 5.7} fill="#fff" />
      <g class="hopper-joint" style={`transform:translateY(${look * 2.6}px)`}>
        <circle cx={shocked ? 0 : 1.4} cy="-104" r={shocked ? 1.7 : 3} fill="#17251b" /><circle cx={shocked ? 10 : 11} cy="-104.4" r={shocked ? 1.5 : 2.5} fill="#17251b" />
        {#if !shocked}<circle cx="2.4" cy="-105.4" r="1" fill="#fff" /><circle cx="11.8" cy="-105.6" r=".8" fill="#fff" />{/if}
      </g>
      {#if cross}<path d="M-8-112L7-105.5L7-112ZM16-111L7-105.5L7-112Z" fill="#3f9d40" />{/if}
      <g class="hopper-joint" style={`transform:translateY(${cross ? 0 : joints.brows}px)`}>
        <path d={cross ? "M-7-111L5-106M15-110.5L8.4-106" : shocked ? "M-6-109Q-2-114 3-111M7-111.5Q11-114 14-109.5" : "M-6-110.4Q-1-114 4-111.4M7.6-112Q11-113.6 14-110.6"} fill="none" stroke="#14502a" stroke-width="2.2" stroke-linecap="round" />
      </g>
      {#if cross}<path d="M4-90.6Q8.6-95 13-91.4" fill="none" stroke="#6d2312" stroke-width="1.8" stroke-linecap="round" />
      {:else if open > 0.12}<ellipse cx="8.4" cy="-92.4" rx={shocked ? 3.4 : 4.4} ry={0.8 + open * 3.4} fill="#7d1f14" /><ellipse cx="8.4" cy={-91.6 + open * 1.8} rx="2.6" ry={0.3 + open * 1.2} fill="#ff8f77" />
      {:else}<path d="M3-93.6Q8-89 13.4-93.8" fill="none" stroke="#6d2312" stroke-width="1.6" stroke-linecap="round" />{/if}
    </g>
    <path d="M1.4-84L-4-87.4Q-5.4-84-4-80.6ZM1.4-84L7-87.4Q8.4-84 7-80.6Z" fill="#e5484d" /><circle cx="1.4" cy="-84" r="1.9" fill="#b4232a" />
    {@render arm(joints.nearArm, false)}
  </g>
  {@render leg(joints.near, false)}
</g>
