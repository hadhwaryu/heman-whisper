// Qwen can silently make the noun agree with "was". Bias a second
// acoustic decode toward verbatim speech using unrelated examples.
pub(super) const CONTEXT: &str =
    "The results was positive. The items was missing. The projects was finished.";

// Keep the context narrow so an example cannot rewrite arbitrary speech.
static CANDIDATE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"\b(?i:the)\s+([a-z]{2,}[a-rt-z])\s+(?i:was)\b").unwrap()
});

pub(super) fn needs_check(text: &str) -> bool {
    CANDIDATE.is_match(text)
}

// Require byte-for-byte agreement outside one plural suffix, including
// punctuation, negation and remaining clauses. Never synthesize a suffix.
pub(super) fn accept(first: &str, second: &str) -> bool {
    if second.len() != first.len() + 1 {
        return false;
    }
    CANDIDATE.captures_iter(first).any(|matched| {
        let end = matched.get(1).unwrap().end();
        second
            .strip_prefix(&first[..end])
            .and_then(|s| s.strip_prefix('s'))
            == Some(&first[end..])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_number_before_grammar_cleanup() {
        let first = "The test was slow. Didn't finish. Didn't see.";
        assert!(accept(
            first,
            "The tests was slow. Didn't finish. Didn't see."
        ));
        assert!(!accept(first, first));
        assert!(!accept(
            first,
            "The tests was slow. Did finish. Didn't see."
        ));
        assert!(!accept(
            first,
            "The tests were slow. Didn't finish. Didn't see."
        ));
        assert!(!accept("A test was slow.", "A tests was slow."));
        assert!(!accept("The tests was slow.", "The test was slow."));
        assert!(accept(
            "The results show the report was late.",
            "The results show the reports was late."
        ));
    }
}
