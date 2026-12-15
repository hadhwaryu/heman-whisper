#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use crate::apple_intelligence;
use crate::audio_feedback::{play_feedback_sound, play_feedback_sound_blocking, SoundType};
use crate::audio_toolkit::VadPolicy;
use crate::managers::audio::{recording_notice_code, AudioRecordingManager};
use crate::managers::history::HistoryManager;
use crate::managers::model::ModelManager;
use crate::managers::transcription::policy::{live_decode, LiveDecode, ModelTraits};
use crate::managers::transcription::StreamWorkKind;
use crate::managers::transcription::{Transcription, TranscriptionManager};
use crate::notices::{self, Notice, NoticeCode, NoticeSource};
#[cfg(target_os = "macos")]
use crate::paste_tx::focused_field::FocusedField;
use crate::settings::{get_settings, AppSettings, OverlayStyle, APPLE_INTELLIGENCE_PROVIDER_ID};
use crate::shortcut;
use crate::tray::{set_tray_state, TrayIconState};
use crate::utils::{
    self, show_processing_overlay, show_recording_overlay, show_transcribing_overlay,
};
use crate::TranscriptionCoordinator;
use log::{debug, error, warn};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
#[cfg(target_os = "macos")]
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// How a dictation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptionOutcome {
    /// The text was typed.
    Typed,
    Dispatched,
    Interrupted,
    Blocked,
    /// Nothing was heard, so nothing was typed.
    Empty,
    /// The microphone sent only digital silence (e.g. muted).
    Silent,
    /// Transcribing or pasting failed.
    Failed,
}

/// Emitted when a dictation finishes (not on cancel); onboarding uses it to measure speed.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct TranscriptionCompleteEvent {
    pub session: u64,
    pub outcome: TranscriptionOutcome,
    pub audio_seconds: f64,
    pub wait_seconds: f64,
}

fn emit_transcription_complete(
    app: &AppHandle,
    session: u64,
    outcome: TranscriptionOutcome,
    sample_count: usize,
    stop_time: Instant,
) {
    let event = TranscriptionCompleteEvent {
        session,
        outcome,
        audio_seconds: sample_count as f64
            / crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE as f64,
        wait_seconds: stop_time.elapsed().as_secs_f64(),
    };
    if let Err(e) = event.emit(app) {
        warn!("Failed to emit transcription complete: {e}");
    }
}

/// Nothing to type: `Silent` if the microphone sent only zeros, else `Empty`.
fn empty_outcome(input_silent: bool, interrupted: bool) -> TranscriptionOutcome {
    if interrupted {
        TranscriptionOutcome::Interrupted
    } else if input_silent {
        TranscriptionOutcome::Silent
    } else {
        TranscriptionOutcome::Empty
    }
}

/// Older takes can finish after a new recording has claimed the tray and overlay.
fn finish_session_ui(app: &AppHandle, session: u64, notice: Option<Notice>) {
    if let Some(notice) = notice {
        notices::complete_dictation(app, session, Some(notice));
    } else if recording_session() == session {
        utils::hide_recording_overlay(app);
    }
    if recording_session() == session {
        set_tray_state(app, TrayIconState::Idle);
    }
}

/// Ends a dictation that has nothing to type. A microphone that sent only
/// digital silence (muted, or the wrong default device) gets a notice, so it
/// doesn't look like the model missed the speech (#1899).
fn finish_without_text(
    app: &AppHandle,
    session: u64,
    input_silent: bool,
    interrupted: bool,
    sample_count: usize,
    stop_time: Instant,
) {
    let notice = if interrupted {
        Some(Notice::new(
            NoticeCode::CaptureInterrupted,
            NoticeSource::Dictation,
        ))
    } else if input_silent {
        warn!("The microphone sent only digital silence; nothing was transcribed");
        Some(Notice::new(
            NoticeCode::MicrophoneSilent,
            NoticeSource::Dictation,
        ))
    } else {
        None
    };
    finish_session_ui(app, session, notice);
    emit_transcription_complete(
        app,
        session,
        empty_outcome(input_silent, interrupted),
        sample_count,
        stop_time,
    );
}

const CANCELLATION_POLL_INTERVAL: Duration = Duration::from_millis(25);

/// Deadline for the whole post-processing step, retries included. The HTTP
/// client only bounds connecting, so an endpoint that accepts the request and
/// never answers would otherwise hold the dictation until a proxy gives up.
pub(crate) const POST_PROCESS_TIMEOUT: Duration = Duration::from_secs(8);
const LIVE_CLEANUP_TIMEOUT: Duration = Duration::from_secs(2);
const SMART_READINESS_TIMEOUT: Duration = Duration::from_millis(400);

/// Bumped per recording session, so a late paste from an earlier session
/// doesn't reset the tray or hide the overlay of a newer one.
static RECORDING_SESSION: AtomicU64 = AtomicU64::new(0);
#[cfg(target_os = "macos")]
static RECORDING_TARGET: Mutex<Option<FocusedField>> = Mutex::new(None);

/// Drop guard that finishes the transcription pipeline, including immediate
/// model unloading on early exits.
struct FinishGuard(AppHandle, Arc<TranscriptionManager>);
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.1.maybe_unload_immediately("transcription session");
        if let Some(c) = self.0.try_state::<TranscriptionCoordinator>() {
            c.notify_processing_finished();
        }
        // The pipeline just freed its large transient buffers (captured PCM,
        // WAV copy, engine scratch); hand the cached pages back to the OS so
        // they don't sit in malloc arenas until they get swapped out (#1792).
        crate::memory::trim_freed_memory();
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn restore_queued_target(target: Option<FocusedField>) {
    // Never redirect buffered speech to a field selected during the drain.
    if let Ok(mut destination) = RECORDING_TARGET.lock() {
        *destination = target.and_then(|field| field.verified_copy().ok());
    }
}

// Shortcut Action Trait
pub trait ShortcutAction: Send + Sync {
    fn start_at(
        &self,
        app: &AppHandle,
        binding_id: &str,
        shortcut: &str,
        _pressed: Option<Instant>,
        _queued: bool,
    ) {
        self.start(app, binding_id, shortcut);
    }
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
}

// Transcribe Action
struct TranscribeAction;

// Register in coordinator order, before spawning any work. Tokens close
// even on early returns, so a silent segment cannot stall later speech.
#[derive(Default)]
struct SegmentQueue {
    tail: Option<tokio::sync::oneshot::Receiver<()>>,
    active: Arc<()>,
}

impl SegmentQueue {
    fn full(&self) -> bool {
        Arc::strong_count(&self.active) > 4
    }

    fn enqueue(
        &mut self,
    ) -> impl Future<Output = (tokio::sync::oneshot::Sender<()>, Arc<()>)> + Send + 'static {
        let (done, tail) = tokio::sync::oneshot::channel();
        let previous = self.tail.replace(tail);
        let active = self.active.clone();
        async move {
            if let Some(previous) = previous {
                let _ = previous.await;
            }
            (done, active)
        }
    }
}

static SEGMENTS: Lazy<std::sync::Mutex<SegmentQueue>> = Lazy::new(Default::default);

#[tokio::test]
async fn segment_queue_orders_slow_and_empty_results_and_reserves_final_stop() {
    let mut queue = SegmentQueue::default();
    let first = queue.enqueue().await;
    let second = queue.enqueue();
    let third = queue.enqueue();
    let fourth = queue.enqueue();
    assert!(queue.full());
    let mut last = Box::pin(queue.enqueue());
    assert!(tokio::time::timeout(Duration::from_millis(5), &mut last)
        .await
        .is_err());
    drop(first);
    drop(second.await);
    drop(third.await);
    drop(fourth.await);
    drop(last.await);
    assert!(!queue.full());
}

#[path = "cleanup_text.rs"]
mod cleanup_text;
use cleanup_text::Cleanup;

/// Field name for structured output JSON schema
const TRANSCRIPTION_FIELD: &str = "transcription";

/// Strip invisible Unicode characters that some LLMs may insert
fn strip_invisible_chars(s: &str) -> String {
    s.replace(['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'], "")
}

/// Strip a leading `<think>...</think>` block. Some endpoints can't disable
/// reasoning, and some local servers put the reasoning text into `content`
/// instead of a separate field — without this the user would get the model's
/// chain of thought pasted along with the cleaned transcription.
fn strip_think_block(s: &str) -> &str {
    if let Some(rest) = s.trim_start().strip_prefix("<think>") {
        if let Some(end) = rest.find("</think>") {
            return rest[end + "</think>".len()..].trim_start();
        }
    }
    s
}

/// Build a system prompt from the user's prompt template.
/// Removes `${output}` placeholder since the transcription is sent as the user message.
fn build_system_prompt(prompt_template: &str) -> String {
    prompt_template.replace("${output}", "").trim().to_string()
}

/// Returns `true` when a transcription has no meaningful content to
/// post-process (empty or whitespace-only). Used to skip the post-processing
/// LLM call when nothing was actually transcribed, which would otherwise make
/// the model reply with an error message such as "you need to provide the
/// transcription".
fn is_blank_transcription(transcription: &str) -> bool {
    transcription.trim().is_empty()
}

fn non_blank_post_processed_text(text: String) -> Option<String> {
    if is_blank_transcription(&text) {
        warn!("Post-processing returned an empty response. Keeping the input text.");
        None
    } else {
        Some(text)
    }
}

async fn complete_unless_cancelled<F, C>(operation: F, is_cancelled: C) -> Option<F::Output>
where
    F: Future,
    C: Fn() -> bool,
{
    tokio::pin!(operation);

    loop {
        if is_cancelled() {
            return None;
        }

        if let Ok(result) =
            tokio::time::timeout(CANCELLATION_POLL_INTERVAL, operation.as_mut()).await
        {
            return Some(result);
        }
    }
}

pub(crate) fn recording_session() -> u64 {
    RECORDING_SESSION.load(Ordering::SeqCst)
}

fn live_ending_allowed(live: bool, session: u64, current: u64, text: &str) -> bool {
    live && session == current && !text.trim().is_empty()
}

