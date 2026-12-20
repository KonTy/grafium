//! Reasoning-model ("thinking") output handling.
//!
//! Some local chat models — Qwen3, DeepSeek-R1 and other "reasoning" GGUFs —
//! emit an internal chain-of-thought wrapped in `<think>…</think>` before the
//! actual answer. A model can spend its *entire* output budget inside an unterminated
//! `<think>` and never produce an answer at all (observed with an 8B Qwen3
//! model: 400/400 tokens consumed reasoning, zero answer, on a plain "say
//! hello" prompt). This module converts that raw output into either a clean
//! answer or an explicit "the model only reasoned" signal, and provides a
//! streaming filter that separates transient, provider-exposed reasoning from
//! answer text. Reasoning must never enter saved answers or subsequent prompts.

const OPEN_TAG: &str = "<think>";
const CLOSE_TAG: &str = "</think>";

/// Shown to the user when a reasoning model exhausted its output budget
/// without ever emitting an answer outside its `<think>` block. Far more
/// useful than dumping raw chain-of-thought at them.
pub const REASONING_ONLY_MESSAGE: &str =
    "The model spent its entire output budget reasoning and never produced an answer. \
     Try a smaller or non-reasoning model, or raise the output token limit in Settings.";

/// Outcome of stripping `<think>` reasoning from a model's raw output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThinkStripResult {
    /// A usable answer, with all reasoning removed.
    Answer(String),
    /// The model produced only reasoning — an unterminated `<think>`, or a
    /// think block with nothing after it — so there is no answer to show.
    ReasoningOnly,
}

/// What the UI should do after a raw token piece is fed to [`ThinkStreamFilter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamStep {
    /// New answer text to append in the UI.
    Answer(String),
    /// The model is currently inside a `<think>` block — show "Thinking…".
    Thinking,
    /// Nothing user-visible changed (e.g. a partial tag is being buffered).
    Idle,
}

struct Scan {
    /// Text outside any `<think>` block (the answer so far), untrimmed.
    answer: String,
    /// Whether any `<think>` open tag was seen at all.
    saw_open: bool,
}

/// Some converted GGUFs emit a stray token ahead of the reasoning block — one
/// abliterated Qwen3 build reliably opens with the Chinese fragment "起来" —
/// which was shown to the user as the first words of the reply.
///
/// Only recognize that exact artifact immediately before reasoning. Script or
/// byte length alone cannot distinguish an artifact from a requested Chinese
/// answer, a proper name, or even opening punctuation.
fn strip_leading_stray(raw: &str) -> &str {
    if let Some(rest) = raw.trim_start().strip_prefix("起来") {
        if rest.trim_start().starts_with(OPEN_TAG) {
            return rest.trim_start();
        }
    }
    raw
}

fn possible_stray_preamble(raw: &str) -> bool {
    let raw = raw.trim_start();
    "起来".starts_with(raw)
        || raw.strip_prefix("起来").is_some_and(|rest| {
            let rest = rest.trim_start();
            rest.len() < OPEN_TAG.len() && OPEN_TAG.starts_with(rest)
        })
}

/// Single UTF-8-safe pass tracking multiple, nested and unterminated think blocks.
fn scan(raw: &str) -> Scan {
    let mut answer = String::new();
    let mut depth: usize = 0;
    let mut saw_open = false;
    let mut rest = strip_leading_stray(raw);

    loop {
        let next_open = rest.find(OPEN_TAG);
        let next_close = rest.find(CLOSE_TAG);

        let open_first = match (next_open, next_close) {
            (Some(o), Some(c)) => o < c,
            (Some(_), None) => true,
            (None, _) => false,
        };

        if let Some(o) = next_open.filter(|_| open_first) {
            if depth == 0 {
                answer.push_str(&rest[..o]);
            }
            depth += 1;
            saw_open = true;
            rest = &rest[o + OPEN_TAG.len()..];
        } else if let Some(c) = next_close {
            if depth == 0 {
                // Stray closing tag with no matching open: keep the text
                // before it, drop the tag itself.
                answer.push_str(&rest[..c]);
            }
            depth = depth.saturating_sub(1);
            rest = &rest[c + CLOSE_TAG.len()..];
        } else {
            if depth == 0 {
                answer.push_str(rest);
            }
            break;
        }
    }

    Scan { answer, saw_open }
}

