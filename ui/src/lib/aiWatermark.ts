/**
 * Detects hidden marks and provenance residue in text. This finds what is
 * actually present in the characters; it cannot reveal a statistical watermark.
 * Statistical text watermarks (green-list, SynthID-Text) are only checkable with
 * the vendor's secret key, and neither Anthropic nor OpenAI has published a
 * detector or key for theirs, so none can be tested here.
 */

export type WatermarkKind = "invisible" | "encoded" | "space" | "homoglyph" | "artifact";
export type WatermarkConfidence = "strong" | "possible";

export interface WatermarkFinding {
  id: string;
  kind: WatermarkKind;
  label: string;
  confidence: WatermarkConfidence;
  count: number;
  detail: string;
  /** Short visible excerpts around the first few hits. */
  examples: string[];
}

export interface WatermarkReport {
  verdict: "found" | "possible" | "none";
  findings: WatermarkFinding[];
  scannedChars: number;
}

interface CharRule { id: string; label: string; test: (cp: number) => boolean; confidence: WatermarkConfidence; note: string }

const inRange = (cp: number, lo: number, hi: number) => cp >= lo && cp <= hi;

const INVISIBLE_RULES: CharRule[] = [
  { id: "zero-width-space", label: "Zero-width space (U+200B)", test: (cp) => cp === 0x200b, confidence: "strong", note: "Invisible; not used in ordinary writing." },
  { id: "word-joiner", label: "Word joiner / invisible operators (U+2060–2064)", test: (cp) => inRange(cp, 0x2060, 0x2064), confidence: "strong", note: "Invisible formatting characters." },
  { id: "mongolian-vowel-separator", label: "Mongolian vowel separator (U+180E)", test: (cp) => cp === 0x180e, confidence: "strong", note: "Invisible; only meaningful in Mongolian." },
  { id: "soft-hyphen", label: "Soft hyphen (U+00AD)", test: (cp) => cp === 0x00ad, confidence: "possible", note: "Invisible; also appears in text pasted from PDFs and web pages." },
  { id: "bidi-control", label: "Bidirectional control (U+202A–202E, U+2066–2069)", test: (cp) => inRange(cp, 0x202a, 0x202e) || inRange(cp, 0x2066, 0x2069), confidence: "possible", note: "Invisible; legitimate only when mixing right-to-left scripts." },
  { id: "language-tag", label: "Language/tag characters (U+E0000–E007F)", test: (cp) => inRange(cp, 0xe0000, 0xe007f), confidence: "strong", note: "Invisible Unicode tag block, able to carry hidden ASCII." },
  { id: "interlinear", label: "Interlinear annotation / object marks (U+FFF9–FFFC)", test: (cp) => inRange(cp, 0xfff9, 0xfffc), confidence: "strong", note: "Invisible placeholder characters." },
];

const SPACE_RULES: CharRule[] = [
  { id: "narrow-nbsp", label: "Narrow no-break space (U+202F)", test: (cp) => cp === 0x202f, confidence: "possible", note: "Looks like a space. Reported in some ChatGPT output; OpenAI states it is not a watermark, but it is a useful hint." },
  { id: "thin-space", label: "Thin or hair space (U+2009, U+200A)", test: (cp) => cp === 0x2009 || cp === 0x200a, confidence: "possible", note: "Looks like a space; unusual in plain prose." },
  { id: "figure-space", label: "Figure/punctuation space (U+2007, U+2008)", test: (cp) => cp === 0x2007 || cp === 0x2008, confidence: "possible", note: "Looks like a space; unusual in plain prose." },
  { id: "ideographic-space", label: "Wide or en/em space (U+2000–2006, U+3000)", test: (cp) => inRange(cp, 0x2000, 0x2006) || cp === 0x3000, confidence: "possible", note: "Looks like a space; unusual outside typesetting or CJK text." },
];