fn should_use_streaming_overlay(style: OverlayStyle, is_streaming: bool) -> bool {
    style == OverlayStyle::Live && is_streaming
}

/// What became of a transcription's post-processing.
#[derive(Debug, PartialEq, Eq)]
enum PostProcessOutcome {
    /// There was no speech to process.
    Skipped,
    Done(String),
    /// The user asked for it, but it couldn't run or produced nothing, so the
    /// transcript goes out as it is.
    Failed,
}

async fn automatic_cleanup_ready(settings: &crate::settings::AppSettings) -> bool {
    let Some(provider) = settings.active_post_process_provider() else {
        return false;
    };
    if provider.id != "custom" {
        return true;
    }
    let Some(model) = settings.post_process_models.get(&provider.id) else {
        return false;
    };
    let model = model.trim();
    if model.is_empty() {
        return false;
    }
    let key = settings
        .post_process_api_keys
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();
    matches!(
        tokio::time::timeout(
            SMART_READINESS_TIMEOUT,
            crate::llm_client::fetch_models(provider, key),
        )
        .await,
        Ok(Ok(models)) if models.iter().any(|id| id == model)
    )
}

fn ends_as_question(text: &str) -> bool {
    text.trim_end().ends_with(['?', '？', '؟'])
}

fn question_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn question_without_false_start(words: &[String]) -> &[String] {
    let first_word = words
        .iter()
        .position(|word| !matches!(word.as_str(), "um" | "uh"));
    let words = &words[first_word.unwrap_or(words.len())..];
    for length in (1..=3).rev() {
        if words.len() >= length * 2 && words[..length] == words[length..length * 2] {
            return &words[length..];
        }
    }
    words
}

// Speech recognition can omit the final question mark. Protect common
// interrogative openings even when the model supplies the punctuation.
fn interrogative_opening(words: &[String]) -> bool {
    words.first().is_some_and(|first| {
        let lower = first.split(['\'', '’']).next().unwrap_or_default();
        matches!(
            lower,
            "who" | "whom" | "whose" | "what" | "which" | "where" | "when" | "why" | "how"
        ) || auxiliary(lower)
    })
}

fn auxiliary(word: &str) -> bool {
    matches!(
        word,
        "can"
            | "could"
            | "would"
            | "should"
            | "will"
            | "shall"
            | "may"
            | "might"
            | "do"
            | "does"
            | "did"
            | "is"
            | "are"
            | "am"
            | "was"
            | "were"
            | "have"
            | "has"
            | "had"
    )
}

// Inferring punctuation needs stronger evidence than blocking a potential
// answer. Prefer the original draft when the opening is ambiguous.
fn inferred_question(words: &[String], sentence: &str) -> bool {
    let [first, second, rest @ ..] = words else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    // Only infer a single clause. A comma in a conversational prefix
    // ("Well, what is chess") is outside the candidate word span.
    let mut tokens = sentence
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .rev()
        .take(words.len());
    if tokens.clone().any(|token| token.contains([',', '，'])) {
        return false;
    }
    let pronoun = |word: &str| {
        matches!(
            word,
            "i" | "you" | "he" | "she" | "we" | "they" | "it" | "there" | "this" | "that"
        )
    };
    // A wh-clause can itself be the subject of a statement. Recognize
    // short copular questions and simple inversion, never arbitrary tails.
    // In particular do not infer a modal from a name like Will or May.
    if !auxiliary(first) {
        return match (first.as_str(), second.as_str(), rest) {
            (
                "what" | "who" | "where" | "how" | "when",
                "is" | "are" | "was" | "were",
                [subject],
            ) => !auxiliary(subject),
            ("how" | "why" | "when" | "where" | "what", "do" | "does" | "did", [subject, verb]) => {
                !auxiliary(subject) && !auxiliary(verb) && !pronoun(verb)
            }
            _ => false,
        };
    }
    if pronoun(second) {
        return true;
    }
    // Keep the original case for named subjects ("Is Maya running").
    matches!(
        first.as_str(),
        "is" | "are" | "does" | "did" | "was" | "were"
    ) && tokens
        .nth(rest.len())
        .is_some_and(|word| word.starts_with(char::is_uppercase))
}

async fn post_process_transcription(
    settings: &AppSettings,
    transcription: &str,
) -> PostProcessOutcome {
    if is_blank_transcription(transcription) {
        return PostProcessOutcome::Skipped;
    }

    if ends_as_question(transcription) {
        let words = question_words(transcription);
        if question_without_false_start(&words) == words {
            return PostProcessOutcome::Skipped;
        }
    }

    let provider = match settings.active_post_process_provider().cloned() {
        Some(provider) => provider,
        None => {
            debug!("Post-processing enabled but no provider is selected");
            return PostProcessOutcome::Failed;
        }
    };

    let model = settings
        .post_process_models
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    if model.trim().is_empty() {
        debug!(
            "Post-processing skipped because provider '{}' has no model configured",
            provider.id
        );
        return PostProcessOutcome::Failed;
    }

    let selected_prompt_id = match &settings.post_process_selected_prompt_id {
        Some(id) => id.clone(),
        None => {
            debug!("Post-processing skipped because no prompt is selected");
            return PostProcessOutcome::Failed;
        }
    };

    let prompt = match settings
        .post_process_prompts
        .iter()
        .find(|prompt| prompt.id == selected_prompt_id)
    {
        Some(prompt) => prompt.prompt.clone(),
        None => {
            debug!(
                "Post-processing skipped because prompt '{}' was not found",
                selected_prompt_id
            );
            return PostProcessOutcome::Failed;
        }
    };

    if prompt.trim().is_empty() {
        debug!("Post-processing skipped because the selected prompt is empty");
        return PostProcessOutcome::Failed;
    }

    debug!(
        "Starting LLM post-processing with provider '{}' (model: {})",
        provider.id, model
    );

    let api_key = settings
        .post_process_api_keys
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    // Ask these providers to skip reasoning/thinking — post-processing rarely
    // benefits from it and it adds seconds of latency. llm_client picks the
    // field the endpoint understands and retries without it if rejected.
    let disable_reasoning = matches!(provider.id.as_str(), "custom" | "openrouter");

    if provider.supports_structured_output {
        debug!("Using structured outputs for provider '{}'", provider.id);

        let system_prompt = build_system_prompt(&prompt);
        let user_content = transcription.to_string();

        // Handle Apple Intelligence separately since it uses native Swift APIs
        if provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            {
                // A synchronous FFI poll cannot be cancelled by a Tokio timeout.
                // Keep the permit until native generation actually exits, even
                // when the caller has cancelled or fallen back to Light.
                static NATIVE_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
                let Ok(permit) = NATIVE_SLOT.try_acquire() else {
                    return PostProcessOutcome::Failed;
                };
                let token_limit = model.trim().parse::<i32>().unwrap_or(0);
                let task = tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    if !apple_intelligence::check_apple_intelligence_availability() {
                        return Err("Apple Intelligence unavailable".to_string());
                    }
                    apple_intelligence::process_text_with_system_prompt(
                        &system_prompt,
                        &user_content,
                        token_limit,
                    )
                });
                let Ok(response) = task.await else {
                    return PostProcessOutcome::Failed;
                };
                return match response {
                    Ok(result) => {
                        if result.trim().is_empty() {
                            debug!("Apple Intelligence returned an empty response");
                            PostProcessOutcome::Failed
                        } else {
                            let result = strip_invisible_chars(&result);
                            debug!(
                                "Apple Intelligence post-processing succeeded. Output length: {} chars",
                                result.len()
                            );
                            PostProcessOutcome::Done(result)
                        }
                    }
                    Err(err) => {
                        error!("Apple Intelligence post-processing failed: {}", err);
                        PostProcessOutcome::Failed
                    }
                };
            }

            #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
            {
                debug!("Apple Intelligence provider selected on unsupported platform");
                return PostProcessOutcome::Failed;
            }
        }

        // Define JSON schema for transcription output
        let json_schema = serde_json::json!({
            "type": "object",
            "properties": {
                (TRANSCRIPTION_FIELD): {
                    "type": "string",
                    "description": "The cleaned and processed transcription text"
                }
            },
            "required": [TRANSCRIPTION_FIELD],
            "additionalProperties": false
        });

        match crate::llm_client::send_chat_completion_with_schema(
            &provider,
            api_key.clone(),
            &model,
            user_content,
            Some(system_prompt),
            Some(json_schema),
            disable_reasoning,
        )
        .await
        {
            Ok(Some(content)) => {
                // Parse the JSON response to extract the transcription field
                let content = strip_think_block(&content);
                match serde_json::from_str::<serde_json::Value>(content) {
                    Ok(json) => {
                        if let Some(transcription_value) =
                            json.get(TRANSCRIPTION_FIELD).and_then(|t| t.as_str())
                        {
                            let result = strip_invisible_chars(transcription_value);
                            debug!(
                                "Structured output post-processing succeeded for provider '{}'. Output length: {} chars",
                                provider.id,
                                result.len()
                            );
                            return PostProcessOutcome::Done(result);
                        } else {
                            error!("Structured output response missing 'transcription' field");
                            return PostProcessOutcome::Done(strip_invisible_chars(content));
                        }
                    }
                    Err(e) => {
                        error!(
                            "Failed to parse structured output JSON: {}. Returning raw content.",
                            e
                        );
                        return PostProcessOutcome::Done(strip_invisible_chars(content));
                    }
                }
            }
            Ok(None) => {
                error!("LLM API response has no content");
                return PostProcessOutcome::Failed;
            }
            Err(e) => {
                warn!(
                    "Structured output failed for provider '{}': {}. Falling back to legacy mode.",
                    provider.id, e
                );
                // Fall through to legacy mode below
            }
        }
    }

    // Legacy mode: Replace ${output} variable in the prompt with the actual text
    let processed_prompt = prompt.replace("${output}", transcription);
    debug!("Processed prompt length: {} chars", processed_prompt.len());

    let response = if provider.api_format == crate::settings::PostProcessApiFormat::OpenAi {
        crate::llm_client::send_chat_completion_with_schema(
            &provider,
            api_key,
            &model,
            transcription.to_string(),
            Some(build_system_prompt(&prompt)),
            None,
            disable_reasoning,
        )
        .await
    } else {
        crate::llm_client::send_chat_completion(
            &provider,
            api_key,
            &model,
            processed_prompt,
            disable_reasoning,
        )
        .await
    };
    match response {
        Ok(Some(content)) => {
            let content = strip_invisible_chars(strip_think_block(&content));
            debug!(
                "LLM post-processing succeeded for provider '{}'. Output length: {} chars",
                provider.id,
                content.len()
            );
            PostProcessOutcome::Done(content)
        }
        Ok(None) => {
            error!("LLM API response has no content");
            PostProcessOutcome::Failed
        }
        Err(e) => {
            error!(
                "LLM post-processing failed for provider '{}': {}. Keeping the input text.",
                provider.id, e
            );
            PostProcessOutcome::Failed
        }
    }
}

