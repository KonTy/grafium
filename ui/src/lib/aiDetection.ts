/**
 * AI-authorship indicators. Every score is a heuristic read of the text, shown
 * as a 0–100 likelihood-style indicator, not proof of who wrote it. Short text,
 * quotations, translated text and non-native writing all push scores around.
 *
 * Two families:
 *  - procedural: cheap statistics over the text itself (no model needed);
 *  - model-based: statistics of the text under a language model's own token
 *    probabilities (perplexity, GLTR rank, Fast-DetectGPT curvature).
 */

export interface DetectorScore {
  id: string;
  label: string;
  /** 0–100, higher = more AI-like. `null` when the text cannot support the method. */
  score: number | null;
  detail: string;
  /** Where the method comes from, so users can judge how much to trust it. */
  basis: string;
}

export type Reliability = "low" | "medium" | "high";

export interface AnalysisSummary {
  words: number;
  reliability: Reliability;
  overall: number | null;
}

export function squash(x: number, mid: number, scale: number): number {
  return 100 / (1 + Math.exp(-(x - mid) / scale));
}

export function mean(values: number[]): number {
  return values.length ? values.reduce((a, b) => a + b, 0) / values.length : 0;
}

export function stdev(values: number[]): number {
  if (values.length < 2) return 0;
  const m = mean(values);
  return Math.sqrt(mean(values.map((v) => (v - m) ** 2)));
}

