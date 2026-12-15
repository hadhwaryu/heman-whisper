#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cleanup {
    Light,
    Smart,
    Original,
}

pub(crate) fn for_binding(binding: &str, upgraded: bool) -> Cleanup {
    match binding {
        "transcribe_with_post_process" => Cleanup::Smart,
        "transcribe" if upgraded => Cleanup::Smart,
        "transcribe" => Cleanup::Light,
        _ => Cleanup::Original,
    }
}

// Prefer a missed edit to changing a command, identifier, or another language.
// Edit only single-line prose with common English function words.
pub(crate) fn light_for_language(text: &str, language: Option<&str>) -> String {
    if !matches!(language, None | Some("auto" | "en" | "english")) {
        return text.to_owned();
    }
    light(text)
}

// Restrict changes to unambiguous verb forms after a negative auxiliary.
// Do not stem arbitrary words or change capitalized names.
fn base_verb(word: &str) -> &str {
    match word {
        "went" | "gone" => "go",
        // “Saw” can mean cutting wood, so leave it for contextual review.
        "seen" => "see",
        "did" | "done" => "do",
        "had" => "have",
        "ate" | "eaten" => "eat",
        "took" | "taken" => "take",
        "came" => "come",
        "knew" | "known" => "know",
        "made" => "make",
        "got" | "gotten" => "get",
        "said" => "say",
        "gave" | "given" => "give",
        "wrote" | "written" => "write",
        "bought" => "buy",
        "brought" => "bring",
        "thought" => "think",
        "spoke" | "spoken" => "speak",
        "told" => "tell",
        "sent" => "send",
        "finished" => "finish",
        "completed" => "complete",
        "worked" => "work",
        "wanted" => "want",
        "needed" => "need",
        _ => word,
    }
}

fn negative_did(word: &str) -> bool {
    word.eq_ignore_ascii_case("didn't") || word.eq_ignore_ascii_case("didn’t")
}

fn light(text: &str) -> String {
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or_default().to_ascii_lowercase();
    if matches!(
        first.as_str(),
        "echo" | "git" | "cd" | "npm" | "bun" | "cargo" | "sudo" | "curl" | "python" | "python3"
    ) {
        return text.into();
    }
    if text.contains(['\n', '\r', '\t', '`', '=', '$', '\\', '{', '}'])
        || text.contains(" --")
        || text.contains("://")
        || text
            .split_whitespace()
            .any(|token| token.trim_end_matches('.').contains('.'))
        || matches!(
            first.as_str(),
            "what" | "when" | "where" | "why" | "who" | "how" | "which"
        )
        || !(negative_did(&first)
            || (first == "did" && words.clone().next() == Some("not"))
            || text.split_whitespace().any(|w| {
                matches!(
                    w.to_ascii_lowercase().as_str(),
                    "i" | "we"
                        | "you"
                        | "they"
                        | "she"
                        | "he"
                        | "it"
                        | "the"
                        | "and"
                        | "because"
                        | "this"
                        | "that"
                        | "is"
                        | "are"
                        | "hello"
                        | "please"
                        | "thanks"
                )
            }))
    {
        return text.to_owned();
    }

    let mut out = String::with_capacity(text.len() + 1);
    let mut previous = "";
    let mut before = "";
    let mut tokens = text.split_inclusive(' ').peekable();
    while let Some(token) = tokens.next() {
        let word = token.trim_end();
        if matches!(word, "the" | "because" | "and" | "to" | "of")
            && previous.eq_ignore_ascii_case(word)
        {
            continue;
        }
        let stem = word.trim_end_matches(['.', ',', '?', '!', ';', ':']);
        let next = tokens.peek().copied().unwrap_or_default().trim_end();
        if word == "like"
            && matches!(before, "I" | "i" | "we" | "We")
            && matches!(previous, "was" | "were")
            && next == "thinking"
        {
            continue;
        }
        // Only change subject agreement at the start of a statement.
        // “Can she have” and “I suggest she have” must stay intact.
        let singular =
            before.is_empty() && matches!(previous, "He" | "he" | "She" | "she" | "It" | "it");
        let corrected = match stem {
            "i" => "I",
            "was" if matches!(previous, "we" | "We" | "they" | "They" | "you" | "You") => "were",
            "don't" if singular => "doesn't",
            "don’t" if singular => "doesn’t",
            "have" if singular => "has",
            _ if negative_did(previous)
                || (before.eq_ignore_ascii_case("did") && previous == "not") =>
            {
                base_verb(stem)
            }
            _ => stem,
        };
        let start = out.len();
        out.push_str(corrected);
        if start == 0 && (negative_did(stem) || stem.chars().all(|ch| ch.is_ascii_lowercase())) {
            if let Some(first) = out.get_mut(..1) {
                first.make_ascii_uppercase();
            }
        }
        out.push_str(&token[stem.len()..]);
        before = previous;
        previous = word;
    }
    if out.ends_with(|c: char| c.is_ascii_alphanumeric()) {
        let second = words.next().unwrap_or_default().to_ascii_lowercase();
        let question = matches!(
            first.as_str(),
            "can" | "could" | "will" | "would" | "did" | "do" | "should"
        ) && matches!(second.as_str(), "i" | "we" | "you" | "they");
        out.push(if question { '?' } else { '.' });
    }
    out
}

