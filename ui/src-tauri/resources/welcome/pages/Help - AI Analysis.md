# Help - AI Analysis

Open the right panel (**Ctrl+Shift+B** / **Cmd+Shift+B**) and choose the **Analysis** tab. It estimates how closely text resembles typical AI output and scans it for hidden marks.

## Running an analysis

- **Selected text** - select text in the editor, then press the button. The selection is kept while you click.
- **Today** - the whole of today's journal entry.
- **Page** - the page you are viewing.

Code blocks, queries, links and media are skipped.

## Scores

Each score runs from 0% (human-like) to 100% (AI-like). **Procedural + AI shows two independent estimates, never a blended score.** These percentages are uncalibrated AI-likeness estimates, not measured probabilities of AI authorship. Human writing can score high, and edited AI writing can score low. Under about 150 words the procedural result is marked low reliability. Do not use either score alone to justify grading penalties or disciplinary decisions.

Longer text is also scored procedurally in sections of about 150 words. The procedural figure follows the more AI-like sections. The section threshold is a heuristic, not a measured proportion of AI authorship.

Choose how to analyze with the **Method** menu:

- **Procedural** - runs on your device with no model: sentence-length variation (burstiness), vocabulary variety, repetition, stock AI phrasing and structural habits.
- **Procedural + AI** - asks the local or server LLM chosen in **Model** to read the original selected text, page or day. It does not receive the procedural score and does not substitute token probabilities for its assessment. The same model menu appears in Writing assistance. A server receives the selected text; procedural analysis and character scanning stay on-device.

The LLM explanation includes exact excerpts, observations and alternative human explanations. Grafium drops findings with invented or missing quotes and reports that omission. The explanation is still a fallible model opinion, not verified evidence of origin. Short or ambiguous text may be **inconclusive**. Long text is sampled within context limits; word/sample counts state the coverage, and unread sections are not assessed. **Cancel analysis** cancels only this writing operation. If the LLM fails, its estimate stays unavailable while the procedural result remains visible.

## Assessment prompt

Open **Settings > AI > AI writing assessment prompt**, edit, then **Save Configuration**. **Reset to default** restores Grafium's original rubric in the form; save to apply the reset. This prompt serves Analysis and Writing assistance, not procedural detectors or Chat. The backend always appends the response schema, exact-quote requirements and watermark limitations.

The default is an original research-informed prompt, not a copied or validated "best detector" prompt. It weighs counterevidence and permits inconclusive results. Relevant research: [Ji et al., LLM detection and explanation limitations](https://arxiv.org/abs/2502.12743), [Liang et al., bias against non-native English writers](https://arxiv.org/abs/2304.02819), and [Sadasivan et al., detection limitations](https://arxiv.org/abs/2303.11156). Clear grammar, academic style, disability-related differences and non-native phrasing are not proof of AI use.

## Watermarks

Grafium looks for: hidden zero-width and tag characters, messages encoded in them, look-alike letters mixed into words, unusual spaces, and chatbot residue such as citation markers or `utm_source=chatgpt.com` links.

**Statistical watermark: not verified.** Statistical watermarks cannot be detected by this character scan; they require a matching supported verifier/configuration and a key where applicable. No statistical verifier runs here, and the LLM cannot establish presence or absence by reading style. See [Kirchenbauer et al., A Watermark for Large Language Models](https://arxiv.org/abs/2301.10226).

The **Text artifacts** scan reports actual character/citation matches, not a verified watermark or proof of AI authorship. Such marks can come from legitimate typography, pasted sources or deliberately copied markers. "None found" does not mean unmarked. A narrow no-break space also appears in ordinary typography.

Grafium only detects. It does not rewrite text to evade detectors or strip marks.
