# Build WhisperPace on Apple Silicon

This guide targets local development on an Apple Silicon Mac. Intel Macs, Windows and Linux are outside this beta.

## Prerequisites

Open Terminal and run `uname -m`. On an Apple silicon Mac using a native shell you should see `arm64`.

1. Run `xcode-select --install` and complete the macOS prompt. If the tools are already installed, continue. They include Git.
2. Install [Rust with rustup](https://rustup.rs/) using the default stable toolchain.
3. Install [Bun](https://bun.sh/), [Node.js](https://nodejs.org/) 22.12 or newer and [CMake](https://cmake.org/download/).
4. Open a new Terminal window and check that each tool prints its version.

```sh
git --version
rustc --version
cargo --version
bun --version
node --version
cmake --version
```

If a command is missing, check the installer's shell setup instructions. Leave room for the compiled app and downloaded models. See [Tauri prerequisites](https://tauri.app/start/prerequisites/) for native build issues.

**Just want the app?** [Build and open the standalone copy](README.md#build-the-macos-app). For a development session with live reload, continue below.

## Build and run

On the [WhisperPace repository page](https://github.com/hadhwaryu/heman-whisper), choose **Code → HTTPS** and copy the clone URL. In Terminal, replace `<clone-url>` with that URL.

```sh
git clone "<clone-url>" whisperpace
cd whisperpace
bun install --frozen-lockfile
bun run tauri dev
```

The repository includes the voice activity detector. Choose a speech model in the app. The optional Smart model has [separate setup instructions](README.md#optional-smart-cleanup). The Vite preview alone cannot test microphone capture or native paste.

For a standalone local debug app, stop the development process and run this from the repository root.

```sh
bun run tauri build --debug --bundles app
```

With Cargo's default target directory, open `src-tauri/target/debug/bundle/macos/WhisperPace.app` from Finder. Local builds use ad hoc signing by default. Keep them separate from any installed copy. Do not distribute them as public installers.

## Check your changes

```sh
bun run build
bun test scripts/tests
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
bunx playwright install chromium
bun run test:playwright
```

The browser suite uses a simulated desktop bridge. For native changes, follow the [first dictation check](README.md#try-your-first-dictation) with synthetic content. Development builds may share local settings with an installed app. Use a separate test account for clean setup, permissions and retention checks.

## Secure Input

If shortcuts stop responding, leave the password field or finish the secure prompt. Retry in a normal text field. If the warning persists, quit and reopen the app holding Secure Input.

## Linux shortcuts and paste

Linux is outside the supported Mac beta. If you are testing a source build, check that the desktop has not already assigned your shortcut. On Wayland, use your desktop’s global shortcut settings to run `whisperpace --toggle-transcription`. If automatic paste fails, use **Copy Last Transcript** in the tray menu and paste manually.