fn weekday(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday"
    )
}

// Resolve only unambiguous replacement pairs before the model runs. This
// leaves the downstream negation check strict, even for standalone "no".
pub(crate) fn resolve_correction(text: &str) -> String {
    if text.contains(['?', '？', '؟', '\n', '\r']) {
        return text.into();
    }
    let mut offset = 0;
    let words: Vec<_> = text
        .split_inclusive(char::is_whitespace)
        .filter_map(|part| {
            let start = offset;
            offset += part.len();
            let word = part.trim_end();
            (!word.is_empty()).then_some((start, word))
        })
        .collect();
    for span in words.windows(4) {
        // Without the comma, “no Wednesday appointments” is a negation.
        // Do not remove either weekday before validation in ambiguous prose.
        if span[0].1.strip_suffix(',').is_some_and(weekday)
            && span[1].1.eq_ignore_ascii_case("actually")
            && span[2].1.eq_ignore_ascii_case("no,")
            && weekday(span[3].1.trim_end_matches([',', '.', '!']))
        {
            let start = span[0].0;
            let end = span[3].0;
            return format!("{}{}", &text[..start], &text[end..]);
        }
    }
    text.into()
}

// Keep number words in order, including compounds like twenty-five. When
// representation changes (e.g. three to 3), prefer the original transcript.
fn spoken_number(word: &str) -> bool {
    const NUMBERS: &str = "
        zero one two three four five six seven eight nine ten eleven twelve thirteen
        fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty
        sixty seventy eighty ninety hundred thousand million billion trillion half quarter
        dozen first second third fourth fifth sixth seventh eighth ninth tenth eleventh
        twelfth thirteenth fourteenth fifteenth sixteenth seventeenth eighteenth
        nineteenth twentieth thirtieth fortieth fiftieth sixtieth seventieth eightieth
        ninetieth hundredth";
    word.split('-')
        .any(|part| NUMBERS.split_ascii_whitespace().any(|n| n == part))
}

fn protected_name(word: &str) -> bool {
    // Internal capitals mark technical terms even at a sentence boundary.
    if word.chars().skip(1).any(char::is_uppercase) {
        return true;
    }
    // Initial capitalization alone is ambiguous. Allow common grammatical
    // changes and false starts, but preserve other potential names in order.
    const COMMON: &str = "
        I We You He She It They There This That These Those A An The And Or So But Well Um
        Uh Okay Ok Actually Basically Like Please Is Are Was Were Am Has Have Had Do Does
        Did Can Could Would Should What How Why When Where Which Who";
    let base = word.split(['\'', '’']).next().unwrap_or_default();
    word.starts_with(char::is_uppercase) && !COMMON.split_ascii_whitespace().any(|w| w == base)
}

pub(crate) fn remaining_budget(
    limit: std::time::Duration,
    elapsed: std::time::Duration,
) -> Option<std::time::Duration> {
    limit
        .checked_sub(elapsed)
        .filter(|remaining| !remaining.is_zero())
}