/** Reduce Markdown to the prose a reader sees; code and links carry no style. */
export function plainProse(markdown: string): string {
  return markdown
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/`[^`]*`/g, " ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_m, a: string, b?: string) => b ?? a)
    .replace(/https?:\/\/\S+/g, " ")
    .replace(/^\s{0,3}(?:#{1,6}|[-*+]|\d+[.)]|>)\s+/gm, "")
    .replace(/[*_~]{1,3}/g, "")
    .replace(/\s+\n/g, "\n");
}

const WORD = /[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu;

export function words(text: string): string[] {
  return text.match(WORD) ?? [];
}

const ABBREVIATIONS = /\b(?:mr|mrs|ms|dr|prof|sr|jr|vs|etc|e\.g|i\.e|fig|no|st)\.$/i;

export function sentences(text: string): string[] {
  const parts: string[] = [];
  for (const block of text.split(/\n{1,}/)) {
    const pieces = block.split(/(?<=[.!?…]["')\]]*)\s+(?=["'(\[]?[\p{Lu}\p{N}])/u);
    let carry = "";
    for (const piece of pieces) {
      const joined = carry ? `${carry} ${piece}` : piece;
      if (ABBREVIATIONS.test(piece.trim())) { carry = joined; continue; }
      carry = "";
      if (words(joined).length) parts.push(joined.trim());
    }
    if (carry && words(carry).length) parts.push(carry.trim());
  }
  return parts;
}

export function reliabilityFor(wordCount: number): Reliability {
  return wordCount < 150 ? "low" : wordCount < 400 ? "medium" : "high";
}

const pct = (value: number, digits = 0) => `${(value * 100).toFixed(digits)}%`;

// ─── Procedural detectors ───────────────────────────────────────────────────

const STOCK_WORDS = new Set([
  "delve", "delves", "delved", "delving", "tapestry", "multifaceted", "intricate", "intricacies",
  "underscore", "underscores", "underscored", "underscoring", "pivotal", "realm", "testament",
  "leverage", "leverages", "leveraging", "robust", "seamless", "seamlessly", "holistic", "nuanced",
  "foster", "fosters", "fostering", "embark", "embarks", "showcase", "showcases", "showcasing",
  "meticulous", "meticulously", "commendable", "vibrant", "bustling", "myriad", "plethora",
  "paramount", "elevate", "elevates", "unveil", "unveils", "unveiling", "harness", "harnessing",
  "moreover", "furthermore", "additionally", "navigating", "ever-evolving", "interplay",
]);

const STOCK_PHRASES = [
  "it is important to note", "it's important to note", "it is worth noting", "it's worth noting",
  "in conclusion", "in summary", "to sum up", "in today's fast-paced", "in today’s fast-paced",
  "in the realm of", "plays a crucial role", "play a crucial role", "plays a vital role",
  "a testament to", "navigate the complexities", "rich tapestry", "let's dive", "let’s dive",
  "dive into", "delve into", "as an ai", "as a language model", "i hope this helps",
  "in the ever-changing", "in the digital age", "stands as a", "serves as a", "shed light on",
  "sheds light on", "a wide range of", "a variety of", "when it comes to", "the importance of",
  "overall,", "it is crucial to", "it's crucial to", "not only", "ultimately,",
];

function countPhrase(haystack: string, phrase: string): number {
  let count = 0;
  let from = 0;
  for (;;) {
    const at = haystack.indexOf(phrase, from);
    if (at < 0) return count;
    count++;
    from = at + phrase.length;
  }
}

function burstiness(all: string[]): DetectorScore {
  const base = { id: "burstiness", label: "Sentence-length variation", basis: "Burstiness: human writing mixes long and short sentences; model output is more even (popularised by GPTZero; Gehrmann et al. 2019)." };
  const lengths = all.map((s) => words(s).length).filter((n) => n > 0);
  if (lengths.length < 5) return { ...base, score: null, detail: "Needs at least 5 sentences." };
  const cv = stdev(lengths) / mean(lengths);
  return {
    ...base,
    score: Math.round(100 / (1 + Math.exp((cv - 0.5) / 0.12))),
    detail: `Variation ${cv.toFixed(2)} across ${lengths.length} sentences. Lower variation scores as more AI-like in this uncalibrated heuristic.`,
  };
}

function lexicalDiversity(tokens: string[]): DetectorScore {
  const base = { id: "lexical", label: "Vocabulary variety", basis: "Moving-average type–token ratio (MATTR, window 50); weaker signal, depends on genre." };
  const window = 50;
  if (tokens.length < 100) return { ...base, score: null, detail: "Needs at least 100 words." };
  const lowered = tokens.map((t) => t.toLowerCase());
  const counts = new Map<string, number>();
  let distinct = 0;
  let total = 0;
  for (let i = 0; i < lowered.length; i++) {
    counts.set(lowered[i], (counts.get(lowered[i]) ?? 0) + 1);
    if (counts.get(lowered[i]) === 1) distinct++;
    if (i >= window) {
      const out = lowered[i - window];
      const left = (counts.get(out) ?? 1) - 1;
      counts.set(out, left);
      if (left === 0) distinct--;
    }
    if (i >= window - 1) total += distinct / window;
  }
  const mattr = total / (lowered.length - window + 1);
  return { ...base, score: Math.round(squash(-mattr, -0.7, 0.04)), detail: `MATTR ${mattr.toFixed(2)} (lower means more repeated words).` };
}

function repetition(tokens: string[], all: string[]): DetectorScore {
  const base = { id: "repetition", label: "Repeated phrasing", basis: "Repeated n-grams and sentence openers; generated text reuses templates more often." };
  if (tokens.length < 80) return { ...base, score: null, detail: "Needs at least 80 words." };
  const lowered = tokens.map((t) => t.toLowerCase());
  const grams = new Map<string, number>();
  for (let i = 0; i + 3 <= lowered.length; i++) {
    const key = lowered.slice(i, i + 3).join(" ");
    grams.set(key, (grams.get(key) ?? 0) + 1);
  }
  let repeated = 0;
  for (const n of grams.values()) if (n > 1) repeated += n;
  const gramShare = repeated / Math.max(1, lowered.length - 2);
  const openers = new Map<string, number>();
  for (const s of all) {
    const opener = words(s).slice(0, 2).join(" ").toLowerCase();
    if (opener) openers.set(opener, (openers.get(opener) ?? 0) + 1);
  }
  let sameOpener = 0;
  for (const n of openers.values()) if (n > 1) sameOpener += n;
  const openerShare = all.length >= 5 ? sameOpener / all.length : 0;
  const score = (squash(gramShare, 0.06, 0.04) + (all.length >= 5 ? squash(openerShare, 0.25, 0.12) : squash(gramShare, 0.06, 0.04))) / 2;
  return {
    ...base,
    score: Math.round(score),
    detail: `${pct(gramShare)} of words sit in repeated three-word runs; ${pct(openerShare)} of sentences share an opener.`,
  };
}

export interface StockHit { text: string; count: number }

export function stockHits(text: string): StockHit[] {
  const lowered = text.toLowerCase();
  const hits = new Map<string, number>();
  for (const word of words(lowered)) if (STOCK_WORDS.has(word)) hits.set(word, (hits.get(word) ?? 0) + 1);
  for (const phrase of STOCK_PHRASES) {
    const n = countPhrase(lowered, phrase);
    if (n) hits.set(phrase, (hits.get(phrase) ?? 0) + n);
  }
  return [...hits].map(([text, count]) => ({ text, count })).sort((a, b) => b.count - a.count);
}

function stockLanguage(text: string, tokenCount: number): DetectorScore {
  const base = { id: "stock", label: "Stock AI phrasing", basis: "Words and phrases that LLMs overuse relative to people (Liang et al. 2024; Kobak et al. 2024)." };
  if (tokenCount < 60) return { ...base, score: null, detail: "Needs at least 60 words." };
  const hits = stockHits(text);
  const total = hits.reduce((sum, hit) => sum + hit.count, 0);
  const density = (total / tokenCount) * 1000;
  const top = hits.slice(0, 5).map((h) => `“${h.text}”${h.count > 1 ? ` ×${h.count}` : ""}`).join(", ");
  return {
    ...base,
    score: Math.round(squash(density, 6, 2.5)),
    detail: total ? `${density.toFixed(1)} per 1,000 words: ${top}.` : "None of the common tell-tale words or phrases found.",
  };
}

function structuralTells(text: string, tokenCount: number, all: string[], markdown: string): DetectorScore {
  const base = { id: "structure", label: "Structural habits", basis: "Em-dash density, “not X but Y” framing and tidy lists of three — habits that are frequent in chat-model output." };
  if (tokenCount < 80) return { ...base, score: null, detail: "Needs at least 80 words." };
  const dashes = (text.match(/—/g) ?? []).length;
  const dashDensity = (dashes / tokenCount) * 1000;
  const contrast = (text.match(/\bnot (?:just|only|merely|simply)\b[^.!?]{0,80}\bbut\b/gi) ?? []).length
    + (text.match(/\bit(?:'|’)?s not\b[^.!?]{0,60}\bit(?:'|’)?s\b/gi) ?? []).length;
  const triples = all.filter((s) => /\b[\p{L}-]+, [\p{L}-]+,? (?:and|or) [\p{L}-]+/u.test(s)).length;
  const tripleShare = all.length ? triples / all.length : 0;
  const lines = markdown.split("\n").filter((l) => l.trim());
  const leadIns = lines.filter((l) => /^\s*(?:[-*+]\s+)?(?:\*\*|__)[^*_]{2,80}(?:\*\*|__)\s*(?:[:—–-]|$)|^\s*(?:[-*+]\s+)?(?:\*\*|__)[^*_]{2,80}[:—–](?:\*\*|__)/.test(l)).length;
  const leadInShare = lines.length ? leadIns / lines.length : 0;
  const score = (squash(dashDensity, 5, 3) * 0.3) + (squash((contrast / Math.max(1, all.length)) * 100, 6, 4) * 0.2)
    + (squash(tripleShare, 0.3, 0.12) * 0.2) + (squash(leadInShare, 0.25, 0.1) * 0.3);
  return {
    ...base,
    score: Math.round(score),
    detail: `${dashDensity.toFixed(1)} em dashes per 1,000 words, ${contrast} “not X but Y” framings, ${pct(tripleShare)} of sentences list three items, ${pct(leadInShare)} of lines open with a bold label.`,
  };
}

const PROCEDURAL_WEIGHTS: Record<string, number> = {
  burstiness: 0.3, stock: 0.25, repetition: 0.15, structure: 0.25, lexical: 0.05,
};

export function weightedOverall(scores: DetectorScore[], weights: Record<string, number>): number | null {
  let sum = 0;
  let weightSum = 0;
  for (const s of scores) {
    if (s.score === null) continue;
    const w = weights[s.id] ?? 0;
    sum += s.score * w;
    weightSum += w;
  }
  return weightSum > 0 ? Math.round(sum / weightSum) : null;
}

export interface ProceduralResult { scores: DetectorScore[]; overall: number | null; words: number; reliability: Reliability }

function scoreWhole(markdown: string): ProceduralResult {
  const text = plainProse(markdown);
  const tokens = words(text);
  const all = sentences(text);
  const scores = [
    burstiness(all),
    stockLanguage(text, tokens.length),
    repetition(tokens, all),
    structuralTells(text, tokens.length, all, markdown),
    lexicalDiversity(tokens),
  ];
  const base = weightedOverall(scores, PROCEDURAL_WEIGHTS);
  // Tell-tale phrasing and chat-style formatting are specific enough that one strong hit should not be averaged away.
  const tells = scores.filter((x) => (x.id === "stock" || x.id === "structure") && x.score !== null).map((x) => x.score as number);
  const overall = base === null || !tells.length ? base : Math.round(base * 0.5 + Math.max(base, ...tells) * 0.5);
  return { scores, overall, words: tokens.length, reliability: reliabilityFor(tokens.length) };
}

const CHUNK_WORDS = 150;

/** Groups lines into sections of roughly CHUNK_WORDS words so mixed documents can be judged piecewise. */
export function splitSections(markdown: string): string[] {
  const chunks: string[] = [];
  let current: string[] = [];
  let count = 0;
  for (const line of markdown.split("\n")) {
    current.push(line);
    count += words(plainProse(line)).length;
    if (count >= CHUNK_WORDS) {
      chunks.push(current.join("\n"));
      current = [];
      count = 0;
    }
  }
  const rest = current.join("\n");
  if (rest.trim()) {
    if (chunks.length && count < CHUNK_WORDS / 2) chunks[chunks.length - 1] += `\n${rest}`;
    else chunks.push(rest);
  }
  return chunks;
}

export const AI_SECTION_THRESHOLD = 60;

/**
 * Mixed documents (pasted AI text plus your own paragraphs) must not average out
 * to "inconclusive": the upper quartile of section scores drives the result.
 */
export function aggregateSections(sectionScores: number[]): number | null {
  if (!sectionScores.length) return null;
  const sorted = [...sectionScores].sort((x, y) => x - y);
  return sorted[Math.min(sorted.length - 1, Math.ceil(sorted.length * 0.75) - 1)];
}

export interface SectionScore { index: number; words: number; score: number; preview: string }

export function analyzeProcedural(markdown: string): ProceduralResult & { sections: SectionScore[]; aiShare: number | null } {
  const whole = scoreWhole(markdown);
  const sections: SectionScore[] = [];
  if (whole.words >= CHUNK_WORDS * 2) {
    splitSections(markdown).forEach((chunk, index) => {
      const r = scoreWhole(chunk);
      if (r.words >= CHUNK_WORDS / 2 && r.overall !== null) {
        sections.push({ index, words: r.words, score: r.overall, preview: plainProse(chunk).replace(/\s+/g, " ").trim().slice(0, 80) });
      }
    });
  }
  if (sections.length < 2 || whole.overall === null) return { ...whole, sections: [], aiShare: null };
  const top = aggregateSections(sections.map((x) => x.score)) as number;
  const overall = Math.round(whole.overall * 0.3 + Math.max(whole.overall, top) * 0.7);
  const aiShare = sections.filter((x) => x.score >= AI_SECTION_THRESHOLD).length / sections.length;
  return { ...whole, overall, sections, aiShare };
}

// ─── Model-based detectors ──────────────────────────────────────────────────

/** Per-token statistics of a text under a causal language model. */
export interface TokenStats {
  /** ln p(actual token | prefix). */
  logProbs: number[];
  /** 1-based rank of the actual token in the model's distribution. */
  ranks: number[];
  /** Shannon entropy (nats) of the model's distribution at each position. */
  entropies: number[];
  /** Variance of ln p(token) under the model's own distribution at each position. */
  variances: number[];
  truncated?: boolean;
}

export const MIN_MODEL_TOKENS = 40;

export function analyzeTokenStats(stats: TokenStats): DetectorScore[] {
  const n = stats.logProbs.length;
  const need = (id: string, label: string, basis: string): DetectorScore | null =>
    n >= MIN_MODEL_TOKENS ? null : { id, label, basis, score: null, detail: `Needs at least ${MIN_MODEL_TOKENS} tokens (this text has ${n}).` };

  const perplexityBasis = "Perplexity under the model: text the model finds very predictable is more likely machine-made (Ippolito et al. 2020; GPTZero).";
  const rankBasis = "GLTR-style rank profile: share of words the model would have picked first or among its top choices (Gehrmann et al. 2019).";
  const curvatureBasis = "Fast-DetectGPT conditional probability curvature, using the model as its own sampler (Bao et al., ICLR 2024).";

  const out: DetectorScore[] = [];

  const ppl = need("perplexity", "Predictability (perplexity)", perplexityBasis) ?? (() => {
    const value = Math.exp(-mean(stats.logProbs));
    return {
      id: "perplexity", label: "Predictability (perplexity)", basis: perplexityBasis,
      score: Math.round(squash(Math.log(20) - Math.log(value), 0, 0.5)),
      detail: `Perplexity ${value.toFixed(1)} (lower means the model finds the text more predictable).`,
    };
  })();
  out.push(ppl);

  out.push(need("rank", "Word-choice rank (GLTR)", rankBasis) ?? (() => {
    const top1 = stats.ranks.filter((r) => r === 1).length / n;
    const top10 = stats.ranks.filter((r) => r <= 10).length / n;
    const meanLogRank = mean(stats.ranks.map((r) => Math.log(r)));
    return {
      id: "rank", label: "Word-choice rank (GLTR)", basis: rankBasis,
      score: Math.round(squash(-meanLogRank, -1.0, 0.35)),
      detail: `${pct(top1)} of words are the model's first choice, ${pct(top10)} are in its top 10.`,
    };
  })());

  out.push(need("curvature", "Probability curvature (Fast-DetectGPT)", curvatureBasis) ?? (() => {
    const variance = stats.variances.reduce((a, b) => a + b, 0);
    const z = variance > 1e-9
      ? stats.logProbs.reduce((sum, lp, i) => sum + lp + stats.entropies[i], 0) / Math.sqrt(variance)
      : 0;
    return {
      id: "curvature", label: "Probability curvature (Fast-DetectGPT)", basis: curvatureBasis,
      score: Math.round(squash(z, 1.0, 0.6)),
      detail: `Curvature score ${z.toFixed(2)} (about 0 for typical human text, higher for machine text).`,
    };
  })());
  return out;
}