pub(crate) struct ProcessedTranscription {
    pub final_text: String,
    pub post_processed_text: Option<String>,
    pub post_process_prompt: Option<String>,
    /// `final_text` is the bare transcript because post-processing failed.
    pub post_process_failed: bool,
}

// An isolated "Didn't run" says nothing about who or what ran. Preserve
// such clauses verbatim instead of asking the model to infer a subject.
fn starts_negative(clause: &str) -> bool {
    let mut words = clause.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let first = first
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase()
        .replace('’', "'");
    const AUXILIARIES: &[&str] = &[
        "did", "does", "do", "was", "were", "could", "would", "should", "have", "has", "had", "is",
        "are", "will", "can",
    ];
    first.ends_with("n't")
        || matches!(first.as_str(), "never" | "cannot")
        || (AUXILIARIES.contains(&first.as_str())
            && words.next().is_some_and(|w| w.eq_ignore_ascii_case("not")))
}

// A second predicate can share the first subject ("we stayed and
// didn't go"). Count contractions and their expanded forms equally.
fn negative_count(text: &str) -> usize {
    text.split(|c: char| !c.is_alphabetic() && c != '\'' && c != '’')
        .filter(|word| {
            let word = word.trim_matches(['\'', '’']).to_ascii_lowercase();
            matches!(word.as_str(), "not" | "never" | "cannot" | "no")
                || word.ends_with("n't")
                || word.ends_with("n’t")
        })
        .count()
}

// Compare the people attached to explicit negatives, allowing grammar changes
// such as "we wasn't" -> "we weren't" and expansion of contractions.
fn negative_subjects(text: &str) -> Vec<String> {
    let mut subjects = Vec::new();
    for clause in text.split(CLAUSE_END) {
        let mut words = clause.split_whitespace();
        while let Some(word) = words.next() {
            let subject = word
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase();
            if matches!(
                subject.as_str(),
                "i" | "we" | "you" | "he" | "she" | "it" | "they"
            ) {
                let rest = words.clone().take(2).collect::<Vec<_>>().join(" ");
                if starts_negative(&rest) {
                    subjects.push(subject);
                }
            }
        }
    }
    subjects
}

// Keep the noun from the acoustic number check, but allow was/were agreement.
fn agreement_subjects(text: &str) -> Vec<String> {
    let words = question_words(text);
    words
        .windows(3)
        .filter(|w| w[0] == "the" && matches!(w[2].as_str(), "was" | "were"))
        .map(|w| w[1].clone())
        .collect()
}

const CLAUSE_END: [char; 7] = ['.', '?', '!', ';', ',', ':', '\n'];

async fn cleanup_preserving_fragments(
    settings: &AppSettings,
    original: &str,
) -> PostProcessOutcome {
    if !original.split(CLAUSE_END).any(starts_negative) {
        return post_process_transcription(settings, original).await;
    }

    // Edit contiguous complete passages together. The caller's single timeout
    // covers all passages. A failed edit falls back to the whole original.
    let mut result = String::new();
    let mut start = 0;
    let mut offset = 0;
    for part in original
        .split_inclusive(CLAUSE_END)
        .chain(std::iter::once(""))
    {
        let end = offset + part.len();
        if part.is_empty() || starts_negative(part) {
            let passage = &original[start..offset];
            if !passage.trim().is_empty() {
                match post_process_transcription(settings, passage.trim()).await {
                    PostProcessOutcome::Done(edit) => {
                        if is_blank_transcription(&edit) {
                            return PostProcessOutcome::Failed;
                        }
                        result.push_str(&passage[..passage.len() - passage.trim_start().len()]);
                        result.push_str(edit.trim());
                    }
                    PostProcessOutcome::Skipped => result.push_str(passage),
                    PostProcessOutcome::Failed => return PostProcessOutcome::Failed,
                }
            }
            result.push_str(part);
            start = end;
        }
        offset = end;
    }
    PostProcessOutcome::Done(result)
}

#[cfg(test)]
#[test]
fn smart_safety_corpus_rejects_unsafe_edits() {
    for line in include_str!("../../evaluations/cases.jsonl").lines() {
        let case: serde_json::Value = serde_json::from_str(line).unwrap();
        if let Some(edit) = case["unsafe"].as_str() {
            assert_eq!(
                validated_cleanup(case["input"].as_str().unwrap(), edit.into()),
                PostProcessOutcome::Failed,
                "{}",
                case["id"]
            );
        }
    }
    assert_eq!(
        validated_cleanup("We met.", "We met?".into()),
        PostProcessOutcome::Failed
    );
}

fn validated_cleanup(transcription: &str, text: String) -> PostProcessOutcome {
    let Some(text) = non_blank_post_processed_text(text) else {
        return PostProcessOutcome::Failed;
    };
    let fragments = |s: &str| {
        s.split(CLAUSE_END)
            .map(str::trim)
            .filter(|part| starts_negative(part))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    if !cleanup_text::preserves_details(transcription, &text)
        || fragments(transcription) != fragments(&text)
        || negative_count(transcription) != negative_count(&text)
        || negative_subjects(transcription) != negative_subjects(&text)
        || agreement_subjects(transcription) != agreement_subjects(&text)
    {
        return PostProcessOutcome::Failed;
    }
    let original = question_words(transcription);
    let wording = question_without_false_start(&original);
    // Internal question marks must stay at the same word boundary. Only a
    // final question can be inferred, and only from the original speech.
    let internal_questions = |input: &str| {
        input
            .trim_end()
            .match_indices(['?', '？', '؟'])
            .filter(|(at, mark)| at + mark.len() < input.trim_end().len())
            .map(|(at, _)| question_without_false_start(&question_words(&input[..at])).len())
            .collect::<Vec<_>>()
    };
    if internal_questions(transcription) != internal_questions(&text) {
        return PostProcessOutcome::Failed;
    }
    let explicit_statement = transcription
        .trim_end()
        .trim_end_matches(['"', '”', '’', '\'', ')', ']'])
        .ends_with(['.', '!', '。', '！', '…', ';', ':']);
    let spoken_question = !explicit_statement && transcription
        .rsplit(['.', '!', '?', '？', '؟', ':', ';', '—', '\n'])
        .find(|sentence| !sentence.trim().is_empty())
        .is_some_and(|sentence| {
            let words = question_words(sentence);
            let mut start = question_without_false_start(&words);
            if matches!(start, [a,b,..] if (a == "i" && b == "see") || (a == "just" && b == "checking")) {
                start = question_without_false_start(&start[2..]);
            }
            while matches!(
                start.first().map(String::as_str),
                Some(
                    "so" | "well"
                        | "and"
                        | "but"
                        | "then"
                        | "okay"
                        | "ok"
                        | "now"
                        | "hey"
                        | "please"
                        | "actually"
                        | "also"
                        | "anyway"
                        | "right"
                )
            ) {
                start = question_without_false_start(&start[1..]);
            }
            inferred_question(start, sentence)
        });
    let edited = question_words(&text);
    if ends_as_question(transcription) || spoken_question {
        if !ends_as_question(&text) || wording != edited {
            return PostProcessOutcome::Failed;
        }
    } else if ends_as_question(&text) {
        return PostProcessOutcome::Failed;
    } else if wording.windows(2).any(interrogative_opening) {
        // Without a sentence boundary an auxiliary may introduce any
        // subject, including a name. Allow punctuation and agreement
        // fixes, but never let a rewrite replace the possible question.
        let same_words = wording.len() == edited.len()
            && wording.iter().zip(&edited).all(|(a, b)| {
                a == b || matches!((a.as_str(), b.as_str()), ("was", "were") | ("were", "was"))
            });
        if !same_words {
            return PostProcessOutcome::Failed;
        }
    }
    PostProcessOutcome::Done(text)
}

// A fixed decoder hint is not a guarantee. Check scripts independently so
// a short foreign phrase cannot hide inside a longer English result.
fn reject_english_output(text: &str) -> bool {
    static OTHER_SCRIPT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"[\p{L}&&[^\p{Latin}\p{Common}\p{Inherited}]]").unwrap()
    });
    static ONLY_FILLERS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^[\s\p{P}]*((?:mm+|hm+|um+|uh+(?:-huh)?|ah+|erm+)\b[\s\p{P}]*)+$")
            .unwrap()
    });
    text.trim().is_empty()
        || ONLY_FILLERS.is_match(text)
        || OTHER_SCRIPT.is_match(text)
        || whatlang::detect(text).is_some_and(|info| {
            // The stricter filler-removal threshold misses ordinary Spanish
            // sentences. Leave ambiguous names and short commands alone.
            info.lang() != whatlang::Lang::Eng && info.confidence() >= 0.6
        })
}

