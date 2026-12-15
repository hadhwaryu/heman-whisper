pub(super) enum PreparationError {
    Transient(&'static str),
    Stop(&'static str),
}

impl From<&'static str> for PreparationError {
    fn from(reason: &'static str) -> Self {
        Self::Stop(reason)
    }
}

impl PreparationError {
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Transient(reason) | Self::Stop(reason) => reason,
        }
    }
}

// AX calls can block. Re-read the destination after the selection query.
// A process-directed key event cannot atomically bind to an AX element.
pub(super) fn check_boundary(
    selection: impl FnOnce() -> Result<(), PreparationError>,
    focus: impl FnOnce() -> Result<(), &'static str>,
    allowed: impl FnOnce() -> bool,
    current: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), PreparationError> {
    selection()?;
    focus()?;
    if !allowed() {
        return Err("History disabled during recovery".into());
    }
    current()?;
    Ok(())
}

// Only preparation has a transient error channel. Once publication starts,
// a failure to send or observe a receipt must never trigger a second chord.
pub(super) fn publish_and_send<T: Copy>(
    prepare: impl FnOnce() -> Result<(), PreparationError>,
    publish: impl FnOnce() -> Result<T, &'static str>,
    send: impl FnOnce(T) -> Result<(), String>,
) -> Result<(T, Result<(), String>), PreparationError> {
    prepare()?;
    let published = publish().map_err(PreparationError::Stop)?;
    Ok((published, send(published)))
}

// A new owner can take the clipboard during a blocking focus check.
// This error is terminal, even when the chord was never sent.
pub(super) fn dispatch_if_owned(
    published: isize,
    current: isize,
    dispatch: impl FnOnce(),
) -> Result<(), &'static str> {
    if current != published {
        return Err("Clipboard changed before paste");
    }
    dispatch();
    Ok(())
}

pub(super) fn finish_attempt<T, F>(
    field: F,
    result: Result<(Result<(), String>, T), PreparationError>,
) -> Result<Attempt<T, F>, String> {
    match result {
        Err(PreparationError::Transient(reason)) => Ok(Attempt::Retry(field, reason)),
        Err(PreparationError::Stop(reason)) => Err(reason.into()),
        Ok((injection, receipt)) => {
            injection?;
            Ok(Attempt::Sent(receipt))
        }
    }
}

