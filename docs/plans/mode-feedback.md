# Mode feedback

1. Test pending gesture state in modifier_shortcuts and display a preview through native_keys and overlay. A chord must clear the preview without changing capture.
2. Test the recording overlay in Playwright. Show a readable badge before readiness and retain it beside the timer while listening. Keep existing dimensions and notice behavior.
3. Verify Rust, frontend checks and Mac bundle. Back up the installed app and local shortcuts before applying the requested configuration.
4. Cover the tap and hold handoff in modifier shortcut tests and assert fixed badge, meter and cancel positions in Playwright. Reveal Listening and the clock only on audio readiness.

Completed locally. The signed build passed startup and signature checks. Synthetic tests covered tap, hold and layout continuity. Physical keyboard and microphone timing remain unmeasured. The one-second preview limit clears rejected starts without delaying capture.
