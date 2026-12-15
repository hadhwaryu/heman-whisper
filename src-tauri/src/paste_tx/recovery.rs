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