async fn process_live_output(
    settings: &AppSettings,
    transcription: &str,
    mode: Cleanup,
    language: Option<&str>,
) -> ProcessedTranscription {
    let english =
        crate::managers::model::canonical_language_code(&settings.selected_language) == "en";
    if english && reject_english_output(transcription) {
        return ProcessedTranscription {
            final_text: String::new(),
            post_processed_text: None,
            post_process_prompt: None,
            post_process_failed: false,
        };
    }
    if mode == Cleanup::Original {
        return process_output(settings, transcription, mode, LIVE_CLEANUP_TIMEOUT).await;
    }
    let draft = cleanup_text::light_for_language(transcription, language);
    let mut result = ProcessedTranscription {
        post_processed_text: (draft != transcription).then(|| draft.clone()),
        final_text: draft,
        post_process_prompt: None,
        post_process_failed: false,
    };
    if mode == Cleanup::Smart {
        let started = Instant::now();
        if !automatic_cleanup_ready(settings).await {
            result.post_process_failed = true;
        } else if let Some(remaining) =
            cleanup_text::remaining_budget(LIVE_CLEANUP_TIMEOUT, started.elapsed())
        {
            let refined = process_output(settings, &result.final_text, mode, remaining).await;
            let rejected = english && reject_english_output(&refined.final_text);
            if rejected || started.elapsed() >= LIVE_CLEANUP_TIMEOUT {
                result.post_process_failed = true;
            } else if refined.post_processed_text.is_some() {
                return refined;
            } else {
                // A skipped question is intentional. A failed edit needs a notice.
                result.post_process_failed = refined.post_process_failed;
            }
        } else {
            result.post_process_failed = true;
        }
    }
    result
}

// File transcription and retries keep their existing explicit bypass option.
pub(crate) async fn process_transcription_output(
    app: &AppHandle,
    transcription: &str,
    post_process: bool,
    cleanup_timeout: Duration,
) -> ProcessedTranscription {
    let mode = if post_process {
        Cleanup::Smart
    } else {
        Cleanup::Original
    };
    process_output(&get_settings(app), transcription, mode, cleanup_timeout).await
}

async fn process_output(
    settings: &AppSettings,
    transcription: &str,
    mode: Cleanup,
    cleanup_timeout: Duration,
) -> ProcessedTranscription {
    let mut final_text = transcription.to_string();
    let mut post_processed_text: Option<String> = None;
    let mut post_process_prompt: Option<String> = None;
    let mut post_process_failed = false;

    if mode == Cleanup::Smart {
        let draft = cleanup_text::resolve_correction(transcription);
        // A reply that's blank once cleaned is no better than none.
        let outcome = match tokio::time::timeout(
            cleanup_timeout,
            cleanup_preserving_fragments(settings, &draft),
        )
        .await
        {
            Ok(PostProcessOutcome::Done(text)) => validated_cleanup(&draft, text),
            Ok(outcome) => outcome,
            Err(_) => {
                warn!(
                    "Post-processing timed out after {:?}; keeping the input text",
                    cleanup_timeout
                );
                PostProcessOutcome::Failed
            }
        };
        match outcome {
            PostProcessOutcome::Skipped => {}
            PostProcessOutcome::Failed => post_process_failed = true,
            PostProcessOutcome::Done(processed_text) => {
                post_processed_text = Some(processed_text.clone());
                final_text = processed_text;

                if let Some(prompt_id) = &settings.post_process_selected_prompt_id {
                    if let Some(prompt) = settings
                        .post_process_prompts
                        .iter()
                        .find(|prompt| &prompt.id == prompt_id)
                    {
                        post_process_prompt = Some(prompt.prompt.clone());
                    }
                }
            }
        }
    }

    ProcessedTranscription {
        final_text,
        post_processed_text,
        post_process_prompt,
        post_process_failed,
    }
}

/// Cleanup is selected at stop (including a mid-take upgrade). The sink
/// already chose whether to enhance at start, independently of cleanup.
struct DictationRoute {
    mode: Cleanup,
    retain_recording: bool,
}