const ARTIFACT_RULES: Array<{ id: string; label: string; pattern: RegExp; confidence: WatermarkConfidence; note: string }> = [
  { id: "utm-chatgpt", label: "Tracking link from ChatGPT", pattern: /[?&]utm_source=(?:chatgpt\.com|openai)\b/gi, confidence: "strong", note: "ChatGPT search appends this to links it cites." },
  { id: "oaicite", label: "OpenAI citation marker", pattern: /(?::?contentReference\[oaicite:\d+\]\{index=\d+\}|\[oaicite:\d+\]|oai_citation:\d+)/g, confidence: "strong", note: "Raw citation placeholder from ChatGPT." },
  { id: "chatgpt-private-use", label: "ChatGPT citation delimiters", pattern: /[\ue200-\ue202]|cite(?:turn\d+(?:search|view|news)\d+)+/g, confidence: "strong", note: "Private-use delimiters ChatGPT uses around citations." },
  { id: "source-marker", label: "Bracketed source marker (【…†source】)", pattern: /【[^】]{0,40}†[^】]{0,60}】/g, confidence: "strong", note: "Retrieval marker from ChatGPT with browsing or file search." },
  { id: "gemini-cite", label: "Gemini citation marker", pattern: /\[(?:cite_start|cite_end)\]|\[cite:\s*\d+(?:,\s*\d+)*\]/g, confidence: "strong", note: "Raw citation placeholder from Gemini." },
  { id: "claude-artifact", label: "Claude artifact or citation tag", pattern: /<\/?(?:antartifact|antThinking|antml:[a-z_]+|cite index="[^"]*")[^>]*>/gi, confidence: "strong", note: "Markup used by Claude's output format." },
  { id: "model-voice", label: "Chatbot boilerplate", pattern: /\b(?:as an ai (?:language )?model|i (?:do not|don't|cannot|can't) have (?:personal )?(?:opinions|feelings|access to real-time)|my knowledge cutoff|i hope this (?:helps|email finds you well)|certainly! here(?:'|’)?s|here(?:'|’)?s a (?:revised|rewritten|polished) version|regenerate response)\b/gi, confidence: "possible", note: "Phrases left behind when chatbot text is pasted unedited." },
];

const hex = (cp: number) => `U+${cp.toString(16).toUpperCase().padStart(4, "0")}`;

function excerpt(text: string, index: number, length = 1): string {
  const start = Math.max(0, index - 18);
  const end = Math.min(text.length, index + length + 18);
  const mark = (s: string) => s.replace(/[\u0000-\u001f\u007f-\u009f\u00ad\u061c\u180e\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff\ue000-\uf8ff]/g, "·")
    .replace(/[\u{e0000}-\u{e007f}]/gu, "·");
  return `${start > 0 ? "…" : ""}${mark(text.slice(start, index))}⟦${mark(text.slice(index, index + length)) || "·"}⟧${mark(text.slice(index + length, end))}${end < text.length ? "…" : ""}`
    .replace(/\s+/g, " ");
}

const EMOJI = /\p{Extended_Pictographic}|\p{Emoji_Modifier}|\u20e3/u;
const JOINING_SCRIPT = /[\p{Script=Arabic}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Sinhala}\p{Script=Khmer}\p{Script=Myanmar}]/u;

function isLegitimateJoiner(chars: string[], index: number): boolean {
  const before = chars[index - 1] ?? "";
  const after = chars[index + 1] ?? "";
  return (EMOJI.test(before) && EMOJI.test(after)) || (JOINING_SCRIPT.test(before) && JOINING_SCRIPT.test(after));
}

function bytesToAscii(bytes: number[]): string | null {
  if (bytes.length < 3) return null;
  const printable = bytes.filter((b) => b >= 0x20 && b < 0x7f).length;
  if (printable / bytes.length < 0.85) return null;
  return String.fromCharCode(...bytes);
}

function decodeTags(text: string): string[] {
  const found: string[] = [];
  for (const run of text.match(/[\u{e0020}-\u{e007e}]{3,}/gu) ?? []) {
    found.push([...run].map((c) => String.fromCharCode(c.codePointAt(0)! - 0xe0000)).join(""));
  }
  return found;
}

function decodeZeroWidthBinary(text: string): string[] {
  const found: string[] = [];
  for (const run of text.match(/[\u200b\u200c\u200d\u2060\ufeff]{16,}/g) ?? []) {
    const alphabet = [...new Set(run)];
    if (alphabet.length < 2) continue;
    for (const [zero, one] of [[alphabet[0], alphabet[1]], [alphabet[1], alphabet[0]]]) {
      const bits = [...run].filter((c) => c === zero || c === one).map((c) => (c === one ? "1" : "0")).join("");
      const bytes: number[] = [];
      for (let i = 0; i + 8 <= bits.length; i += 8) bytes.push(parseInt(bits.slice(i, i + 8), 2));
      const ascii = bytesToAscii(bytes);
      if (ascii) { found.push(ascii); break; }
    }
  }
  return found;
}

function decodeVariationSelectors(text: string): string[] {
  const found: string[] = [];
  for (const run of text.match(/[\u{e0100}-\u{e01ef}]{3,}/gu) ?? []) {
    const bytes = [...run].map((c) => c.codePointAt(0)! - 0xe0100 + 16);
    const ascii = bytesToAscii(bytes);
    if (ascii) found.push(ascii);
  }
  return found;
}

function mixedScriptWords(text: string): Array<{ word: string; index: number }> {
  const hits: Array<{ word: string; index: number }> = [];
  const wordPattern = /[\p{L}\p{M}]{2,}/gu;
  for (const match of text.matchAll(wordPattern)) {
    const word = match[0];
    const latin = /\p{Script=Latin}/u.test(word);
    const lookalike = /[\p{Script=Cyrillic}\p{Script=Greek}]/u.test(word);
    if (latin && lookalike) hits.push({ word, index: match.index ?? 0 });
  }
  return hits;
}