// Only preparation can return the original target for a second attempt.
// Once publication starts, even an unconfirmed result is terminal.
pub(super) enum Attempt<T, F> {
    Sent(T),
    Retry(F, &'static str),
}

pub(super) fn recover_once<F, T>(
    field: F,
    text: String,
    load: impl FnOnce() -> Option<String>,
    mut attempt: impl FnMut(F, String, bool) -> Result<Attempt<T, F>, String>,
) -> Result<T, String> {
    let (field, reason) = match attempt(field, text.clone(), false)? {
        Attempt::Sent(value) => return Ok(value),
        Attempt::Retry(field, reason) => (field, reason),
    };
    let saved = load()
        .filter(|saved| !saved.is_empty() && *saved == text)
        .ok_or(reason)?;
    match attempt(field, saved, true)? {
        Attempt::Sent(value) => Ok(value),
        Attempt::Retry(_, reason) => Err(reason.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_preparation_recovers_once_with_the_original_target() {
        let mut calls = vec![];
        let result = recover_once(
            42,
            "draft".into(),
            || Some("draft".into()),
            |field, text, retry| {
                calls.push((field, text, retry));
                if retry {
                    Ok(Attempt::Sent(()))
                } else {
                    Ok(Attempt::Retry(field, "busy"))
                }
            },
        );
        assert!(result.is_ok());
        assert_eq!(
            calls,
            [(42, "draft".into(), false), (42, "draft".into(), true)]
        );
    }

    #[test]
    fn unsafe_or_ambiguous_failures_never_read_history_or_repeat() {
        for error in [
            "changed field",
            "cancelled",
            "secure",
            "publication failed",
            "no receipt",
        ] {
            let mut calls = 0;
            let result: Result<(), _> = recover_once(
                42,
                "draft".into(),
                || panic!(),
                |_, _, _| {
                    calls += 1;
                    Err(error.into())
                },
            );
            assert_eq!(result.unwrap_err(), error);
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn missing_or_edited_history_and_persistent_failure_stop() {
        for saved in [None, Some("older"), Some("draft")] {
            let mut calls = 0;
            let result: Result<(), _> = recover_once(
                42,
                "draft".into(),
                || saved.map(String::from),
                |field, _, _| {
                    calls += 1;
                    Ok(Attempt::Retry(field, "busy"))
                },
            );
            assert!(result.is_err());
            assert_eq!(calls, if saved == Some("draft") { 2 } else { 1 });
        }
    }
}
#[cfg(test)]
mod boundary_tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn dispatch_count_at_the_publication_boundary() {
        for (case, expected_sends, expected_reads, ok) in [
            ("normal", 1, 0, true),
            ("busy", 1, 1, true),
            ("persistent", 0, 1, false),
            ("focus", 0, 1, false),
            ("cancel", 0, 1, false),
            ("paused-before-publish", 0, 1, false),
            ("paused-before-send", 0, 1, false),
            ("publish-failed", 0, 1, false),
            ("lost-receipt", 1, 1, false),
            ("send-failed", 1, 1, false),
        ] {
            let sends = Cell::new(0);
            let reads = Cell::new(0);
            let focused = Cell::new(true);
            let published = Cell::new(false);
            let receipt = recover_once(
                (),
                "draft".into(),
                || {
                    reads.set(reads.get() + 1);
                    Some("draft".into())
                },
                |field, _, retry| {
                    let validate = || {
                        check_boundary(
                            || {
                                if case == "focus" && published.get() {
                                    focused.set(false);
                                }
                                Ok(())
                            },
                            || {
                                if focused.get() {
                                    Ok(())
                                } else {
                                    Err("focus changed")
                                }
                            },
                            || {
                                case != "paused-before-publish"
                                    && !(case == "paused-before-send" && published.get())
                            },
                            || {
                                if case == "cancel" && published.get() {
                                    Err("cancelled")
                                } else {
                                    Ok(())
                                }
                            },
                        )
                    };
                    let result = publish_and_send(
                        || {
                            if (!retry && case != "normal") || case == "persistent" {
                                return Err(PreparationError::Transient("clipboard busy"));
                            }
                            validate()
                        },
                        || {
                            if case == "publish-failed" {
                                return Err("failed publication");
                            }
                            published.set(true);
                            Ok(())
                        },
                        |_| {
                            validate().map_err(|error| error.reason().to_owned())?;
                            sends.set(sends.get() + 1);
                            if case == "send-failed" {
                                return Err("uncertain delivery".into());
                            }
                            Ok(())
                        },
                    );
                    finish_attempt(
                        field,
                        result.map(|(_, injection)| (injection, case != "lost-receipt")),
                    )
                },
            );
            assert_eq!(receipt == Ok(true), ok, "{case}");
            assert_eq!(sends.get(), expected_sends, "{case}");
            assert_eq!(reads.get(), expected_reads, "{case}");
            assert_eq!(
                published.get(),
                !matches!(
                    case,
                    "persistent" | "paused-before-publish" | "publish-failed"
                ),
                "{case}"
            );
        }
    }

    #[test]
    fn clipboard_replaced_during_validation_stops_dispatch_without_retry() {
        for transient in [false, true] {
            let generation = Cell::new(0isize);
            let mut attempts = 0;
            let mut sends = 0;
            let mut reads = 0;
            let result = recover_once(
                (),
                "draft".into(),
                || {
                    reads += 1;
                    Some("draft".into())
                },
                |field, _, retry| {
                    attempts += 1;
                    let outcome = publish_and_send(
                        || {
                            if transient && !retry {
                                Err(PreparationError::Transient("busy"))
                            } else {
                                Ok(())
                            }
                        },
                        || {
                            generation.set(1);
                            Ok(1isize)
                        },
                        |published| {
                            check_boundary(
                                || {
                                    generation.set(2);
                                    Ok(())
                                },
                                || Ok(()),
                                || true,
                                || Ok(()),
                            )
                            .map_err(|e| e.reason().to_owned())?;
                            dispatch_if_owned(published, generation.get(), || sends += 1)
                                .map_err(str::to_owned)
                        },
                    );
                    finish_attempt(field, outcome.map(|(_, sent)| (sent, ())))
                },
            );
            assert_eq!(sends, 0);
            assert!(result.is_err());
            assert_eq!(attempts, 1 + usize::from(transient));
            assert_eq!(reads, usize::from(transient));
            assert_eq!(generation.get(), 2);
        }
    }
}