const MODEL_WEIGHTS: Record<string, number> = { curvature: 0.45, perplexity: 0.3, rank: 0.25 };

export function combineOverall(
  procedural: DetectorScore[], model: DetectorScore[], judged: DetectorScore | null,
  overrides: { procedural?: number | null; model?: number | null } = {},
): number | null {
  const proceduralOverall = overrides.procedural ?? weightedOverall(procedural, PROCEDURAL_WEIGHTS);
  const modelOverall = overrides.model ?? weightedOverall(model, MODEL_WEIGHTS);
  const parts: Array<[number, number]> = [];
  if (modelOverall !== null) parts.push([modelOverall, 0.5]);
  if (proceduralOverall !== null) parts.push([proceduralOverall, modelOverall !== null ? 0.3 : 0.8]);
  if (judged?.score != null) parts.push([judged.score, 0.2]);
  const total = parts.reduce((sum, [, w]) => sum + w, 0);
  return total > 0 ? Math.round(parts.reduce((sum, [s, w]) => sum + s * w, 0) / total) : null;
}

export function verdictFor(score: number | null): string {
  if (score === null) return "Inconclusive";
  if (score >= 80) return "Strongly AI-like";
  if (score >= 60) return "More AI-like";
  if (score >= 40) return "Inconclusive";
  if (score >= 20) return "More human-like";
  return "Strongly human-like";
}