// Keep the ordered words. Compare contractions and a small set of grammar
// repairs explicitly instead of treating arbitrary verb substitutions as safe.
fn explained_edit(original: &str, edit: &str) -> bool {
    fn words(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        for token in s.split_whitespace() {
            let word = token
                .trim_end_matches(['.', ',', '?', '!', ';', ':'])
                .replace('’', "'")
                .to_ascii_lowercase();
            if out.is_empty() && matches!(word.as_str(), "um" | "uh") {
                continue;
            }
            match word.as_str() {
                "didn't" => out.extend(["did".to_owned(), "not".to_owned()]),
                "wasn't" | "weren't" => out.extend(["was".to_owned(), "not".to_owned()]),
                _ => out.push(word),
            }
        }
        out
    }
    let source = words(original);
    let target = words(edit);
    let mut source = source.as_slice();
    if edit.trim_end().ends_with('?') {
        // Only questions proven to preserve wording by validated_cleanup can
        // drop a repeated opening.
        for n in 1..=3 {
            if source.len() == target.len() + n
                && source.len() >= 2 * n
                && source[..n] == source[n..2 * n]
            {
                source = &source[n..];
                break;
            }
        }
    }
    source.len() == target.len()
        && source
            .iter()
            .zip(target.iter())
            .enumerate()
            .all(|(i, (a, b))| {
                a == b
                    || (a == "was" && b == "were")
                    || (i >= 2
                        && source[i - 2] == "did"
                        && source[i - 1] == "not"
                        && base_verb(a) == b)
            })
}

