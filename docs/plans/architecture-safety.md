# Architecture remediation and regression plan

Owner-authorized integration of all five phases from 2a2af73 on hadhwaryu/whisperpace main at 74af9763023ac5fdb466fbe9abdd2ef6f09a85e4, session afe2fa4a90e14ca0b8ba9c469bfa138a. Preserve #59 preparation-only retry and #60 keyboard tests. Resolve conflicts, rerun suites, independently review and correct findings, publish the branch and PR, monitor checks and prepare manual owner handoff. No automated merge or installation. [Specification](../features/architecture-safety.md).

For each behavior, reproduce with a failing test first, confirm the expected failure, implement the smallest fix, rerun targeted and adjacent cases. Characterize existing behavior before extractions. Use injected clocks, fake recorders and providers, temporary profiles and synthetic audio. Each phase exits when every listed assertion passes and earlier phases remain green. Keep native results separate from simulations.

## 1. P0 safeguards

| ID | Implementation and location | Regression and required result |
|---|---|---|
| R1 | Carry capture status from managers/audio.rs through actions.rs to notices and the insertion gate, including streamed finalization. | Inject disconnect after “Tuesday”, sink panic and dropped frames with nonempty samples. Assert zero dispatches, visible interruption, explicit recovery only. Cancel discards. Next clean take dispatches once. |
| D1 | In cleanup_text.rs and actions.rs compare ordered content against the permitted correction and grammar transformations. | Stub approved → rejected, removed negation, changed number, added answer and new name. Each returns Light unchanged. Accept punctuation and Tuesday actually no Wednesday. Preserve raw History. |
| S1 | Add acknowledged writes in settings.rs, commands/history.rs and HistoryControls. Serialize sensitive writes first. | Inject unavailable store, disk full and failed flush. No success indication or new saved WAV while paused. Warn on restart risk. Successful disable survives reopening and failed enable stays paused. |
| R2 | Separate dispatch, confirmation, block and failure in paste_tx, actions.rs and the UI. Use safe metadata where sufficient, otherwise report uncertainty. Add session-bound copy recovery. | Simulate third-party clipboard read, ignored chord, missing receipt, focus switch, secure field and clipboard takeover. No false confirmation, duplicate dispatch or clobbered clipboard. Check expiry at 60 seconds and no disk writes with History off. Verify actual insertions on Mac. |

## 2. Storage and desktop permissions

| ID | Implementation and location | Regression and required result |
|---|---|---|
| M2 | Move settings writers to serialized field updates and isolate migrations in settings.rs and command handlers. | Interleave model change, shortcut change and History disable. Reopen twice. All choices survive and migration is idempotent. |
| D3 | In managers/history.rs select and prune in one transaction with timestamp and ID ordering and conditional eligibility. | Force equal timestamps and concurrent star. Keep newest eligible N, committed stars and imports. Missing row cannot report successful star. |
| S2 | Journal app-owned pending files and deletion in History, actions and transcription_jobs. Reconcile at startup. | Interrupt before indexing and after row deletion. Fail unlink then retry twice. Clean only recorded owned files, preserve unrelated files, links, imports and indexed audio. Show pending failures. |
| D2 | Emit committed prune IDs and reconcile HistorySettings pagination. | Keep History open at limit one, add twice and replay events. Only newest remains, playback works, stars survive and no duplicate appears. |
| S3 | Narrow tauri.conf.json, capabilities and native playback commands. Resolve audio by entry ID. | Assert overlay cannot read History or change settings, unrelated assets are denied and main playback, fonts, dialog, shortcuts and Live still work in packaged build. |

## 3. Resource bounds and response time

| ID | Implementation and location | Regression and required result |
|---|---|---|
| R3 | Share an absolute deadline across readiness, inference and validation in actions.rs and Swift bridge. Bound outstanding native work. | Delay discovery 350 ms and generation 1800 ms. At two seconds select Light once. Stall legacy Apple generation, cancel and return late. No second insertion or blocked next take. |
| P1 | Bound sink samples and StreamRouter backlog. On overflow abandon preview and use complete batch audio. | Stall worker, exceed queue capacity and simulate limit with a fake clock. Assert bounded buffers, warning, no silent truncation, correct fallback order and reset on next take. |
| P2 | Stream decode and WAV reads in audio_toolkit and transcription_jobs with decoded-size and free-space checks. | Feed long compressed fixture, malformed data, low disk and cancellation. Assert bounded chunks, no abandoned partial files and identical short-file samples. |
| P3 | Add synthetic benchmark scripts and stage timings without content. | Compare 30 short takes per mode, cold and warm separately on recorded Mac configuration. Flag warm P95 above 150 ms listening, 1 s Light or 2 s Smart. Report unverified insertions separately. No text in logs. |

## 4. Regression enforcement

| ID | Implementation and location | Regression and required result |
|---|---|---|
| O2 | Version evaluations/cases.jsonl and add deterministic scoring plus separate real-model runs. | Seed factual inversions, hesitation, names, questions, mixed language, silence and noise. Known unsafe output must fail scoring even when grammar improves. Report model and fixture versions. |
| O1 | Add least-privilege application checks under .github/workflows alongside the existing scan. Preserve manual distribution checklist. | Validate workflow and run commands locally. Controlled failing fixture must fail the job. Verify hosted results only after publication. Never count mocks as native acceptance. |

## 5. Maintainability

| ID | Implementation and location | Regression and required result |
|---|---|---|
| M1 | Extract session ownership and output handling from actions.rs and transcription_coordinator.rs behind characterized interfaces. | Replay mode switches, queued take, delayed completion, Escape and worker failure before and after extraction. Identical event order, one terminal outcome and no stale notices. |
| M3 | Update docs/architecture.md, operations, privacy and feature index. Label superseded proposals and record decisions on isolation, offline use, session lifecycle, validation, insertion, retention, budgets, preferences and distribution. | Check links and compare defaults, deadlines and recovery behavior with implementation tests. Walk the documented offline and failure scenarios. |

## Integration and recovery

Run cargo test --locked --manifest-path src-tauri/Cargo.toml, cargo fmt --manifest-path src-tauri/Cargo.toml -- --check, bun test scripts/tests, bun run test:keyboard, bun run lint, bun run build and Playwright using external Brave. Run evaluation and resource harnesses and the spec's Mac checks separately. Record failures, skips and hardware evidence by revision. If a phase regresses, isolate its changes and rerun earlier tests. Validate migration on disposable copies before touching user data. Preserve pending deletion records through rollback. No release until open checks and independent human review are resolved.
