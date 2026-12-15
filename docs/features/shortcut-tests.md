# Shortcut regression coverage

Proposed · Revision 1 · MVP R1

Exercise the public keyboard utilities with synthetic events in the existing
keyboard suite. No native key capture, personal data, secrets or external writes.

1. A physical key wins over a layout-dependent character. Missing codes
   fall back to key names. Check Mac and PC modifiers and keypad digits.
2. A partial shortcut stays distinct from a completed chord. Check empty,
   modifier-only and complete bindings and their platform labels.
3. Composition suppresses shortcuts even at the key code 229 boundary.
   Check both signals individually and a normal Enter event.
4. Shortcut controls prevent Space activation on press and release.
   Check that other keys retain their default action.

For manual acceptance run `bun run test:keyboard` and inspect a failure
against a disposable copy with the composition boundary removed.
Native registration and changes to app behavior are outside this test work.
