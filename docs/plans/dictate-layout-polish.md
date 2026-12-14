# Dictate layout polish

User approved the specification and requested completion through local implementation and verification on hadhwaryu/heman-whisper at b414050. The subsequent request authorizes publication and merge. Use the rendered desktop fixture in tests/app.spec.ts throughout.

1. Align rows and tighten the heading in App.css. Check key edges, wrapping and both themes at compact and wide sizes.
2. Move retention status from Dictate.tsx to Footer.tsx via App.tsx. Check the footer, navigation and unchanged heading position with history toggled.
3. Gate DictationStatus.tsx hints by readiness. Verify model failure and recovery, then run the browser suite, lint and frontend build.

## Implementation record

R1–R2 were checked with compact and default theme previews, binding fixtures and a long shortcut. R3 uses a footer assertion and a position comparison across reloads. R4 preserves configured mode names during model setup while hiding unavailable keys. R5 uses navigation and focus checks with mocked desktop APIs. Native installation and VoiceOver remain unverified.
