#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_split_consumes_the_editor_once_and_reset_discards_stale_focus() {
        let mut state = Editor::default();
        assert_eq!(state.begin(), None);
        state.open(7);
        assert_eq!(state.begin(), Some(7));
        assert!(state.focused);
        state.blur();
        assert!(!state.focused);
        assert_eq!(state.take(), Some(7));
        assert_eq!(state.take(), None);
        assert_eq!(state.begin(), None);
        state.open(8);
        assert_eq!(state.take(), None);
        state.open(9);
        state.begin();
        state.open(10);
        assert!(!state.focused);
        assert_eq!(state.take(), None);
    }
}

#[derive(Default)]
pub(super) struct Editor {
    session: Option<u64>,
    begun: bool,
    pub(super) focused: bool,
}

impl Editor {
    pub(super) fn open(&mut self, id: u64) {
        *self = Self {
            session: Some(id),
            ..Self::default()
        };
    }
    pub(super) fn begin(&mut self) -> Option<u64> {
        let id = self.session?;
        self.begun = true;
        self.focused = true;
        Some(id)
    }
    pub(super) fn blur(&mut self) {
        self.focused = false;
    }
    pub(super) fn take(&mut self) -> Option<u64> {
        let editor = std::mem::take(self);
        editor.session.filter(|_| editor.begun)
    }
}
