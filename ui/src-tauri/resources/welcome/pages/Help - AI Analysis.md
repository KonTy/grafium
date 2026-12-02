# Help - AI Analysis

Open the right panel (**Ctrl+Shift+B** / **Cmd+Shift+B**) and choose the **Analysis** tab. It estimates how closely text resembles typical AI output and scans it for hidden marks.

## Running an analysis

- **Selected text** - select text in the editor, then press the button. The selection is kept while you click.
- **Today** - the whole of today's journal entry.
- **Page** - the page you are viewing.

Code blocks, queries, links and media are skipped.

## Scores

Each score runs from 0% (human-like) to 100% (AI-like). The large figure combines the methods available. These are estimates, **not proof**: human writing can score high, and AI text that has been edited can score low. Under about 150 words the result is marked low reliability.

Longer text is also scored in sections of about 150 words. The large figure follows the more AI-like sections, and a "Sections that look AI-written" list shows each section, so one human paragraph pasted into AI text does not hide the rest.

Choose how to analyze with the **Method** menu:

- **Procedural** - runs on your device with no model: sentence-length variation (burstiness), vocabulary variety, repetition, stock AI phrasing and structural habits.
- **Procedural + AI** - also scores the text with a model you choose in the **Model** menu, and shows the two scores side by side. The menu lists model files on this computer and the models your connected server offers; the same menu appears in the writing assistant. A model on this computer adds perplexity, GLTR token ranks and a Fast-DetectGPT-style curvature score from its token probabilities. A server model cannot expose those, so it gives its own opinion of a page or day instead; the text is sent to that server. Models are poor at recognising their own writing, so treat that opinion as one weak signal.

## Watermarks

Grafium looks for: hidden zero-width and tag characters, messages encoded in them, look-alike letters mixed into words, unusual spaces, and chatbot residue such as citation markers or `utm_source=chatgpt.com` links.

Statistical watermarks (for example Google's SynthID-Text) cannot be detected without the vendor's secret key. No public detector exists for Claude or OpenAI text. "None found" therefore does not mean text is unmarked. A narrow no-break space is only reported as possible, because it also appears in ordinary typography.

Grafium only detects. It does not rewrite text to evade detectors or strip marks.