/// Strip `<think>…</think>` reasoning from a *completed* model response.
///
/// Returns [`ThinkStripResult::ReasoningOnly`] when the model never produced
/// answer text (unterminated `<think>`, or a balanced block with nothing
/// after it) so the caller can surface [`REASONING_ONLY_MESSAGE`] instead of
/// raw chain-of-thought. A normal answer with no reasoning is returned
/// unchanged (only outer whitespace trimmed).
pub fn strip_think_blocks(raw: &str) -> ThinkStripResult {
    let scanned = scan(raw);
    let trimmed = scanned.answer.trim();
    if trimmed.is_empty() && scanned.saw_open {
        ThinkStripResult::ReasoningOnly
    } else {
        ThinkStripResult::Answer(trimmed.to_string())
    }
}

/// Longest suffix of `s` that is a proper (incomplete) prefix of a
/// `<think>`/`</think>` tag — text that must be withheld from the UI because
/// the next token might complete it into a tag we need to hide. Tags are
/// ASCII, so a byte-level `ends_with` lands on a UTF-8 boundary.
fn dangling_tag_prefix_len(s: &str) -> usize {
    let mut best = 0;
    for tag in [OPEN_TAG, CLOSE_TAG] {
        let max_k = (tag.len() - 1).min(s.len());
        for k in 1..=max_k {
            if s.as_bytes().ends_with(&tag.as_bytes()[..k]) {
                best = best.max(k);
            }
        }
    }
    best
}

/// Streaming `<think>` filter: answer text and optional display-only reasoning
/// are separate. Robust to tags split across token
/// boundaries (e.g. `<`, `think`, `>` arriving as three separate pieces).
///
/// Only an incomplete delimiter is retained between pieces; completed prefixes
/// are never rescanned while a long reasoning stream arrives.
#[derive(Debug, Default)]
pub struct ThinkStreamFilter {
    raw: String,
    /// Byte length of answer text already emitted via [`StreamStep::Answer`].
    emitted: usize,
    pending: String,
    started: bool,
    depth: usize,
    reasoning_delta: String,
}

impl ThinkStreamFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one raw token piece; returns what the UI should do about it.
    pub fn push(&mut self, piece: &str) -> StreamStep {
        self.raw.push_str(piece);
        self.pending.push_str(piece);
        self.reasoning_delta.clear();
        if !self.started {
            if possible_stray_preamble(&self.pending) {
                return StreamStep::Idle;
            }
            self.pending = strip_leading_stray(&self.pending).to_string();
            self.started = true;
        }
        let mut answer = String::new();
        let mut offset = 0;
        loop {
            let rest = &self.pending[offset..];
            let tag = match (rest.find(OPEN_TAG), rest.find(CLOSE_TAG)) {
                (Some(o), Some(c)) if o < c => Some((o, OPEN_TAG)),
                (_, Some(c)) => Some((c, CLOSE_TAG)),
                (Some(o), None) => Some((o, OPEN_TAG)),
                (None, None) => None,
            };
            let (end, delimiter) = match tag {
                Some((end, delimiter)) => (end, Some(delimiter)),
                None => (rest.len() - dangling_tag_prefix_len(rest), None),
            };
            if self.depth == 0 {
                answer.push_str(&rest[..end]);
            } else {
                self.reasoning_delta.push_str(&rest[..end]);
            }
            offset += end;
            match delimiter {
                Some(delimiter) => {
                    if delimiter == OPEN_TAG {
                        self.depth += 1;
                    } else {
                        self.depth = self.depth.saturating_sub(1);
                    }
                    offset += delimiter.len();
                }
                None => break,
            }
        }
        self.pending.drain(..offset);
        self.emitted += answer.len();
        if !answer.is_empty() {
            StreamStep::Answer(answer)
        } else if self.depth > 0 {
            StreamStep::Thinking
        } else {
            StreamStep::Idle
        }
    }

    /// Only the reasoning received by the latest push; never part of `finish`.
    pub fn take_reasoning(&mut self) -> String {
        std::mem::take(&mut self.reasoning_delta)
    }

    /// Finalize the stream: returns the clean answer, or
    /// [`ThinkStripResult::ReasoningOnly`] if the model never produced answer
    /// text.
    pub fn finish(&self) -> ThinkStripResult {
        strip_think_blocks(&self.raw)
    }

    /// Release text withheld as an ambiguous prefix once generation ends.
    pub(crate) fn remaining_answer(&self) -> String {
        scan(&self.raw).answer[self.emitted..].to_string()
    }
}