pub(crate) fn preserves_details(original: &str, edit: &str) -> bool {
    fn details(text: &str) -> impl Iterator<Item = String> + '_ {
        tokens(text).filter_map(|token| {
            let lower = token.to_ascii_lowercase();
            (token.contains(|ch: char| ch.is_numeric())
                || weekday(token)
                || spoken_number(&lower)
                || matches!(
                    lower.as_str(),
                    "maybe" | "probably" | "might" | "possibly" | "perhaps" | "think" | "unsure"
                ))
            .then_some(lower)
        })
    }
    fn tokens(text: &str) -> impl Iterator<Item = &str> {
        text.split_whitespace()
            .map(|w| w.trim_matches(['.', ',', ';', ':', '?', '!', '"', '(', ')']))
    }
    let mut edited_words = tokens(edit);
    explained_edit(original, edit)
        && details(original).eq(details(edit))
        && tokens(original)
            .filter(|word| protected_name(word))
            .all(|term| edited_words.any(|candidate| candidate == term))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_live_english() {
        for (input, expected) in [
            ("I didn't went there", "I didn't go there."),
            ("didn’t went", "Didn’t go."),
            ("Didn't went.", "Didn't go."),
            ("did not went", "Did not go."),
            ("It was like thinking aloud.", "It was like thinking aloud."),
            ("They did not saw it!", "They did not saw it!"),
            ("They did not seen it!", "They did not see it!"),
            ("he don't know", "He doesn't know."),
            ("She have completed it", "She has completed it."),
            ("Does she have time?", "Does she have time?"),
            ("Can he have it?", "Can he have it?"),
            ("I suggest she have it.", "I suggest she have it."),
            (
                "I was like thinking maybe we should go",
                "I was thinking maybe we should go.",
            ),
            ("I like thinking", "I like thinking."),
            ("git commit -m I didn't went", "git commit -m I didn't went"),
            ("I didn't read it.", "I didn't read it."),
            (
                "I didn’t saw through the board.",
                "I didn’t saw through the board.",
            ),
        ] {
            assert_eq!(light(input), expected, "{input}");
        }
        assert_eq!(
            light_for_language("I didn't went", Some("fr")),
            "I didn't went"
        );
    }

    #[test]
    fn light_touches_up_prose_without_rewriting_corrections() {
        assert_eq!(
            light("schedule the meeting for Tuesday, actually no, Wednesday at three"),
            "Schedule the meeting for Tuesday, actually no, Wednesday at three."
        );
        assert_eq!(
            light("we was late because because i missed the bus"),
            "We were late because I missed the bus."
        );
        assert_eq!(
            light("I really really think we might not need this?"),
            "I really really think we might not need this?"
        );
        assert_eq!(
            light("iPhone and gRPC use HTTP/2"),
            "iPhone and gRPC use HTTP/2."
        );
        assert_eq!(light("git status --short"), "git status --short");
        assert_eq!(light("hello\nworld"), "hello\nworld");
        assert_eq!(light("你好，世界"), "你好，世界");
        assert_eq!(light("  "), "  ");
    }

    #[test]
    fn light_respects_the_language_and_commands() {
        assert_eq!(
            light_for_language("i dag er det mandag", Some("da")),
            "i dag er det mandag"
        );
        assert_eq!(
            light_for_language("hello world", Some("en")),
            "Hello world."
        );
        assert_eq!(light_for_language("hello world", None), "Hello world.");
        assert_eq!(light("echo hello world"), "echo hello world");
        assert_eq!(light("can you check this"), "Can you check this?");
    }

    #[test]
    fn preserve_technical_inputs_and_question_fragments() {
        for unchanged in [
            "git add the-file.txt",
            "open the example.com",
            "visit https://example.org for the docs",
            "see the README.md",
            "iPhone",
            "why the change",
        ] {
            assert_eq!(light(unchanged), unchanged);
        }
    }

    #[test]
    fn only_clear_weekday_corrections_can_drop_no() {
        assert_eq!(
            resolve_correction(
                "Schedule the meeting for Tuesday, actually no, Wednesday at three."
            ),
            "Schedule the meeting for Wednesday at three."
        );
        for unchanged in [
            "I think Tuesday, or maybe Wednesday.",
            "Tuesday, actually no, do not book it.",
            "Tuesday, actually no, Wednesday?",
            "Tuesday, actually no, Wednesdayish.",
            "As of Tuesday, actually no Wednesday appointments are available.",
            "As of Tuesday actually no Wednesday appointments are available.",
            "Tuesday, actually no Medical appointments.",
            "Tuesday, actually no,\nWednesday is available.",
        ] {
            assert_eq!(resolve_correction(unchanged), unchanged);
        }
    }

    #[test]
    fn smart_preserves_numbers_uncertainty_and_technical_terms() {
        let original = "We might use gRPC for 15 retries, not 50.";
        assert!(preserves_details(
            original,
            "We might use gRPC for 15 retries, not 50."
        ));
        assert!(!preserves_details(
            original,
            "We might use gRPC for 50 retries, not 15."
        ));
        assert!(!preserves_details(
            original,
            "We might use HTTP for 15 retries, not 50."
        ));
        assert!(!preserves_details(
            original,
            "We use gRPC for 15 retries, not 50."
        ));
    }

    #[test]
    fn smart_rejects_name_changes_without_freezing_sentence_starts() {
        assert!(!preserves_details(
            "Meet Alice on Wednesday at three.",
            "Meet Bob on Wednesday at three."
        ));
        assert!(!preserves_details("Alice was here.", "Bob was here."));
        assert!(!preserves_details(
            "Ask Will tomorrow.",
            "Ask Bob tomorrow."
        ));
        assert!(!preserves_details("Alice called Bob.", "Bob called Alice."));
        assert!(preserves_details(
            "Um, we was late. Didn't finish.",
            "We were late. Didn't finish."
        ));
        assert!(preserves_details(
            "can you ask Alice?",
            "Can you ask Alice?"
        ));
        assert!(preserves_details(
            "We was late. They was too.",
            "We were late. They were too."
        ));
    }

    #[test]
    fn smart_rejects_spoken_number_changes() {
        assert!(!preserves_details(
            "Meet Alice on Wednesday at three.",
            "Meet Alice on Wednesday at four."
        ));
        assert!(!preserves_details(
            "Use twenty-five copies.",
            "Use twenty-six copies."
        ));
        assert!(!preserves_details(
            "Meet on the first.",
            "Meet on the second."
        ));
        assert!(preserves_details(
            "um we was three minutes late",
            "We were three minutes late."
        ));
    }

    #[test]
    fn upgrade_changes_only_the_active_light_recording() {
        use Cleanup::*;
        assert_eq!(for_binding("transcribe", false), Light);
        assert_eq!(for_binding("transcribe", true), Smart);
        assert_eq!(for_binding("transcribe_with_post_process", false), Smart);
        assert_eq!(for_binding("transcribe_raw_external", true), Original);
        assert_eq!(for_binding("transcribe", false), Light);
    }
}

#[test]
fn reject_unexplained_content_edits() {
    for (spoken, edit) in [
        ("We approved the release.", "We rejected the release."),
        ("We sent the report.", "We sent the wrong report."),
        ("Send foo_bar to qa.", "Send foo-bar to qa."),
        ("They may wait.", "They wait."),
        ("He called her.", "She called him."),
        ("We finished.", "We finish."),
    ] {
        assert!(!preserves_details(spoken, edit), "{spoken} → {edit}");
    }
}
#[test]
fn readiness_consumes_the_live_budget() {
    use std::time::Duration;
    let budget = Duration::from_secs(2);
    assert_eq!(
        remaining_budget(budget, Duration::from_millis(350)),
        Some(Duration::from_millis(1650))
    );
    assert_eq!(remaining_budget(budget, budget), None);
    assert_eq!(remaining_budget(budget, Duration::from_secs(3)), None);
}
