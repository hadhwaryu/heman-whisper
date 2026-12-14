# From first launch to a sentence in TextEdit

Approved · README, Mac setup guide and demo assets

A new Mac user should see the result before deciding to build. Use one throwaway sentence throughout the walkthrough. Keep developer instructions easy to find from the first screen.

| ID | What readers see | How to verify |
| --- | --- | --- |
| R1 | A short introduction, Apple silicon support, source-only status if still accurate, video poster and direct links to setup and development. | Check current distribution, links and the first screen at phone and desktop widths in both themes. |
| R2 | One path to a standalone Mac app with prerequisites, copyable commands, launch, permissions, model choice and first dictation. BUILD.md separately covers hot reload, tests, signing limits and updates. | Follow the commands from a fresh clone, launch the bundle and test in TextEdit. Report missing tools or clean-machine coverage explicitly. |
| R3 | Captioned screenshots cover first setup, ready, listening, processing, insertion, Light versus Smart, vocabulary and preferences. A fresh 20–30 second captioned video follows the shortcut through insertion in TextEdit. Include a still and text equivalent. | Inspect native captures against the current build, play the exported video muted, check captions and scan frames for private content. Label simulations separately. Never present them as native evidence. |
| R4 | A short illustrated workflow uses custom green line drawings, hand-drawn arrows and readable typeset labels. A rebuilt architecture SVG in the technical section traces local recognition, vocabulary, Light, optional Smart, fallback, unsafe focus and clipboard handling. Keep editable source and link the historical Archify export from technical notes. | Trace paths against transcription, actions and paste code. Check alt text, contrast, labels and line crossings at 320px and desktop in light and dark themes. |
| R5 | Plain language explains default and custom shortcuts, optional Ollama setup, privacy, offline use, common failures and concrete fixes. Keep reproducible measurements only. | Compare UI strings, defaults, timeout paths and privacy guidance. Trace performance figures to evidence or remove them. |
| R6 | Explain upstream provenance, distinguish Heman Whisper changes, preserve the original 2025 CJ Pais MIT notice and separate model terms. | Compare LICENSE with upstream attribution and check all links. Add no unconfirmed ownership claim. |

## Capture and scope

Use a blank test document, synthetic speech and isolated settings. Keep notifications, personal history, identifiers, unrelated windows and live microphone audio out of published media. Inputs are local source, app views and disposable fixtures. Outputs are repository docs, editable artwork, screenshots, captions and video. No secrets, uploads, publishing, app changes, installer work, CI changes or license replacement. Build tools and model setup may download dependencies and write local caches. Flag missing native evidence as incomplete.

## Manual acceptance

Starting at the README, watch the muted demo, follow setup without Ollama, tap Option in TextEdit, wait for Listening, say “Meet me at the library at three,” and tap Option again. Compare the inserted sentence with the guide. After setting up Smart, repeat with Command for both taps. Find the optional cleanup example, the fix for missing text and the contributor command without searching the repository.
