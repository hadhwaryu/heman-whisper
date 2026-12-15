# Switching cleanup while holding a shortcut (proposed)

1. With the default Mac Control and Option pair, hold either key, then press the other to switch the whole draft in place. Either key can stay down. Test both orders, both sides and pressing the other key repeatedly to toggle back.
2. Keep the original press time, continuous audio, Live preview and destination. Update the badge on each switch. Finish once on the final release of a hold. Test the gesture and coordinator before and after the Auto threshold and during processing.
3. Keep Enter limited to locked dictation. Test Enter during a switched hold and after release. Preserve standalone taps, Shift upgrade, custom shortcuts, cancellation, typing and secure input. Exercise regression tests and check a long uninterrupted hold.

Manual check in TextEdit with the default handler. Speak throughout a Control hold, tap Option twice, hand off to Option, then release. Check badge, uninterrupted preview and one Smart paste. Reverse and check Light. Cancel a switched hold and check no paste.

Only existing modifier events and mode feedback are used. No new secrets, storage or external writes. No changes to permissions, capture policy, fallback handler or destination checks.
