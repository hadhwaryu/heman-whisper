# Codex paste and recovery
Session 31e51c78e54c495ea5164ebd944b3d59 on hadhwaryu/whisperpace main 17d5874. Owner approved the spec and directed implementation and Codex testing. Local only, no install or publish.
1. Test Codex activation in focused_field.rs, enable its accessibility tree before capture and retain all destination checks. Verify one synthetic paste in the empty composer.
2. Test dictation_session.rs failure handling and render ephemeral text in DraftRecovery with Copy and Dismiss. Verify expiry, cancellation, focus change and no automatic presentation on success. Run Rust and frontend checks.