#[tokio::test]
async fn cancellation_never_leaves_unindexed_audio() {
    let dir = tempfile::tempdir().unwrap();
    for during_asr in [true, false] {
        let cancelled = std::cell::Cell::new(false);
        let route = DictationRoute::new("transcribe", false, true);
        let outcome = route
            .recognize(
                (vec![0.5; 512], None),
                || cancelled.get(),
                |samples| {
                    PendingWav::save(dir.path(), samples, || panic!("unexpected cleanup failure"))
                },
                |_| {
                    cancelled.set(during_asr);
                    Err(anyhow::anyhow!("test"))
                },
            )
            .await;
        assert_eq!(outcome.is_none(), during_asr);
        // Dropping the result before committing history simulates Escape during cleanup.
        drop(outcome);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[tokio::test]
async fn failed_unindexed_cleanup_reports_pending() {
    let dir = tempfile::tempdir().unwrap();
    let warned = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let signal = warned.clone();
    let wav = PendingWav::save(dir.path(), vec![0.5; 512], move || {
        signal.store(true, std::sync::atomic::Ordering::Release)
    })
    .await
    .unwrap();
    std::fs::remove_file(wav.path.with_extension("wav.pending")).unwrap();
    drop(wav);
    assert!(warned.load(std::sync::atomic::Ordering::Acquire));
}

// A canceled take must never silently leave a recording outside history retention.
struct PendingWav {
    cleanup_failed: Box<dyn Fn() + Send>,
    path: std::path::PathBuf,
    name: String,
}

impl PendingWav {
    fn save(
        dir: &std::path::Path,
        samples: Vec<f32>,
        cleanup_failed: impl Fn() + Send + 'static,
    ) -> impl Future<Output = Option<Self>> {
        let name = format!("whisperpace-{}.wav", chrono::Utc::now().timestamp_micros());
        let path = dir.join(&name);
        let task = tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<Self> {
            // Only remove a file this take actually created.
            crate::managers::history::verify_recordings_dir(path.parent().unwrap())?;
            std::fs::File::create_new(&path)?;
            let pending = Self {
                path,
                name,
                cleanup_failed: Box::new(cleanup_failed),
            };
            crate::managers::history::track_pending(&pending.path)?;
            crate::audio_toolkit::save_wav_file(&pending.path, &samples)?;
            crate::audio_toolkit::verify_wav_file(&pending.path, samples.len())?;
            Ok(pending)
        });
        async move {
            match task.await {
                Ok(Ok(pending)) => Some(pending),
                _ => {
                    error!("Recording write or verification failed");
                    None
                }
            }
        }
    }

    fn index<T>(mut self, insert: impl FnOnce(String) -> anyhow::Result<T>) -> Option<T> {
        match insert(self.name.clone()) {
            Ok(entry) => {
                self.name.clear();
                Some(entry)
            }
            Err(_) => {
                error!("Failed to save history entry");
                None
            }
        }
    }
}

impl Drop for PendingWav {
    fn drop(&mut self) {
        if !self.name.is_empty() && crate::managers::history::discard_pending(&self.path).is_err() {
            (self.cleanup_failed)();
            error!("Could not remove unindexed recording");
        }
    }
}

impl DictationRoute {
    fn new(binding: &str, upgraded: bool, retain_recording: bool) -> Self {
        Self {
            mode: cleanup_text::for_binding(binding, upgraded),
            retain_recording,
        }
    }

    async fn recognize<W: Future>(
        &self,
        (samples, enhanced): (Vec<f32>, Option<Vec<f32>>),
        cancelled: impl Fn() -> bool,
        start_save: impl FnOnce(Vec<f32>) -> W,
        recognize: impl FnOnce(Vec<f32>) -> anyhow::Result<Transcription>,
    ) -> Option<(anyhow::Result<Transcription>, W::Output)>
    where
        W::Output: Default,
    {
        if cancelled() {
            return None;
        }
        // Only the original goes to disk. Start the write concurrently with
        // recognition, and drain it even if cancellation arrives during ASR.
        let saving = self.retain_recording.then(|| start_save(samples.clone()));
        let result = recognize(enhanced.unwrap_or(samples));
        let saved = match saving {
            Some(write) => write.await,
            None => W::Output::default(),
        };
        (!cancelled()).then_some((result, saved))
    }
}

#[cfg(any(target_os = "macos", test))]
fn verified_recording_target<T>(target: Option<T>) -> Result<T, String> {
    target.ok_or_else(|| "No verified editable field at recording start".to_owned())
}

impl ShortcutAction for TranscribeAction {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut: &str) {
        self.start_at(app, binding_id, shortcut, None, false);
    }

    fn start_at(
        &self,
        app: &AppHandle,
        binding_id: &str,
        _shortcut: &str,
        pressed: Option<Instant>,
        queued: bool,
    ) {
        let start_time = Instant::now();
        debug!("TranscribeAction::start called for binding: {}", binding_id);

        #[cfg(target_os = "macos")]
        if !FocusedField::accessibility_granted() {
            notices::raise(
                app,
                Notice::new(NoticeCode::AccessibilityRequired, NoticeSource::Dictation),
            );
            return;
        }

        // Load model in the background
        let tm = app.state::<Arc<TranscriptionManager>>();
        let rm = app.state::<Arc<AudioRecordingManager>>();

        // Load ASR model and VAD model in parallel
        let kickoff_started = Instant::now();
        // An empty selection has nothing to load; the check below says so.
        let selected_model = get_settings(app).selected_model;
        let load_started = !selected_model.is_empty() && tm.initiate_model_load(true);
        let rm_clone = Arc::clone(&rm);
        std::thread::spawn(move || {
            if let Err(e) = rm_clone.preload_vad() {
                debug!("VAD pre-load failed: {}", e);
            }
        });
        let kickoff_elapsed = kickoff_started.elapsed();

        // Don't open the mic if nothing can transcribe the recording. A load
        // started above reports its own failure; one already running doesn't.
        if !tm.is_model_loaded() {
            if selected_model.is_empty() {
                warn!("Not starting recording: no model is selected");
                tm.raise_no_model_selected();
                return;
            }
            if let Err(e) = app
                .state::<Arc<ModelManager>>()
                .get_model_path(&selected_model)
            {
                warn!("Not starting recording: no model can transcribe it ({})", e);
                if !load_started {
                    tm.raise_model_load_failed(&selected_model, &e);
                }
                return;
            }
        }

        let binding_id = binding_id.to_string();
        RECORDING_SESSION.fetch_add(1, Ordering::SeqCst);
        crate::dictation_session::begin(app, recording_session());
        // Snapshot the destination before showing our own overlay.
        #[cfg(target_os = "macos")]
        if let Ok(mut target) = RECORDING_TARGET.lock() {
            *target = FocusedField::capture(rm.paste_guard());
        }
        // Get the microphone mode to determine audio feedback timing
        let plan_started = Instant::now();
        let settings = get_settings(app);
        let is_always_on = settings.always_on_microphone;

        let selected_model_info = app
            .state::<Arc<ModelManager>>()
            .get_model_info(&settings.selected_model);

        // Use the app-facing model capability as the single pre-recording source
        // for live streaming decisions. Unknown support is represented as false
        // until the model registry is updated by discovery or runtime load.
        // Filtering requires the entire take, including the loudness of later phrases.
        let noise_reduction = cfg!(target_os = "macos") && settings.noise_reduction;
        let model_supports_streaming = !noise_reduction
            && selected_model_info
                .as_ref()
                .map(|m| m.supports_streaming)
                .unwrap_or(false);
        // Sizing the overlay follows the same advertised capability. A model that
        // doesn't stream (or whose capability is not known yet) gets the compact
        // pill instead of an oversized transparent live window.
        let overlay_started = Instant::now();
        let with_ai = cleanup_text::for_binding(&binding_id, false) == Cleanup::Smart;
        match settings.overlay_style {
            OverlayStyle::Live if model_supports_streaming => {
                utils::show_streaming_overlay(app, with_ai)
            }
            OverlayStyle::Live | OverlayStyle::Minimal => show_recording_overlay(app, with_ai),
            OverlayStyle::None => {} // show_overlay_state no-ops on None anyway
        }
        let overlay_elapsed = overlay_started.elapsed();
        let vad_policy = if !settings.vad_enabled {
            VadPolicy::Disabled
        } else if model_supports_streaming {
            VadPolicy::Streaming
        } else {
            VadPolicy::Offline
        };
        // Before the model loads, whether it keeps its accuracy on long audio
        // is unknown, so assume not: the worker decides again with the loaded
        // model, and a wrong guess costs only an idle worker.
        let expected_model = ModelTraits {
            streaming: model_supports_streaming,
            long_form: false,
        };
        if !noise_reduction
            && live_decode(expected_model, settings.long_form_chunking) != LiveDecode::None
        {
            tm.start_stream();
        }
        let plan_elapsed = plan_started.elapsed() - overlay_elapsed;

        let tray_started = Instant::now();
        set_tray_state(app, TrayIconState::Recording);
        let tray_elapsed = tray_started.elapsed();

        // Everything above runs before capture can begin, so each span here is
        // added keypress->capture latency.
        debug!(
            "start-path pre-recording steps: model_kickoff={:?} tray={:?} settings+stream_plan={:?} overlay={:?}",
            kickoff_elapsed,
            tray_elapsed,
            plan_elapsed,
            overlay_elapsed
        );
        debug!("Microphone mode - always_on: {}", is_always_on);

        let mut recording_error: Option<anyhow::Error> = None;
        let recording_start_time = Instant::now();
        match rm.try_start_recording(&binding_id, vad_policy, noise_reduction, pressed, queued) {
            Ok(readiness) => {
                debug!(
                    "Recording request accepted in {:?}; waiting for first microphone samples",
                    recording_start_time.elapsed()
                );
                let generation = readiness.generation();
                let app_clone = app.clone();
                let rm_clone = Arc::clone(&rm);
                std::thread::spawn(move || {
                    if !readiness.wait() {
                        debug!("Microphone readiness wait ended without receiving samples");
                        return;
                    }

                    // Development-only preview hook for evaluating the brief
                    // arming animation on hardware that normally starts too fast
                    // to make it visible.
                    #[cfg(debug_assertions)]
                    if let Ok(delay_ms) = std::env::var("HANDY_DEBUG_MIC_READY_DELAY_MS")
                        .unwrap_or_default()
                        .parse::<u64>()
                    {
                        let delay_ms = delay_ms.min(10_000);
                        if delay_ms > 0 {
                            debug!("Delaying microphone-ready cue by {delay_ms}ms for UI preview");
                            std::thread::sleep(Duration::from_millis(delay_ms));
                        }
                    }

                    if !rm_clone.is_recording_readiness_current(generation) {
                        debug!("Microphone became ready for an inactive recording");
                        return;
                    }

                    debug!(
                        "Microphone ready after {} ms",
                        start_time.elapsed().as_millis()
                    );
                    utils::emit_recording_ready(&app_clone);

                    // The start chime is a readiness cue, so it must follow the
                    // first real input callback rather than Stream::play() or a
                    // fixed delay. The helper returns immediately when feedback
                    // is disabled; mute still follows the same readiness point.
                    if rm_clone.is_recording_readiness_current(generation) {
                        play_feedback_sound_blocking(&app_clone, SoundType::Start);
                    }
                    if rm_clone.is_recording_readiness_current(generation) {
                        rm_clone.apply_mute();
                    }
                });
            }
            Err(e) => {
                debug!("Failed to start recording: {}", e);
                recording_error = Some(e);
            }
        }

        if recording_error.is_none() {
            // Dynamically register the cancel shortcut in a separate task to avoid deadlock
            shortcut::register_cancel_shortcut(app);
        } else {
            // Starting failed (for example due to blocked microphone permissions).
            // Revert UI state so we don't stay stuck in the recording overlay.
            tm.cancel_stream();
            set_tray_state(app, TrayIconState::Idle);
            if let Some(err) = recording_error {
                notices::raise(
                    app,
                    Notice::new(recording_notice_code(&err), NoticeSource::Dictation)
                        .with_detail(format!("{err:#}")),
                );
            }
        }

        debug!(
            "TranscribeAction::start completed in {:?}",
            start_time.elapsed()
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, _shortcut_str: &str) {
        // Prevent a slow microphone from emitting a ready event or start chime
        // after the user has already requested stop.
        app.state::<Arc<AudioRecordingManager>>()
            .invalidate_recording_readiness();

        // Unregister the cancel shortcut when transcription stops
        shortcut::unregister_cancel_shortcut(app);

        let stop_time = Instant::now();
        let session = recording_session();
        #[cfg(target_os = "macos")]
        let target = RECORDING_TARGET
            .lock()
            .ok()
            .and_then(|mut target| target.take());
        debug!("TranscribeAction::stop called for binding: {}", binding_id);

        let ah = app.clone();
        let rm = Arc::clone(&app.state::<Arc<AudioRecordingManager>>());
        let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
        let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());

        set_tray_state(app, TrayIconState::Transcribing);
        // Stop should give immediate visual feedback. Live streaming can keep
        // the larger panel, but it still switches from listening to a working
        // spinner while the stream finalizes. Non-streaming paths use the
        // compact transcribing pill (None no-ops in show_*).
        let settings = get_settings(app);
        let style = settings.overlay_style;
        // Capture this before finalizing the stream so every later working state
        // targets the same overlay that was shown for this transcription.
        let preview_session = recording_session();
        // A very short recording can finish while the decoder is still loading.
        let use_streaming_overlay = should_use_streaming_overlay(
            style,
            tm.is_streaming() || crate::overlay::live_showing(),
        );
        if use_streaming_overlay {
            tm.emit_stream_working(StreamWorkKind::Transcribing);
        } else {
            show_transcribing_overlay(app);
        }

        // Unmute before playing audio feedback so the stop sound is audible
        rm.remove_mute();

        // Play audio feedback for recording stop
        play_feedback_sound(app, SoundType::Stop);

        let binding_id = binding_id.to_string(); // Clone binding_id for the async task
        let upgraded = crate::transcription_coordinator::upgraded_to_smart(app);
        let cancel_generation = rm.cancel_generation();
        let stopping = rm.begin_stop(&binding_id);
        // Only the final stop enters the transcription queue.
        let turn = SEGMENTS.lock().unwrap().enqueue();

        tauri::async_runtime::spawn(async move {
            let _guard = FinishGuard(ah.clone(), Arc::clone(&tm));
            debug!(
                "Starting async transcription task for binding: {}",
                binding_id
            );

            let stop_recording_time = Instant::now();
            let stopped = stopping.and_then(|prior| rm.stop_recording(prior, cancel_generation));

            let _turn = turn.await;
            if let Some(((samples, enhanced), interrupted, input_silent)) = stopped {
                debug!(
                    "Recording stopped and samples retrieved in {:?}, sample count: {}",
                    stop_recording_time.elapsed(),
                    samples.len()
                );

                if rm.was_cancelled_since(cancel_generation) {
                    debug!("Transcription operation cancelled after recording stop");
                    tm.cancel_stream();
                    finish_session_ui(&ah, session, None);
                    return;
                }

                if samples.is_empty() {
                    debug!("Recording produced no audio samples; skipping persistence");
                    // Tear down any streaming worker so its channel doesn't leak
                    // and block the next start_stream.
                    tm.cancel_stream();
                    finish_without_text(&ah, session, input_silent, interrupted, 0, stop_time);
                } else {
                    // Persist WAV only when history retention is enabled.
                    let sample_count = samples.len();
                    let route = DictationRoute::new(
                        &binding_id,
                        upgraded,
                        get_settings(&ah).retains_recordings(),
                    );
                    let mode = route.mode;
                    let post_process = mode == Cleanup::Smart;
                    let transcription_time = Instant::now();
                    let Some((transcription_result, wav_saved)) = route
                        .recognize(
                            (samples, enhanced),
                            || rm.was_cancelled_since(cancel_generation),
                            |samples| {
                                let history = hm.clone();
                                PendingWav::save(hm.recordings_dir(), samples, move || {
                                    history.report_cleanup_pending()
                                })
                            },
                            |audio| tm.transcribe_recording(audio),
                        )
                        .await
                    else {
                        debug!("Transcription operation cancelled before output handling");
                        finish_session_ui(&ah, session, None);
                        return;
                    };

                    match transcription_result {
                        Ok(Transcription {
                            text: transcription,
                            language,
                        }) => {
                            debug!(
                                "Transcription completed in {:?}: '{}'",
                                transcription_time.elapsed(),
                                utils::redact_text(&transcription)
                            );

                            if live_ending_allowed(
                                use_streaming_overlay,
                                preview_session,
                                recording_session(),
                                &transcription,
                            ) && crate::overlay::allows_transcript(preview_session)
                                && !rm.was_cancelled_since(cancel_generation)
                            {
                                use tauri::Emitter;
                                let _ = ah.emit_to("recording_overlay", "live-ending",
                                    serde_json::json!({"session": preview_session,"text": &transcription}));
                            }

                            if mode != Cleanup::Original
                                && recording_session() == session
                                && !rm.was_cancelled_since(cancel_generation)
                            {
                                if use_streaming_overlay {
                                    tm.emit_stream_working(StreamWorkKind::Polishing);
                                } else {
                                    show_processing_overlay(&ah);
                                }
                            }
                            let Some(processed) = complete_unless_cancelled(
                                process_live_output(
                                    &settings,
                                    &transcription,
                                    mode,
                                    language
                                        .as_ref()
                                        .and_then(|decision| decision.language.as_deref()),
                                ),
                                || rm.was_cancelled_since(cancel_generation),
                            )
                            .await
                            else {
                                debug!("Transcription operation cancelled during output handling");
                                finish_session_ui(&ah, session, None);
                                return;
                            };

                            if rm.was_cancelled_since(cancel_generation) {
                                debug!("Transcription operation cancelled before paste");
                                finish_session_ui(&ah, session, None);
                                return;
                            }

                            let saved_take = wav_saved
                                .filter(|_| get_settings(&ah).retains_recordings())
                                .and_then(|wav| {
                                    wav.index(|file_name| {
                                        hm.save_entry(
                                            file_name,
                                            transcription,
                                            post_process,
                                            processed.post_processed_text.clone(),
                                            processed.post_process_prompt.clone(),
                                            language,
                                        )
                                    })
                                })
                                .map(|entry| (entry.id, entry.file_name));
                            #[cfg(not(target_os = "macos"))]
                            drop(saved_take);

                            let final_text = processed.final_text;

                            if final_text.is_empty() {
                                finish_without_text(
                                    &ah,
                                    session,
                                    input_silent,
                                    interrupted,
                                    sample_count,
                                    stop_time,
                                );
                            } else {
                                let ah_clone = ah.clone();

                                let post_process_failed = processed.post_process_failed;
                                let rm_for_paste = Arc::clone(&rm);
                                // Off the main thread: paste sleeps between steps, and a
                                // paste into WhisperPace's own windows needs the main thread free.
                                std::thread::Builder::new()
                                    .name("paste".into())
                                    .spawn(move || {
                                        if rm_for_paste.was_cancelled_since(cancel_generation) {
                                            debug!(
                                                "Transcription operation cancelled before paste"
                                            );
                                            finish_session_ui(&ah_clone, session, None);
                                            return;
                                        }

                                        #[cfg(target_os = "macos")]
                                        let recover = || {
                                            let (id, file_name) = saved_take?;
                                            if recording_session() != preview_session
                                                || !get_settings(&ah_clone).retains_recordings()
                                            {
                                                return None;
                                            }
                                            hm.recovery_text(id, &file_name).ok().flatten()
                                        };
                                        let (outcome, notice) = deliver_draft(
                                            &ah_clone,
                                            session,
                                            interrupted,
                                            final_text,
                                            post_process_failed,
                                            #[cfg(target_os = "macos")]
                                            target,
                                            #[cfg(target_os = "macos")]
                                            recover,
                                            || rm_for_paste.was_cancelled_since(cancel_generation),
                                        );
                                        if rm_for_paste.was_cancelled_since(cancel_generation) {
                                            return;
                                        }
                                        finish_session_ui(&ah_clone, session, notice);
                                        emit_transcription_complete(
                                            &ah_clone,
                                            session,
                                            outcome,
                                            sample_count,
                                            stop_time,
                                        );
                                    })
                                    .map(|_| ())
                                    .unwrap_or_else(|e| {
                                        error!("Failed to start the paste thread: {:?}", e);
                                        finish_session_ui(&ah, session, None);
                                        emit_transcription_complete(
                                            &ah,
                                            session,
                                            TranscriptionOutcome::Failed,
                                            sample_count,
                                            stop_time,
                                        );
                                    });
                            }
                        }
                        Err(err) => {
                            if rm.was_cancelled_since(cancel_generation) {
                                debug!(
                                    "Transcription operation cancelled after transcription error"
                                );
                                finish_session_ui(&ah, session, None);
                                return;
                            }

                            error!("Transcription failed: {}", err);
                            finish_session_ui(
                                &ah,
                                session,
                                Some(
                                    Notice::new(
                                        NoticeCode::TranscriptionFailed,
                                        NoticeSource::Dictation,
                                    )
                                    .with_detail(err.to_string()),
                                ),
                            );
                            // Save entry with empty text so user can retry
                            if let Some(wav) =
                                wav_saved.filter(|_| get_settings(&ah).retains_recordings())
                            {
                                wav.index(|file_name| {
                                    hm.save_entry(
                                        file_name,
                                        String::new(),
                                        post_process,
                                        None,
                                        None,
                                        None,
                                    )
                                });
                            }
                            emit_transcription_complete(
                                &ah,
                                session,
                                TranscriptionOutcome::Failed,
                                sample_count,
                                stop_time,
                            );
                        }
                    }
                }
            } else {
                debug!("No samples retrieved from recording stop");
                // Tear down any streaming worker so its channel doesn't leak.
                tm.cancel_stream();
                finish_session_ui(&ah, session, None);
                if !rm.was_cancelled_since(cancel_generation) {
                    emit_transcription_complete(
                        &ah,
                        session,
                        TranscriptionOutcome::Empty,
                        0,
                        stop_time,
                    );
                }
            }
        });

        debug!(
            "TranscribeAction::stop completed in {:?}",
            stop_time.elapsed()
        );
    }
}

