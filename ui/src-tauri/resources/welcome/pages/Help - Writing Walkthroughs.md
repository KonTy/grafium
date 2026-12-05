# Writing walkthroughs: a paper and a LitRPG novel

Two complete, step-by-step examples for **Library > My books**. Read
[[Help - Writing Books]] first for what each tab means. Everything the AI says is
a suggestion: you write the words, and you decide what stays.

**The loop for any book:** plan (Plot) -> collect facts (Codex) -> write
(Manuscript) -> ask for ideas and checks (Brainstorm) -> watch change over time
(Arcs) -> revise -> export. You can jump between steps at any time.

---

## Example 1: a scientific paper

Goal: a paper on whether a probiotic strain reduces *E. coli* growth in a lab model.

### Start
1. **Library > My books > New book.** Title: `Probiotic inhibition of E coli`.
   Style **Scientific paper (IMRaD)**, field **Microbiology**, category `paper`.
   Titles cannot contain `/ \ [ ] # | : * ? " < >`.
2. Under **Style**, add a voice such as `Concise, passive voice, past tense for methods.`
3. Open **Plot**. Replace the starter text with your one-sentence claim, your
   hypothesis and your main result (even if only expected). This is what the AI
   reads first, so keep it short and true.

### Collect your evidence (Codex)
4. In **Codex**, add one entry each for: the strain, the pathogen, the assay,
   key equipment, and each dataset (`Dataset - Plate counts`). Write sizes,
   units, dates and protocol versions. Add a `Term - CFU` style entry for every
   abbreviation you use.
5. Put what you read in **Notes**: one page per paper, with the link, the
   finding and a quote. Use `[[Paper - Smith 2021]]` links from the manuscript.

### Find the literature (Brainstorm)
6. Open **Brainstorm**. Pick the section *Introduction*. Under **Research**,
   click **Find the key papers on {{topic}}** and type your topic
   (`Lactobacillus inhibition of E. coli`). The chat switches to web mode and lists
   papers it actually found, for example from PubMed and NIH.
7. **Open every link yourself.** Copy real ones into Notes. Never cite a paper
   you have not opened.
8. Click **Find evidence against my claim** to learn the strongest objections
   before a reviewer does.

### Write the sections (Manuscript)
9. The outline already has Abstract, Introduction, Methods, Results, Discussion,
   References. Add scenes (sections) under each if you want finer parts, for
   example `Methods > Culture conditions`.
10. Write **Methods** first (you know it best), then **Results**, then
    **Introduction**, then **Discussion**. Write the **Abstract** last.
11. After each section, set it as the Brainstorm focus and use:
    - **Tighten the prose** for clarity and length.
    - **Find gaps in the methods** for missing controls and details.
    - **Strengthen the argument** where a claim goes further than the data.
12. Ask **Fact-check this section**, then verify each flagged claim yourself.

### Watch the argument (Arcs)
13. In **Arcs**, create one per claim: `Claim 1 - the strain inhibits growth`.
    List where the claim is first made, where evidence arrives, and where it is
    qualified. Run **Are my arcs progressing?** to see claims with no evidence.

### Finish
14. Click **Draft an abstract** and rewrite it in your own words.
15. Run **Continuity check** (terms, numbers and units consistent across sections).
16. Set the status to *revising*, then *complete*. In **Export**, save Markdown
    for co-authors or EPUB / PDF for reading. Hand the final text to your journal
    template.

---

## Example 2: a LitRPG novel

Goal: a novel where a burned-out courier is pulled into a game world whose rules
(levels, skills, stats) are real. LitRPG lives or dies on rule consistency, so
the Codex does the heavy lifting.

### Start
1. **New book.** Title `Level Zero Courier`. Style **Fantasy / sci-fi**,
   category `novel`. Voice: `First person, wry, short punchy paragraphs, stats shown in [brackets].`
2. **Plot.** Write: the premise; the three-act outline (hook and arrival,
   grinding and betrayal, final boss and cost); the ending you are aiming for;
   and the **core rule** (`Dying costs a level; no respawn at level 1`).

### Build the world (Codex)
3. Add entries by type:
   - **Character**: `Kade` (hero), the party, the villain. Goals, flaws, secrets,
     how each speaks.
   - **Item / lore**: the **System** page with every rule: stat formulas, XP
     curve, skill tiers, death penalty, class list. Update it every time you
     invent a rule.
   - **Place**: each zone with its level range.
   - **Subplot**: `Guild betrayal`, `Who built the System?`.
4. Add a stat tracker in Notes: `Kade - Level, HP, key skills` by chapter, so
   numbers never drift.

### Brainstorm the story
5. In **Brainstorm** with focus *Plot*, click **How do I finish the plot?**.
   Pick ideas that serve the ending you chose; discard the rest.
6. Click **What happens next?** with a chapter as focus whenever you are stuck.
7. Use **Research background on {{topic}}** for real-world detail
   (`parkour`, `courier logistics`, `MMO guild politics`).
8. Save the good ideas into Plot or a Codex entry right away. The chat is not
   your notebook.

### Write chapters (Manuscript)
9. Add **Chapter 1**, then scenes under it (`Scene - Delivery gone wrong`).
   A chapter of 2 to 4 scenes works well. Each scene: goal, obstacle, outcome.
10. Write the scene, then link characters and rules you used:
    `[[Kade]]`, `[[System]]`. Links make the graph show who appears where.
11. After each chapter: **Summarise this chapter**, and paste the summary at
    the top of the chapter page. The summaries make later continuity checks sharp.

### Character development and arcs (Arcs)
12. Create an arc for the hero and one per major character:
    - **Start**: `Kade avoids commitment; trusts only numbers.`
    - **Turning points**: a line each, with chapter links.
    - **End**: `Kade risks a level to save the party.`
13. Every few chapters, click **Are my arcs progressing?** and
    **Check a character's voice** (focus a chapter with that character).
    Fix flat arcs and characters who all sound alike.
14. Make plot arcs too: `Guild betrayal` should plant clues in early chapters
    and pay off later. Add setups and payoffs to the arc so none is forgotten.

### Stay consistent
15. Run **Continuity check** at the end of every act. It compares chapters to
    the Codex, so a wrong stat or a dead character reappearing gets caught.
16. If the AI contradicts your Codex, the Codex wins. Fix the prompt context by
    fixing the entry.

### Finish
17. Draft all chapters first and do not edit while drafting. Then revise one
    pass per concern: plot, arcs, continuity, prose (**Tighten the prose**).
18. Set status to *complete*. **Export > Save as EPUB**, or **Add EPUB to Library**
    to read it back in the reader and listen to it with text-to-speech, which
    is a great final proofreading pass.

---

## Habits that help
- Write a little every day; use Plot as your "where was I" page.
- Keep the Codex current: the AI only knows what is written down.
- Add your own prompts on the book's **Prompts** page (`Label => text`).
- Plain Markdown is stored in your graph, so it syncs and searches like all notes.