/// Displays filtered answer deltas as they arrive while guaranteeing that the
/// completed display equals the trimmed answer from [`ThinkStreamFilter::finish`]:
/// leading whitespace is skipped and trailing whitespace waits for more text.
#[derive(Debug, Default)]
pub(crate) struct VisibleAnswer {
    answer: String,
    shown: usize,
}

impl VisibleAnswer {
    /// Accepts a [`StreamStep::Answer`] delta and returns newly displayable text.
    pub(crate) fn push(&mut self, delta: &str) -> Option<String> {
        self.answer.push_str(delta);
        let visible = self.answer.trim();
        (visible.len() > self.shown).then(|| {
            let text = visible[self.shown..].to_string();
            self.shown = visible.len();
            text
        })
    }

    /// The remainder of the final answer, or `None` if the final answer does
    /// not extend the text already displayed.
    pub(crate) fn finish<'a>(&self, complete: &'a str) -> Option<&'a str> {
        complete.strip_prefix(&self.answer.trim()[..self.shown])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_well_formed_think_block() {
        assert_eq!(
            strip_think_blocks("<think>let me reason about this</think>The answer is 42."),
            ThinkStripResult::Answer("The answer is 42.".to_string())
        );
    }

    #[test]
    fn leaves_normal_answer_untouched() {
        assert_eq!(
            strip_think_blocks("Just a normal answer."),
            ThinkStripResult::Answer("Just a normal answer.".to_string())
        );
    }

    #[test]
    fn unterminated_think_is_reasoning_only() {
        assert_eq!(
            strip_think_blocks("<think>reasoning that never ends because the budget ran out"),
            ThinkStripResult::ReasoningOnly
        );
    }

    #[test]
    fn balanced_block_with_no_answer_is_reasoning_only() {
        assert_eq!(
            strip_think_blocks("<think>thought hard, said nothing</think>"),
            ThinkStripResult::ReasoningOnly
        );
    }

    #[test]
    fn empty_think_then_answer_keeps_answer() {
        // Qwen3 in `/no_think` mode emits an empty think block then answers.
        assert_eq!(
            strip_think_blocks("<think>\n\n</think>\n\nHello there."),
            ThinkStripResult::Answer("Hello there.".to_string())
        );
    }

    #[test]
    fn nested_and_multiple_blocks_are_all_removed() {
        assert_eq!(
            strip_think_blocks("<think>a<think>b</think>c</think>Final."),
            ThinkStripResult::Answer("Final.".to_string())
        );
        assert_eq!(
            strip_think_blocks("<think>one</think> mid <think>two</think>end"),
            ThinkStripResult::Answer("mid end".to_string())
        );
    }

    /// Regression: an abliterated Qwen3 build opens every reply with a stray
    /// Chinese fragment before its reasoning block, which reached the UI as
    /// the first words of the answer.
    /// The streaming path is where this actually bit: the fragment is the
    /// very first token, so no `<think>` has arrived yet to recognise it by,
    /// and it went straight to the UI where it could not be retracted.
    #[test]
    fn a_stray_fragment_is_never_streamed_to_the_ui() {
        let mut filter = ThinkStreamFilter::new();
        let mut shown = String::new();
        for piece in [
            "起来",
            "<think>",
            "reasoning",
            "</think>",
            "The real",
            " answer.",
        ] {
            if let StreamStep::Answer(delta) = filter.push(piece) {
                shown.push_str(&delta);
            }
        }
        assert!(
            !shown.contains('起'),
            "stray fragment reached the UI: {shown:?}"
        );
        assert_eq!(shown.trim(), "The real answer.");
    }

    /// Without a think block this could be an intentionally requested term.
    #[test]
    fn a_chinese_term_is_preserved_without_a_think_block() {
        assert_eq!(
            strip_think_blocks("起来 The whole answer."),
            ThinkStripResult::Answer("起来 The whole answer.".to_string())
        );
    }

    #[test]
    fn a_stray_non_latin_fragment_before_reasoning_is_dropped() {
        assert_eq!(
            strip_think_blocks("起来<think>reasoning</think>The real answer."),
            ThinkStripResult::Answer("The real answer.".to_string())
        );
        assert_eq!(
            strip_think_blocks("起来  <think></think>  Answer here"),
            ThinkStripResult::Answer("Answer here".to_string())
        );
    }

    /// A genuine answer that precedes reasoning must survive in every script.
    #[test]
    fn real_text_before_reasoning_is_kept() {
        assert_eq!(
            strip_think_blocks("Partial answer<think>reasoning</think>"),
            ThinkStripResult::Answer("Partial answer".to_string())
        );
        assert_eq!(
            strip_think_blocks("你好<think>reasoning</think>"),
            ThinkStripResult::Answer("你好".to_string())
        );
    }

    #[test]
    fn short_non_ascii_answers_are_never_deleted_or_split() {
        for raw in [
            "你好",
            "起来",
            "“Hello.”",
            "鲁迅 is the author.",
            "🙂 Hello",
        ] {
            assert_eq!(
                strip_think_blocks(raw),
                ThinkStripResult::Answer(raw.to_string())
            );
            let mut filter = ThinkStreamFilter::new();
            let mut shown = String::new();
            for ch in raw.chars() {
                if let StreamStep::Answer(delta) = filter.push(&ch.to_string()) {
                    shown.push_str(&delta);
                }
            }
            shown.push_str(&filter.remaining_answer());
            assert_eq!(shown, raw);
            assert_eq!(filter.finish(), ThinkStripResult::Answer(raw.to_string()));
        }
    }

    #[test]
    fn answer_before_unterminated_think_survives() {
        assert_eq!(
            strip_think_blocks("Partial answer<think>then it wandered off"),
            ThinkStripResult::Answer("Partial answer".to_string())
        );
    }

    #[test]
    fn stray_closing_tag_is_dropped_not_treated_as_reasoning() {
        assert_eq!(
            strip_think_blocks("Hello</think> world"),
            ThinkStripResult::Answer("Hello world".to_string())
        );
    }

    #[test]
    fn stream_filter_emits_answer_after_thinking() {
        let mut f = ThinkStreamFilter::new();
        let mut answer = String::new();
        let mut saw_thinking = false;
        for piece in [
            "<think>",
            "reasoning ",
            "here",
            "</think>",
            "The ",
            "answer",
        ] {
            match f.push(piece) {
                StreamStep::Answer(d) => answer.push_str(&d),
                StreamStep::Thinking => saw_thinking = true,
                StreamStep::Idle => {}
            }
        }
        assert!(saw_thinking, "should have reported a thinking state");
        assert_eq!(answer, "The answer");
        assert_eq!(
            f.finish(),
            ThinkStripResult::Answer("The answer".to_string())
        );
    }

    #[test]
    fn stream_filter_handles_tag_split_across_tokens() {
        // `<think>` arrives one character at a time, then `</think>` too.
        let mut f = ThinkStreamFilter::new();
        let mut answer = String::new();
        let mut reasoning = String::new();
        for piece in [
            "<", "th", "ink", ">", "x", "<", "/", "think", ">", "Hi", " there",
        ] {
            if let StreamStep::Answer(d) = f.push(piece) {
                answer.push_str(&d);
            }
            reasoning.push_str(&f.take_reasoning());
        }
        assert_eq!(answer, "Hi there");
        assert_eq!(reasoning, "x");
        assert_eq!(f.finish(), ThinkStripResult::Answer("Hi there".to_string()));
    }

    #[test]
    fn reasoning_is_separate_for_every_utf8_split_and_nested_or_unterminated_tags() {
        for (raw, expected_answer, expected_reasoning) in [
            (
                "起来<think>one<think>二</think>three</think>Final.",
                "Final.",
                "one二three",
            ),
            (
                "Before<think>plan</think> after<think>unfinished",
                "Before after",
                "planunfinished",
            ),
            ("Normal answer.", "Normal answer.", ""),
        ] {
            for split in raw
                .char_indices()
                .map(|(index, _)| index)
                .chain([raw.len()])
            {
                let mut filter = ThinkStreamFilter::new();
                let mut answer = String::new();
                let mut reasoning = String::new();
                for piece in [&raw[..split], &raw[split..]] {
                    if let StreamStep::Answer(delta) = filter.push(piece) {
                        answer.push_str(&delta);
                    }
                    reasoning.push_str(&filter.take_reasoning());
                }
                answer.push_str(&filter.remaining_answer());
                assert_eq!(answer, expected_answer, "{raw} at {split}");
                assert_eq!(reasoning, expected_reasoning, "{raw} at {split}");
            }
        }
    }

    #[test]
    fn stream_filter_pure_reasoning_finishes_reasoning_only() {
        let mut f = ThinkStreamFilter::new();
        let mut answer = String::new();
        for piece in ["<think>", "thinking ", "forever with no close"] {
            if let StreamStep::Answer(d) = f.push(piece) {
                answer.push_str(&d);
            }
        }
        assert!(answer.is_empty());
        assert_eq!(f.finish(), ThinkStripResult::ReasoningOnly);
    }

    #[test]
    fn stream_filter_normal_answer_with_no_tags() {
        let mut f = ThinkStreamFilter::new();
        let mut answer = String::new();
        for piece in ["Hello ", "world", "!"] {
            if let StreamStep::Answer(d) = f.push(piece) {
                answer.push_str(&d);
            }
        }
        assert_eq!(answer, "Hello world!");
        assert_eq!(
            f.finish(),
            ThinkStripResult::Answer("Hello world!".to_string())
        );
    }

    #[test]
    fn stream_filter_does_not_emit_a_literal_lt_that_becomes_a_tag() {
        // A lone "<" must be withheld until we know it isn't "<think>".
        let mut f = ThinkStreamFilter::new();
        let step = f.push("answer<");
        // "answer" flushes; the trailing "<" is withheld.
        assert_eq!(step, StreamStep::Answer("answer".to_string()));
    }

    fn display(pieces: &[&str]) -> (Vec<String>, ThinkStripResult) {
        let mut filter = ThinkStreamFilter::new();
        let mut visible = VisibleAnswer::default();
        let mut shown = Vec::new();
        for piece in pieces {
            if let StreamStep::Answer(delta) = filter.push(piece) {
                shown.extend(visible.push(&delta));
            }
        }
        let result = filter.finish();
        let complete = match &result {
            ThinkStripResult::Answer(answer) => answer.as_str(),
            ThinkStripResult::ReasoningOnly => REASONING_ONLY_MESSAGE,
        };
        let rest = visible
            .finish(complete)
            .expect("display extends the final answer");
        if !rest.is_empty() {
            shown.push(rest.to_string());
        }
        (shown, result)
    }

    #[test]
    fn visible_answer_streams_progressively_and_matches_the_trimmed_answer() {
        let (shown, result) = display(&[
            "<think>", "plan", "</think>", "\n\n", "Love", " is", "\n\n", "patient", ".", "\n",
        ]);
        assert_eq!(shown, ["Love", " is", "\n\npatient", "."]);
        assert_eq!(result, ThinkStripResult::Answer(shown.concat()));
    }

    #[test]
    fn visible_answer_releases_withheld_text_and_reasoning_only_messages() {
        let (shown, result) = display(&["Use a <", "b>tag</b>"]);
        assert_eq!(shown.concat(), "Use a <b>tag</b>");
        assert_eq!(result, ThinkStripResult::Answer(shown.concat()));
        let (shown, result) = display(&["起来"]);
        assert_eq!(
            shown,
            ["起来"],
            "a short answer withheld as a possible artifact"
        );
        assert_eq!(result, ThinkStripResult::Answer("起来".into()));
        let (shown, result) = display(&["<think>", "only reasoning"]);
        assert_eq!(result, ThinkStripResult::ReasoningOnly);
        assert_eq!(shown, [REASONING_ONLY_MESSAGE]);
    }

    #[test]
    fn visible_answer_rejects_a_final_answer_that_contradicts_the_display() {
        let mut visible = VisibleAnswer::default();
        assert_eq!(visible.push("  Shown"), Some("Shown".into()));
        assert_eq!(visible.finish("Shown text"), Some(" text"));
        assert_eq!(visible.finish("Different"), None);
    }
}
