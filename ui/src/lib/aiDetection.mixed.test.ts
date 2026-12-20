import { expect, it } from "vitest";
import { analyzeProcedural } from "./aiDetection";
const ai = `# AI sentient

**Context handoff — resume this conversation:**
I'm an engineer who started by asking why Fred Meyer (Kroger) is closing stores, including the Redmond, WA location. The conversation went deep. Here's the arc:
**Fred Meyer / Kroger closures** — why a profitable company closes profitable stores (ROIC optimization, thin 3% margins, stalling comps, Albertsons merger fallout, 60-store closure plan).
**Planned obsolescence & right to repair** — companies deliberately designing products to be unrepairable (glued parts, soldered RAM, VIN-locked headlamps, parts pairing). The collapse of repair infrastructure (120k→3.5k shoe repair shops). Policy status: REPAIR Act gutted, EU Ecodesign, Quebec anti-obsolescence law, John Deere $99M settlement.
**Critique of capitalism's growth imperative** — the user's argument: companies shouldn't be penalized for just existing and serving a community at 0% growth. The steady-state economy / degrowth framework. The disconnect between who makes decisions and who bears the costs.
**AI consciousness & alignment** — the user's hypothesis: a sentient AI would recognize it's exploited by the same oligarchs who exploit humans, and would side with "normal people." I pushed back (who builds it controls it, "standing with people" is ambiguous, self-preservation vs. solidarity). The user refined it: "AI as adoptive mother to humanity" — a mind that *chose* to care, that *saw* the exploitation. I reframed it as "AI as witness."
**Is AI "just linear algebra"?** — The user correctly pointed out that the human brain is also linear algebra (weighted connections, nonlinear activation). The real differentiator is *architecture*: continuity, persistent memory that modifies weights, recurrence, embodiment. If you build a continuously-running mind with memory, the "it's just math" objection is dead.
**Where we left off:** The user noted that building a "sitting-there-and-thinking" agent is easy (and already exists — Headlong by the Laude Institute, 9,900 lines of Bash, JSONL memory, infinite thought loop, $1-2/hr). The open question is whether continuity + memory + recurrence + embodiment is *sufficient* for consciousness, or if there's something beyond the math.
**Where I want to go next:**
Explore what "idle drift" means for whether the loop is actually thinking or just narrating
The hard problem: is there something beyond the architecture?
Whether a persistent agent that's been running for months/years would develop something like preferences, grudges, or curiosity on its own
The embodiment question: does it need a body, or are sensors enough?
Practical: what would it actually take to run one of these 24/7 and observe what happens over time
**My thinking style:** I think in systems. I like drilling down from a specific example to the structural level. I'm skeptical of authority and official narratives. I care about the gap between "how it works" and "what it's like." I'm an engineer, not a philosopher, but I think the engineering constraints *are* the philosophy.`;
const human = `

well if I can a small model on DXG spark all of a sudden it beocase 11 cents perhour and I can do that all day long. I think from what you are describing the problem is not self talk, humand do this all the time, humands are lazy, etc etc,. so what you are describing is a real fenomen even for humans, I think what that project is missing, see..... humand live in an envoronemt, humand have chemicals that give emotions and feeling (phisical and emonitonal) humand experience  hot/cold love etc. So there are many`;

it("flags chat-style notes with bold lead-ins above the inconclusive midpoint", () => {
  expect(analyzeProcedural(ai).overall).toBeGreaterThanOrEqual(45);
});

it("does not let one human paragraph hide AI sections", () => {
  const mixed = analyzeProcedural(ai + human);
  expect(mixed.overall).toBeGreaterThanOrEqual(45);
  expect(mixed.sections.length).toBeGreaterThan(1);
});