// Cancel Action
struct CancelAction;

impl ShortcutAction for CancelAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        utils::cancel_current_operation(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        // Nothing to do on stop for cancel
    }
}

// Test Action
struct TestAction;

impl ShortcutAction for TestAction {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Started - {} (App: {})", // Changed "Pressed" to "Started" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Stopped - {} (App: {})", // Changed "Released" to "Stopped" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }
}

// Static Action Map
pub static ACTION_MAP: Lazy<HashMap<String, Arc<dyn ShortcutAction>>> = Lazy::new(|| {
    let mut map = HashMap::new();
    map.insert(
        "transcribe".to_string(),
        Arc::new(TranscribeAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "transcribe_raw".to_string(),
        Arc::new(TranscribeAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "transcribe_raw_external".to_string(),
        Arc::new(TranscribeAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "transcribe_with_post_process".to_string(),
        Arc::new(TranscribeAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "cancel".to_string(),
        Arc::new(CancelAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "test".to_string(),
        Arc::new(TestAction) as Arc<dyn ShortcutAction>,
    );
    map
});

#[cfg(test)]
mod tests {
    #[test]
    fn cleanup_preserves_negatives_after_conjunctions() {
        let speech = "We wasn't ready, so we didn't went to the meeting.";
        for edit in [
            "We weren't ready, so we went to the meeting.",
            "We weren't ready, so they didn't go to the meeting.",
        ] {
            assert_eq!(
                super::validated_cleanup(speech, edit.into()),
                PostProcessOutcome::Failed
            );
        }
        let safe = "We weren't ready, so we did not go to the meeting.";
        assert_eq!(
            super::validated_cleanup(speech, safe.into()),
            PostProcessOutcome::Done(safe.into())
        );
    }

    #[test]
    fn cleanup_preserves_shared_subject_negatives() {
        let speech = "We wasn't ready and didn't go.";
        let safe = "We weren't ready and did not go.";
        assert_eq!(
            super::validated_cleanup(speech, "We weren't ready and went.".into()),
            PostProcessOutcome::Failed
        );
        assert_eq!(
            super::validated_cleanup(speech, safe.into()),
            PostProcessOutcome::Done(safe.into())
        );
    }

    #[test]
    fn cleanup_preserves_noun_number() {
        let speech = "The tests was slow. Didn't finish.";
        let singular = "The test was slow. Didn't finish.";
        let plural = "The tests were slow. Didn't finish.";
        for (input, edit) in [(speech, singular), (singular, plural)] {
            assert_eq!(
                super::validated_cleanup(input, edit.into()),
                PostProcessOutcome::Failed
            );
        }
        assert_eq!(
            super::validated_cleanup(speech, plural.into()),
            PostProcessOutcome::Done(plural.into())
        );
    }

    #[test]
    fn dictation_fix_keeps_explicit_subject_and_negation() {
        for edit in ["He didn't go.", "She went."] {
            assert_eq!(
                super::validated_cleanup("She didn't went.", edit.into()),
                PostProcessOutcome::Failed
            );
        }
        assert_eq!(
            super::validated_cleanup("She didn't went.", "She didn't go.".into()),
            PostProcessOutcome::Done("She didn't go.".into())
        );
    }

    #[test]
    fn dictation_fix_edits_around_fragments() {
        let url = serve_once(r#"{"choices":[{"message":{"content":"The tests were slow."}}]}"#);
        let outcome = tauri::async_runtime::block_on(super::cleanup_preserving_fragments(
            &post_process_settings(&url),
            "The tests was slow. Didn’t finish. Didn't see.",
        ));
        assert_eq!(
            outcome,
            PostProcessOutcome::Done("The tests were slow. Didn’t finish. Didn't see.".into())
        );
    }

    #[test]
    fn dictation_fix_no_invented_subjects() {
        let original = "The tests was slow. Didn't finish. Didn't see.";
        assert_eq!(
            super::validated_cleanup(
                original,
                "The tests were slow. It didn't finish. I didn't see it.".into()
            ),
            PostProcessOutcome::Failed
        );
        let safe = "The tests were slow. Didn't finish. Didn't see.";
        assert_eq!(
            super::validated_cleanup(original, safe.into()),
            PostProcessOutcome::Done(safe.into())
        );
    }

    use super::{
        complete_unless_cancelled, is_blank_transcription, non_blank_post_processed_text,
        post_process_transcription, should_use_streaming_overlay, strip_invisible_chars,
        strip_think_block, PostProcessOutcome,
    };
    use crate::settings::{get_default_settings, AppSettings, OverlayStyle};
    use std::future;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    /// Settings that run unstructured post-processing against `base_url`.
    fn post_process_settings(base_url: &str) -> AppSettings {
        let mut settings = get_default_settings();
        let provider = settings
            .post_process_providers
            .iter_mut()
            .find(|provider| provider.id == settings.post_process_provider_id)
            .expect("the default provider exists");
        provider.base_url = base_url.to_string();
        provider.supports_structured_output = false;
        let provider_id = provider.id.clone();
        settings
            .post_process_models
            .insert(provider_id, "model".to_string());
        settings.post_process_selected_prompt_id =
            settings.post_process_prompts.first().map(|p| p.id.clone());
        settings
    }

    /// Answers one chat completion request with `body`, and returns its URL.
    fn serve_once(body: &'static str) -> String {
        serve_responses(vec![body])
    }

    fn serve_responses(bodies: Vec<&'static str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for body in bodies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 8192];
                let _ = stream.read(&mut request);
                let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        format!("http://{address}")
    }

    fn run_post_process(settings: &AppSettings, transcription: &str) -> PostProcessOutcome {
        tauri::async_runtime::block_on(post_process_transcription(settings, transcription))
    }

    #[test]
    fn blank_speech_is_skipped_but_missing_setup_failed() {
        let settings = post_process_settings("http://127.0.0.1:1");
        assert_eq!(
            run_post_process(&settings, "  "),
            PostProcessOutcome::Skipped
        );

        let mut settings = post_process_settings("http://127.0.0.1:1");
        settings.post_process_models.clear();
        assert_eq!(
            run_post_process(&settings, "hello"),
            PostProcessOutcome::Failed
        );
    }

    #[test]
    fn cleanup_accepts_edited_questions_and_rejects_answers_without_a_question_mark() {
        let transcript = "Um can you explain tides?";
        assert_eq!(
            super::validated_cleanup(transcript, "The moon causes tides.".into()),
            PostProcessOutcome::Failed
        );
        assert_eq!(
            super::validated_cleanup(transcript, "Can you explain tides?".into()),
            PostProcessOutcome::Done("Can you explain tides?".into())
        );
    }

    #[test]
    fn embedded_question_with_named_subject_rejects_answer() {
        assert_eq!(
            super::validated_cleanup("I see does Maya play chess", "Maya plays chess.".into()),
            PostProcessOutcome::Failed
        );
    }

    #[test]
    fn cleanup_does_not_turn_statements_into_questions() {
        for (spoken, edit) in [
            (
                "What is needed is more time",
                "What is needed is more time?",
            ),
            (
                "When Will arrives, start the meeting",
                "When Will arrives, start the meeting?",
            ),
            (
                "What is missing will arrive tomorrow",
                "What is missing will arrive tomorrow?",
            ),
            (
                "When Will arrives start the meeting",
                "When Will arrives start the meeting?",
            ),
            (
                "What does matter is the result",
                "What does matter is the result?",
            ),
            (
                "What is available depends on timing",
                "What is available depends on timing?",
            ),
            (
                "When the meeting ends, we will send the report.",
                "When the meeting ends, we will send the report?",
            ),
            ("What we need is time.", "What we need is time?"),
            ("Please do the deployment.", "Please do the deployment?"),
            ("Will approved the release.", "Will approved the release?"),
            ("What we need is time", "What we need is time?"),
            ("Please do the deployment", "Please do the deployment?"),
            (
                "When the meeting ends we will send it",
                "When the meeting ends we will send it?",
            ),
            ("Will approved the release", "Will approved the release?"),
            ("Can you send it.", "Can you send it?"),
            ("The release is approved.", "The release is approved?"),
            ("Maya can ship today", "Maya can ship today?"),
            (
                "The release is approved. We can ship.",
                "The release is approved? We can ship.",
            ),
            (
                "What changed? The release is approved.",
                "What changed? The release is approved?",
            ),
        ] {
            assert_eq!(
                super::validated_cleanup(spoken, edit.into()),
                PostProcessOutcome::Failed,
                "{edit}"
            );
        }
    }

    #[test]
    fn unpunctuated_questions_reject_answers_but_allow_cleanup() {
        for (spoken, clean) in [
            ("Um can you explain chess", "Can you explain chess?"),
            ("how how does chess work", "How does chess work?"),
            ("Is Maya running", "Is Maya running?"),
            ("what is chess", "What is chess?"),
            ("when does it start", "When does it start?"),
            ("where are they", "Where are they?"),
            (
                "I see can you explain chess",
                "I see, can you explain chess?",
            ),
            (
                "Just checking does Maya play chess",
                "Just checking, does Maya play chess?",
            ),
            ("So how does chess work", "So how does chess work?"),
            (
                "I see. Can you explain chess",
                "I see. Can you explain chess?",
            ),
            ("Well, what is chess", "Well, what is chess?"),
        ] {
            assert_eq!(
                super::validated_cleanup(spoken, "Chess is a board game.".into()),
                PostProcessOutcome::Failed
            );
            assert_eq!(
                super::validated_cleanup(spoken, clean.into()),
                PostProcessOutcome::Done(clean.into())
            );
        }
    }

    #[test]
    fn question_cleanup_rejects_new_wording_ending_in_question_mark() {
        assert_eq!(
            super::validated_cleanup(
                "Can you explain tides?",
                "Do you want an explanation?".into()
            ),
            PostProcessOutcome::Failed
        );
    }

    #[test]
    fn clean_question_skips_the_model() {
        let settings = post_process_settings("http://127.0.0.1:1");
        assert_eq!(
            run_post_process(&settings, "Can you explain tides?"),
            PostProcessOutcome::Skipped
        );
    }

    #[test]
    fn readiness_requires_the_selected_model_in_the_local_catalog() {
        let available = serve_once(r#"{"data":[{"id":"model"}]}"#);
        let unavailable = serve_once(r#"{"data":[{"id":"different-model"}]}"#);
        for (url, expected) in [(available, true), (unavailable, false)] {
            let settings = post_process_settings(&url);
            assert_eq!(
                tauri::async_runtime::block_on(super::automatic_cleanup_ready(&settings)),
                expected
            );
        }
    }

    #[test]
    fn legacy_settings_cannot_override_a_recordings_mode() {
        let mut settings = get_default_settings();
        settings.post_process_enabled = true;
        let run = |binding| {
            tauri::async_runtime::block_on(super::process_live_output(
                &settings,
                "we was late",
                super::cleanup_text::for_binding(binding, false),
                None,
            ))
        };
        assert_eq!(run("transcribe").final_text, "We were late.");
        assert_eq!(run("transcribe_raw").final_text, "we was late");
        assert_eq!(run("transcribe").final_text, "We were late.");
        assert!(settings.post_process_enabled);
        settings.post_process_enabled = false;
        settings.post_process_models.clear();
        let smart = tauri::async_runtime::block_on(super::process_live_output(
            &settings,
            "we was late",
            super::cleanup_text::for_binding("transcribe_with_post_process", false),
            None,
        ));
        assert!(smart.post_process_failed);
        assert_eq!(smart.final_text, "We were late.");
        assert!(!settings.post_process_enabled);
    }

    #[test]
    fn english_default_rejects_smart_language_switch() {
        let mut settings = post_process_settings(&serve_responses(vec![
            r#"{"data":[{"id":"model"}]}"#,
            r#"{"choices":[{"message":{"content":"Send the report today. 你好。"}}]}"#,
        ]));
        settings.selected_language = "en".into();
        let result = tauri::async_runtime::block_on(super::process_live_output(
            &settings,
            "Send the report today.",
            super::Cleanup::Smart,
            Some("en"),
        ));
        assert_eq!(result.final_text, "Send the report today.");
        assert!(result.post_process_failed);
    }

    #[test]
    fn grammar_live_smart() {
        let mut offline = get_default_settings();
        offline.post_process_models.clear();
        let run = |settings: &AppSettings, text: &str| {
            tauri::async_runtime::block_on(super::process_live_output(
                settings,
                text,
                super::Cleanup::Smart,
                Some("en"),
            ))
        };
        let result = run(&offline, "I didn't went there");
        assert!(result.post_process_failed);
        assert_eq!(result.final_text, "I didn't go there.");
        assert_eq!(
            result.post_processed_text.as_deref(),
            Some("I didn't go there.")
        );
        let ready = r#"{"data":[{"id":"model"}]}"#;
        let settings = post_process_settings(&serve_responses(vec![
            ready,
            r#"{"choices":[{"message":{"content":"I went there."}}]}"#,
        ]));

        let rejected = run(&settings, "I didn't went there");
        assert!(rejected.post_process_failed);
        assert_eq!(rejected.final_text, "I didn't go there.");
        let fragment = run(&post_process_settings(&serve_once(ready)), "Didn't went.");
        assert_eq!(fragment.final_text, "Didn't go.");
        assert!(!fragment.post_process_failed);
        let ok = post_process_settings(&serve_responses(vec![
            ready,
            r#"{"choices":[{"message":{"content":"I didn't go there."}}]}"#,
        ]));
        let refined = run(&ok, "Um, I didn't went there.");
        assert!(!refined.post_process_failed);
        assert_eq!(refined.final_text, "I didn't go there.");
    }

    #[test]
    fn smart_failure_restores_the_original_before_spoken_corrections() {
        let original = "Schedule the meeting for Tuesday, actually no, Wednesday at three.";
        for (body, expected, failed) in [
            (
                r#"{"choices":[{"message":{"content":"Schedule the meeting for Wednesday at three."}}]}"#,
                "Schedule the meeting for Wednesday at three.",
                false,
            ),
            (
                r#"{"choices":[{"message":{"content":"Schedule the meeting for Friday at three."}}]}"#,
                original,
                true,
            ),
        ] {
            let settings = post_process_settings(&serve_once(body));
            let result = tauri::async_runtime::block_on(super::process_output(
                &settings,
                original,
                super::Cleanup::Smart,
                Duration::from_secs(2),
            ));
            assert_eq!(result.post_process_failed, failed);
            assert_eq!(result.final_text, expected);
            if failed {
                assert!(result.post_processed_text.is_none());
            }
        }
    }

    #[test]
    fn smart_restores_original_when_model_changes_a_name_or_spoken_number() {
        let original = "Meet Alice on Wednesday at three.";
        for body in [
            r#"{"choices":[{"message":{"content":"Meet Bob on Wednesday at three."}}]}"#,
            r#"{"choices":[{"message":{"content":"Meet Alice on Wednesday at four."}}]}"#,
        ] {
            let settings = post_process_settings(&serve_once(body));
            let result = tauri::async_runtime::block_on(super::process_output(
                &settings,
                original,
                super::Cleanup::Smart,
                Duration::from_secs(2),
            ));
            assert!(result.post_process_failed, "{body}");
            assert_eq!(result.final_text, original);
            assert!(result.post_processed_text.is_none());
        }
    }

    #[test]
    fn a_post_processing_reply_is_done() {
        let url = serve_once(r#"{"choices":[{"message":{"content":"polished"}}]}"#);
        assert_eq!(
            run_post_process(&post_process_settings(&url), "hello"),
            PostProcessOutcome::Done("polished".to_string())
        );
    }

    #[test]
    fn a_post_processing_reply_with_no_content_failed() {
        let url = serve_once(r#"{"choices":[]}"#);
        assert_eq!(
            run_post_process(&post_process_settings(&url), "hello"),
            PostProcessOutcome::Failed
        );
    }

    #[test]
    fn blank_transcription_is_detected() {
        assert!(is_blank_transcription(""));
        assert!(is_blank_transcription("   "));
        assert!(is_blank_transcription("\t\n  \r\n"));
    }

    #[test]
    fn non_blank_transcription_is_kept() {
        assert!(!is_blank_transcription("hello"));
        assert!(!is_blank_transcription("  hello  "));
    }

    #[test]
    fn blank_post_processed_text_is_rejected() {
        for text in ["", "   ", "\t\n\r\n", "\u{00A0}\u{2003}"] {
            assert_eq!(non_blank_post_processed_text(text.to_string()), None);
        }
    }

    #[test]
    fn cleaned_empty_post_processed_text_is_rejected() {
        for text in [
            "\u{200B}\u{200C}\u{200D}\u{FEFF}",
            "<think>reasoning only</think>",
            "<think>reasoning only</think>\n\u{200B} ",
        ] {
            let text = strip_invisible_chars(strip_think_block(text));
            assert_eq!(non_blank_post_processed_text(text), None);
        }
    }

    #[test]
    fn non_blank_post_processed_text_is_preserved() {
        for text in ["Cleaned text.", "  정리된 문장입니다.\n", "0"] {
            assert_eq!(
                non_blank_post_processed_text(text.to_string()),
                Some(text.to_string())
            );
        }
    }

    #[test]
    fn completed_operation_returns_its_output() {
        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::ready("done"),
            || false,
        ));

        assert_eq!(result, Some("done"));
    }

    #[test]
    fn pending_operation_stops_after_cancellation() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_for_thread = Arc::clone(&cancelled);
        let cancel_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            cancelled_for_thread.store(true, Ordering::Release);
        });

        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::pending::<()>(),
            || cancelled.load(Ordering::Acquire),
        ));

        cancel_thread.join().unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn leading_think_block_is_stripped() {
        assert_eq!(
            strip_think_block("<think>pondering...</think>Cleaned text."),
            "Cleaned text."
        );
        assert_eq!(
            strip_think_block("  \n<think>multi\nline</think>\n  Cleaned text."),
            "Cleaned text."
        );
    }

    #[test]
    fn content_without_think_block_is_unchanged() {
        assert_eq!(strip_think_block("Cleaned text."), "Cleaned text.");
        assert_eq!(
            strip_think_block("Mentions <think> mid-sentence."),
            "Mentions <think> mid-sentence."
        );
        // Unclosed block: leave untouched rather than guess
        assert_eq!(
            strip_think_block("<think>never closed"),
            "<think>never closed"
        );
    }

    #[test]
    fn live_overlay_uses_streaming_states_only_for_streaming_models() {
        assert!(should_use_streaming_overlay(OverlayStyle::Live, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::Live, false));
        assert!(!should_use_streaming_overlay(OverlayStyle::Minimal, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::None, true));
    }
}

#[test]
fn english_default_blocks_wrong_language_before_cleanup() {
    let mut settings = crate::settings::get_default_settings();
    settings.selected_language = "en".into();
    settings.post_process_models.clear();
    let run = |settings: &AppSettings, text, mode| {
        tauri::async_runtime::block_on(process_live_output(settings, text, mode, Some("en")))
            .final_text
    };
    for mode in [Cleanup::Original, Cleanup::Light, Cleanup::Smart] {
        for text in ["你好。今天怎么样？", "Please check this. 你好世界。", "Esta es una prueba para comprobar que el idioma de la transcripción es el español y no el inglés.", "  "] {
            assert!(run(&settings, text, mode).is_empty(), "{text}");
        }
        for text in [
            "Yes",
            "Send José the API key name tomorrow.",
            "/tmp/foo.rs",
            "42",
            "Run cargo test --lib.",
        ] {
            assert!(!run(&settings, text, mode).is_empty(), "{text}");
        }
    }
    settings.selected_language = "zh".into();
    assert_eq!(run(&settings, "你好", Cleanup::Original), "你好");
}

#[test]
fn speech_check_ignores_only_vocal_fillers() {
    for text in ["Mmm, uh... hmm.", "Um. Ah.", "Uh-huh, mmm."] {
        assert!(reject_english_output(text), "{text}");
    }
    for text in ["No", "Yes", "OK", "Um, send it.", "API", "42"] {
        assert!(!reject_english_output(text), "{text}");
    }
}

#[cfg(test)]
mod dictation_tests;

#[test]
fn live_ending_requires_current_nonempty_session() {
    assert!(live_ending_allowed(true, 7, 7, "seven"));
    assert!(!live_ending_allowed(true, 7, 8, "seven"));
    assert!(!live_ending_allowed(false, 7, 7, "seven"));
    assert!(!live_ending_allowed(true, 7, 7, "  "));
}

/// One dispatch attempt. Clipboard reads provide no proof of a field mutation.
fn deliver_draft(
    ah_clone: &AppHandle,
    session: u64,
    interrupted: bool,
    final_text: String,
    post_process_failed: bool,
    #[cfg(target_os = "macos")] target: Option<FocusedField>,
    #[cfg(target_os = "macos")] recover: impl FnOnce() -> Option<String>,
    cancelled: impl Fn() -> bool,
) -> (TranscriptionOutcome, Option<Notice>) {
    let paste_time = Instant::now();
    let owns_ui = || recording_session() == session;
    #[cfg(target_os = "macos")]
    let recovery_text = final_text.clone();
    #[cfg(target_os = "macos")]
    let decision = crate::dictation_session::dispatch(interrupted, target.is_some());
    #[cfg(target_os = "macos")]
    let failure = match decision {
        crate::dictation_session::Decision::Interrupted => TranscriptionOutcome::Interrupted,
        crate::dictation_session::Decision::Blocked => TranscriptionOutcome::Blocked,
        _ => TranscriptionOutcome::Failed,
    };
    #[cfg(target_os = "macos")]
    let insertion = match decision {
        crate::dictation_session::Decision::SendOnce => verified_recording_target(target)
            .and_then(|field| field.paste(final_text, &ah_clone, recover)),
        _ => Err("Recording interrupted or target unavailable".to_string()),
    };
    #[cfg(target_os = "macos")]
    if owns_ui() && !cancelled() {
        let status = if interrupted {
            "interrupted"
        } else if matches!(insertion, Ok(utils::PasteOutcome::Pasted)) {
            "dispatched"
        } else {
            "unconfirmed"
        };
        crate::dictation_session::offer(&ah_clone, session, recovery_text, status);
    }
    #[cfg(not(target_os = "macos"))]
    let insertion = utils::paste(final_text, ah_clone.clone());
    #[cfg(not(target_os = "macos"))]
    let failure = TranscriptionOutcome::Failed;
    match insertion {
        Ok(utils::PasteOutcome::Pasted) => {
            debug!("Paste dispatched in {:?}", paste_time.elapsed());
            // Leave a newer session's notice alone.
            if owns_ui() {
                notices::complete_dictation(ah_clone, session, None);
            }
            let notice = post_process_failed
                .then(|| Notice::new(NoticeCode::PostProcessFailed, NoticeSource::Dictation));
            (
                if cfg!(target_os = "macos") {
                    TranscriptionOutcome::Dispatched
                } else {
                    TranscriptionOutcome::Typed
                },
                notice,
            )
        }
        Ok(utils::PasteOutcome::Unconfirmed) => (
            TranscriptionOutcome::Dispatched,
            Some(Notice::new(
                NoticeCode::PasteUnconfirmed,
                NoticeSource::Dictation,
            )),
        ),
        Ok(utils::PasteOutcome::Blocked) => (
            TranscriptionOutcome::Failed,
            Some(Notice::new(
                NoticeCode::PasteBlockedElevated,
                NoticeSource::Dictation,
            )),
        ),
        Err(e) => {
            error!("Failed to paste transcription: {}", e);
            (
                failure,
                Some(Notice::new(
                    if interrupted {
                        NoticeCode::CaptureInterrupted
                    } else {
                        NoticeCode::PasteFailed
                    },
                    NoticeSource::Dictation,
                )),
            )
        }
    }
}

#[test]
fn incomplete_empty_take_is_neither_silence_nor_empty() {
    for silent in [false, true] {
        assert_eq!(
            empty_outcome(silent, true),
            TranscriptionOutcome::Interrupted
        );
    }
}
