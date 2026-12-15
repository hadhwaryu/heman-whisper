# Contributing to WhisperPace

The beta focuses on Apple Silicon Macs. Useful reports include dropped words at normal speed, cleanup that changes meaning, spacing between dictations and text inserted into the wrong field.

## Share a reproducible example

Open a [WhisperPace issue](https://github.com/hadhwaryu/heman-whisper/issues/new/choose). Search for an existing report first. Include the build or commit, macOS version, chip, model names, shortcut and destination app. Reproduce the behavior in a blank document with a made-up sentence and compare what you said with what actually appeared. Mark anything you could not observe as unknown.

Reports are public. Follow the [privacy guide](PRIVACY.md). For suspected vulnerabilities, keep exploit details private. Use GitHub's private vulnerability reporting option if available, or request a private contact from the maintainer without disclosing the issue.

## Submit a change

1. Fork this repository. Follow the [build guide](BUILD.md), substituting your fork's clone URL.
2. Create a topic branch. Include a focused regression test for changed behavior. Use synthetic fixtures.
3. Run the relevant [checks](BUILD.md#check-your-changes). For translations, see the [translation guide](CONTRIBUTING_TRANSLATIONS.md) and run `bun run check:translations`.
4. Open a pull request against the **main** branch of the [WhisperPace repository](https://github.com/hadhwaryu/heman-whisper). Describe the user-visible change, tests you actually ran, remaining gaps and any impact on permissions or stored data. Check the base repository carefully because this project is a fork.

Contributions are welcome under the [MIT license](LICENSE). Preserve upstream notices and identify the license of any new dependency, model or asset.
