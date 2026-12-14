# Beta website and launch copy

Open [the static page](../site/index.html) locally, or serve just the site directory.

```sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory site
```

Visit http://127.0.0.1:8080/ and run `bun run test:playwright tests/beta.spec.ts` from the checkout. The page has no build step. Keep the relative asset paths so a project subdirectory works. The examples are hand-written. The screenshot uses the app with simulated settings and a fictional transcript.

## Publishing

After approval, publish only the contents of `site/` to the static host. For GitHub Pages, use the project path and a dedicated deployment artifact containing those files. Keep the previous artifact to restore if necessary. Check the deployed page on Safari and a phone, including links, example cycling and images. Add the verified URL to the repository About section.

Before a binary is available, direct visitors to release notifications. After the [release checks](public-beta-release.md) pass and the prerelease is public, update the page, README and preview test together. Link to the exact prerelease, include supported macOS versions, SHA-256 and known issues, then test the actual downloaded file. Restore the prelaunch page if the release is withdrawn.

## Proposed GitHub description

Open-source dictation for Apple silicon Macs. Speak into your apps with local speech recognition and optional grammar cleanup.

## Draft post for the source preview

I built Heman Whisper because I wanted to dictate a message at normal speed and spend less time fixing the result. It runs speech recognition on my Mac and can use a second local model to clean up grammar.

One detail I care about is the difference between “test” and “tests.” I’d love to hear where your own words get lost. Try two sentences in TextEdit and tell me what changed. Please use made-up examples and leave private recordings out of GitHub.

The source is open today. The Mac installer is still in preparation. [Follow the project on GitHub](https://github.com/hadhwaryu/heman-whisper).