export function scanWatermarks(text: string): WatermarkReport {
  const findings: WatermarkFinding[] = [];
  const chars = [...text];
  const offsets: number[] = [];
  let at = 0;
  for (const c of chars) { offsets.push(at); at += c.length; }

  const hitsByRule = new Map<string, { rule: CharRule; positions: number[]; codes: Set<number> }>();
  const record = (rule: CharRule, charIndex: number, cp: number) => {
    const entry = hitsByRule.get(rule.id) ?? { rule, positions: [], codes: new Set<number>() };
    entry.positions.push(charIndex);
    entry.codes.add(cp);
    hitsByRule.set(rule.id, entry);
  };

  const joinerRule: CharRule = { id: "joiner", label: "Zero-width joiner / non-joiner (U+200C, U+200D)", test: (cp) => cp === 0x200c || cp === 0x200d, confidence: "strong", note: "Invisible; used legitimately only inside emoji sequences and some scripts." };
  const bomRule: CharRule = { id: "mid-bom", label: "Byte-order mark inside text (U+FEFF)", test: (cp) => cp === 0xfeff, confidence: "strong", note: "Invisible; only valid at the very start of a file." };
  const variationRule: CharRule = { id: "variation-supplement", label: "Variation selectors outside emoji (U+E0100–E01EF)", test: (cp) => inRange(cp, 0xe0100, 0xe01ef), confidence: "strong", note: "Invisible selectors that can carry hidden data." };
  const variationBasic: CharRule = { id: "variation-basic", label: "Variation selector on plain text (U+FE00–FE0F)", test: (cp) => inRange(cp, 0xfe00, 0xfe0f), confidence: "possible", note: "Normal after emoji; unusual after ordinary letters." };

  chars.forEach((ch, i) => {
    const cp = ch.codePointAt(0)!;
    if (cp === 0x200c || cp === 0x200d) {
      if (!isLegitimateJoiner(chars, i)) record(joinerRule, i, cp);
      return;
    }
    if (cp === 0xfeff) {
      if (i > 0) record(bomRule, i, cp);
      return;
    }
    if (inRange(cp, 0xe0100, 0xe01ef)) { record(variationRule, i, cp); return; }
    if (inRange(cp, 0xfe00, 0xfe0f)) {
      if (!EMOJI.test(chars[i - 1] ?? "") && !/[\u2190-\u2bff\u00a9\u00ae\u203c-\u3299]/u.test(chars[i - 1] ?? "")) record(variationBasic, i, cp);
      return;
    }
    for (const rule of [...INVISIBLE_RULES, ...SPACE_RULES]) {
      if (rule.test(cp)) { record(rule, i, cp); break; }
    }
  });

  for (const { rule, positions, codes } of hitsByRule.values()) {
    const space = SPACE_RULES.some((r) => r.id === rule.id);
    findings.push({
      id: rule.id,
      kind: space ? "space" : "invisible",
      label: rule.label,
      confidence: rule.confidence,
      count: positions.length,
      detail: `${rule.note} Found ${[...codes].map(hex).join(", ")}.`,
      examples: positions.slice(0, 3).map((p) => excerpt(text, offsets[p], chars[p].length)),
    });
  }

  const decoded = [
    ...decodeTags(text).map((payload) => ({ via: "Unicode tag characters", payload })),
    ...decodeZeroWidthBinary(text).map((payload) => ({ via: "zero-width binary", payload })),
    ...decodeVariationSelectors(text).map((payload) => ({ via: "variation selectors", payload })),
  ];
  if (decoded.length) {
    findings.push({
      id: "hidden-payload",
      kind: "encoded",
      label: "Hidden message decoded from invisible characters",
      confidence: "strong",
      count: decoded.length,
      detail: "Invisible characters spell out readable text.",
      examples: decoded.slice(0, 3).map((d) => `via ${d.via}: “${d.payload.slice(0, 80)}”`),
    });
  }

  const mixed = mixedScriptWords(text);
  if (mixed.length) {
    findings.push({
      id: "homoglyph",
      kind: "homoglyph",
      label: "Look-alike letters from other alphabets",
      confidence: "strong",
      count: mixed.length,
      detail: "Words mix Latin letters with Cyrillic or Greek ones that look identical, a way to tag text that survives copy and paste.",
      examples: mixed.slice(0, 3).map((m) => excerpt(text, m.index, m.word.length)),
    });
  }

  for (const rule of ARTIFACT_RULES) {
    const matches = [...text.matchAll(rule.pattern)];
    if (!matches.length) continue;
    findings.push({
      id: rule.id,
      kind: "artifact",
      label: rule.label,
      confidence: rule.confidence,
      count: matches.length,
      detail: rule.note,
      examples: matches.slice(0, 3).map((m) => excerpt(text, m.index ?? 0, m[0].length)),
    });
  }

  const verdict = findings.some((f) => f.confidence === "strong") ? "found" : findings.length ? "possible" : "none";
  return { verdict, findings, scannedChars: chars.length };
}
