//! Writing styles, fields of study and the prompts that follow from them.
//!
//! Pure data and string composition: no database, no I/O. A style says how a
//! kind of document is written; a field adds the conventions of a discipline.
//! Both are static, so they cost nothing at startup.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Style {
    pub id: &'static str,
    pub label: &'static str,
    /// "fiction", "nonfiction" or "paper"; decides which prompts and fields apply.
    pub family: &'static str,
    pub guidance: &'static str,
    /// Starting content of the Plot/Outline page.
    #[serde(skip)]
    pub outline: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    pub guidance: &'static str,
}

const STORY_OUTLINE: &str = "- Premise\n- Act 1: setup, and the event that changes everything\n- Act 2: complications, midpoint, low point\n- Act 3: climax and resolution\n";
const BOOK_OUTLINE: &str = "- Reader and promise\n- Core argument\n- Part 1\n- Part 2\n- Part 3\n- Conclusion\n";
const IMRAD_OUTLINE: &str = "- Abstract\n- Introduction: gap and aim\n- Methods\n- Results\n- Discussion: meaning, limits, next steps\n- References\n";
const REVIEW_OUTLINE: &str = "- Abstract\n- Introduction and scope\n- Search method\n- Themes\n- Gaps and open questions\n- Conclusion\n- References\n";
const WHITEPAPER_OUTLINE: &str = "- Executive summary\n- The problem\n- Approach\n- Evidence\n- Recommendations\n- References\n";
const GRANT_OUTLINE: &str = "- Summary\n- Significance\n- Aims\n- Approach\n- Timeline\n- Budget rationale\n";
const THESIS_OUTLINE: &str = "- Chapter aim\n- Background\n- Methods\n- Results\n- Discussion\n- Link to the next chapter\n";

pub const STYLES: &[Style] = &[
    Style { id: "general", label: "General", family: "nonfiction", outline: BOOK_OUTLINE,
        guidance: "Write clearly and consistently. Match the author's existing voice." },
    Style { id: "literary-fiction", label: "Literary fiction", family: "fiction", outline: STORY_OUTLINE,
        guidance: "Favour interiority, subtext and precise imagery over plot mechanics. Show rather than tell." },
    Style { id: "thriller", label: "Thriller / mystery", family: "fiction", outline: STORY_OUTLINE,
        guidance: "Keep tension rising, chapters ending on hooks, clues fair and information withheld deliberately." },
    Style { id: "fantasy", label: "Fantasy / sci-fi", family: "fiction", outline: STORY_OUTLINE,
        guidance: "Keep world rules and invented terms consistent; reveal the world through character, not lectures." },
    Style { id: "memoir", label: "Memoir", family: "nonfiction", outline: BOOK_OUTLINE,
        guidance: "First person, honest and specific. Scenes over summary; reflection earned by events." },
    Style { id: "popular-nonfiction", label: "Popular non-fiction", family: "nonfiction", outline: BOOK_OUTLINE,
        guidance: "Lead with story and example, then the idea. Plain words, concrete evidence, a clear argument per chapter." },
    Style { id: "scientific-paper", label: "Scientific paper (IMRaD)", family: "paper", outline: IMRAD_OUTLINE,
        guidance: "Formal, precise, impersonal. Past tense for methods and results, present for established facts. Every claim is supported or hedged. Never invent data or citations." },
    Style { id: "review-article", label: "Review article", family: "paper", outline: REVIEW_OUTLINE,
        guidance: "Synthesise rather than list. Compare findings, note disagreement and quality of evidence, state gaps. Cite only real sources." },
    Style { id: "white-paper", label: "White paper", family: "paper", outline: WHITEPAPER_OUTLINE,
        guidance: "Authoritative but readable for a decision maker. Problem, evidence, recommendation. Quantify where possible." },
    Style { id: "grant-proposal", label: "Grant proposal", family: "paper", outline: GRANT_OUTLINE,
        guidance: "Persuasive and specific. State significance, innovation and feasibility; make aims measurable." },
    Style { id: "thesis", label: "Thesis chapter", family: "paper", outline: THESIS_OUTLINE,
        guidance: "Scholarly and thorough. Situate the work in the literature and signal how the chapter serves the thesis argument." },
];

pub const FIELDS: &[Field] = &[
    Field { id: "microbiology", label: "Microbiology",
        guidance: "Italicise genus and species (Escherichia coli, then E. coli). Use standard units (CFU/mL, µm), state strain and growth conditions, and follow ASM style." },
    Field { id: "geology", label: "Geology",
        guidance: "Use stratigraphic and mineral nomenclature exactly. State locations with coordinates and datum, ages in Ma/ka, and units in SI. Distinguish observation from interpretation." },
    Field { id: "medicine", label: "Medicine / health",
        guidance: "State study design, population and effect sizes with confidence intervals. Use generic drug names. Do not give clinical advice beyond the evidence." },
    Field { id: "computer-science", label: "Computer science",
        guidance: "Define notation once. Give complexity, datasets, baselines and reproducibility details. Use precise, unambiguous terms." },
    Field { id: "physics", label: "Physics / engineering",
        guidance: "Define symbols, use SI units with uncertainties, and show the derivation steps that matter." },
    Field { id: "social-science", label: "Social science",
        guidance: "State theory, sample and method. Separate correlation from causation and note limits of generalisation." },
    Field { id: "humanities", label: "Humanities",
        guidance: "Build an argument from primary sources, engage with the scholarship, and cite carefully." },
];

pub fn style(id: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.id == id)
}

pub fn field(id: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.id == id)
}

/// Cut to `max` characters on a character boundary, marking the cut.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{cut}…")
}

/// The system prompt for a book: style, field and voice. Context follows separately.
pub fn compose_system(style_id: &str, field_id: &str, voice: &str) -> String {
    let style = style(style_id).unwrap_or(&STYLES[0]);
    let mut out = format!(
        "You are a writing partner for the author's {}. {}\n",
        style.label.to_lowercase(),
        style.guidance
    );
    if let Some(field) = field(field_id) {
        out.push_str(&format!("Field: {}. {}\n", field.label, field.guidance));
    }
    let voice = voice.trim();
    if !voice.is_empty() {
        out.push_str(&format!("Author's voice: {voice}\n"));
    }
    out.push_str(
        "Use the book material provided. Do not contradict established facts, characters or plot. \
         If something is missing from the material, say so instead of guessing. Never invent citations or sources.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_every_style_has_an_outline() {
        for (i, a) in STYLES.iter().enumerate() {
            assert!(!a.outline.is_empty());
            assert!(STYLES[i + 1..].iter().all(|b| b.id != a.id));
        }
        for (i, a) in FIELDS.iter().enumerate() {
            assert!(FIELDS[i + 1..].iter().all(|b| b.id != a.id));
        }
    }

    #[test]
    fn compose_includes_style_field_and_voice() {
        let prompt = compose_system("scientific-paper", "microbiology", "dry, precise");
        assert!(prompt.contains("scientific paper"));
        assert!(prompt.contains("Escherichia coli"));
        assert!(prompt.contains("dry, precise"));
        assert!(prompt.contains("Never invent citations"));
    }

    #[test]
    fn unknown_style_falls_back_and_clip_is_char_safe() {
        assert!(compose_system("nope", "", "").contains("general"));
        assert_eq!(clip("héllo wörld", 5), "héllo…");
        assert_eq!(clip("abc", 5), "abc");
    }
}
