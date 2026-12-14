# Build Heman Whisper on Apple Silicon

This guide targets local development on an Apple Silicon Mac. Intel Macs, Windows and Linux are outside this beta. For the original cross-platform project, see [Handy](https://github.com/cjpais/Handy).

## Prerequisites

Install the Xcode Command Line Tools (`xcode-select --install`), [stable Rust](https://rustup.rs/), [Bun](https://bun.sh/), [Node.js](https://nodejs.org/) 22.12 or later for Vite 7, and [CMake](https://cmake.org/download/). Check the [Tauri prerequisites](https://tauri.app/start/prerequisites/) if the native toolchain fails. Use a native arm64 shell. Allow space for Rust build products and model files.

## Build and run

```sh
git clone https://github.com/hadhwaryu/heman-whisper.git
cd heman-whisper
bun install --frozen-lockfile
bun run tauri dev
```

The repository includes the voice activity detector. Choose a speech model in the app. The optional Smart model has [separate setup instructions](README.md#optional-smart-cleanup). The Vite preview alone cannot test microphone capture or native paste.

For a standalone local debug app, stop the development process and run this from the repository root.

```sh
bun run tauri build --debug --bundles app
```

With Cargo's default target directory, open `src-tauri/target/debug/bundle/macos/Heman Whisper.app` from Finder. Local builds use ad hoc signing by default. Keep them separate from any installed copy. Do not distribute them as public installers.

## Check your changes

```sh
bun run build
bun test scripts/tests
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
bunx playwright install chromium
bun run test:playwright
```

The browser suite uses a simulated desktop bridge. For native changes, follow the [first dictation check](README.md#try-your-first-dictation) with synthetic content. Development builds may share local settings with an installed app. Use a separate test account for clean setup, permissions and retention checks.
