"""Offline Mac dictation comparison. Use the same voice versions and model on both passes.

python3 scripts/tests/noise_eval.py generate /tmp/noise-eval-v2
Feed manifest.tsv (path, reference, background, category) to the local recognizer.
python3 scripts/tests/noise_eval.py score /tmp/noise-eval-v2/manifest.tsv results.tsv
Results are path, original transcript, enhanced transcript. Both TSVs have no header.
"""

import argparse
import math
import random
import re
import subprocess
import sys
import tempfile
import wave
from array import array
from collections import Counter
from pathlib import Path

RATE = 16000
PHRASES = (
    "Do not move the meeting from Tuesday to Friday",
    "Please send twelve copies before noon tomorrow",
)
PAUSED = (
    ("Ask Maya", "to order seven more chairs"),
    ("Tell David", "do not cancel flight thirty"),
    ("Remind Sarah", "to call back at nine"),
    ("Please send James", "the five missing receipts"),
)
NUMBERS = {"5": "five", "7": "seven", "9": "nine", "12": "twelve", "30": "thirty"}
TV = "Tonight our weather forecast predicts heavy rain across southern counties"
VOICE = "Would you like coffee or tea with breakfast this morning"


def speech(voice, phrase):
    with tempfile.TemporaryDirectory(prefix="noise-eval-") as folder:
        path = str(Path(folder) / "speech.wav")
        subprocess.run(["say", "-v", voice, "--file-format=WAVE", "--data-format=LEI16@16000",
                        "-o", path, phrase], timeout=20, check=True)
        with wave.open(path) as f:
            if f.getparams()[:3] != (1, 2, RATE):
                raise ValueError("Expected mono 16 kHz PCM16")
            samples = array("h", f.readframes(f.getnframes()))
            if not any(samples):
                raise RuntimeError(f"Empty audio from say. Check {voice} and speech service access.")
            return samples


def scaled(samples, rms):
    gain = rms / math.sqrt(sum(x*x for x in samples) / len(samples))
    return [gain*x for x in samples]


def noise(kind, length):
    # Synthetic approximations of road rumble, fan hum and intermittent clatter.
    rng = random.Random(81)
    low = 0
    out = []
    for i in range(length):
        t = i / RATE
        white = rng.uniform(-1, 1)
        low = 0.92 * low + 0.08 * white
        if kind == "traffic":
            x = (low + 0.12 * white) * (1 + 0.6 * math.sin(4*t))
        elif kind == "fan":
            x = low + 0.15 * math.sin(math.tau * 120 * t) + 0.12 * white
        else:
            x = low + white * math.exp(-28 * (t % 0.37))
        out.append(x)
    return out


def mix(a, b):
    return [x + y for x, y in zip(a, b)]


def generate(folder):
    folder = folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    rows = []

    def write(category, samples, reference="", background=""):
        path = folder / f"{len(rows):02}-{category}.wav"
        gain = min(32767, 32000 / max(1, max(map(abs, samples))))
        with wave.open(str(path), "wb") as f:
            f.setparams((1, 2, RATE, 0, "NONE", ""))
            f.writeframes(array("h", (round(x*gain) for x in samples)).tobytes())
        rows.append(f"{path}\t{reference}\t{background}\t{category}\n")

    tv = speech("Daniel", TV)
    voice = speech("Karen", VOICE)
    level = 0.055

    def variants(phrase, foreground, start, size, snr, late=False):
        clean = [0.0] * size
        clean[start:start+len(foreground)] = foreground
        write("clean", clean, phrase)
        write("soft", [x * 0.1 for x in clean], phrase)
        for category in ("traffic", "fan", "household"):
            sound = scaled(noise(category, size), level * 10**(-snr/20))
            write(category, mix(clean, sound), phrase)
        for category, audio, text, db in (
            ("tv", tv, TV, -10), ("voice", voice, VOICE, -10), ("equal", voice, VOICE, 0)
        ):
            background = scaled(audio, level * 10**(db/20))
            padding = [0.0]*(size-len(background))
            track = padding + background if late else background + padding
            write(category, mix(clean, track), phrase, text)

    for phrase in PHRASES:
        foreground = scaled(speech("Samantha", phrase), level)
        size = max(len(foreground), len(tv), len(voice)) + RATE
        variants(phrase, foreground, RATE // 2, size, 0)
    write("silence", [0.0] * (RATE*4))
    write("traffic_only", scaled(noise("traffic", RATE*4), level))

    # Harder cases retain the initial suite. Alternate chatter leading and
    # trailing the target voice by two seconds, with a pause inside each take.
    for i, (first, second) in enumerate(PAUSED):
        a, b = speech("Samantha", first), speech("Samantha", second)
        target = scaled(a + b, level)
        target[len(a):len(a)] = [0.0] * (RATE // 2)
        late = bool(i % 2)
        size = len(target) + RATE * 2
        variants(first + " " + second, target, 0 if late else RATE*2, size, -6, late)
    manifest = folder / "manifest.tsv"
    manifest.write_text("".join(rows))
    return manifest


def words(text):
    return [NUMBERS.get(w, w) for w in re.findall(r"\w+", text.casefold())]


def metrics(reference, background, transcript):
    expected, actual = words(reference), words(transcript)
    # Word-level Levenshtein distance. Count missing words separately so
    # removing an entire phrase cannot masquerade as suppressing chatter.
    row = list(range(len(actual)+1))
    for i, left in enumerate(expected, 1):
        prev, row = row, [i]
        for j, right in enumerate(actual, 1):
            row.append(min(row[-1]+1, prev[j]+1, prev[j-1]+(left != right)))
    missing = Counter(expected) - Counter(actual)
    other = set(words(background)) - set(expected)
    critical = {"not", *NUMBERS.values()}
    if expected:
        critical.update((expected[0], expected[-1]))
    return (row[-1], sum(missing.values()), sum(w in other for w in actual),
            sum(missing[w] for w in critical))


def summarize(rows):
    totals = {}
    for category, reference, background, raw, enhanced in rows:
        before, after = totals.setdefault(category, [[0]*4, [0]*4])
        for transcript, counts in ((raw, before), (enhanced, after)):
            for i, value in enumerate(metrics(reference, background, transcript)):
                counts[i] += value
    return totals


def passes(totals):
    def delta(categories, index):
        return sum(totals[c][1][index] - totals[c][0][index] for c in categories)

    competing = ("tv", "voice")
    return (delta(("traffic", "fan", "household"), 0) < 0
            and all(delta([c], 0) <= 0 for c in ("clean", "soft"))
            and delta(competing, 2) < 0 and delta(competing, 1) <= 0
            and all(totals[c][1][0] == 0 for c in ("traffic_only", "silence")))


def score(manifest, results):
    expected = {}
    for line in manifest.read_text().splitlines():
        path, ref, bg, category = line.split("\t")
        if path in expected:
            raise ValueError("Duplicate fixture")
        expected[path] = category, ref, bg
    rows = []
    for line in results.read_text().splitlines():
        path, raw, enhanced = line.split("\t")
        rows.append((*expected.pop(path), raw, enhanced))
    if expected:
        raise ValueError("Missing recognition results")
    totals = summarize(rows)
    print("Original -> enhanced     word errors   missing   background   missing key words")
    for category, (before, after) in sorted(totals.items()):
        print(f"{category:22}", *(f"{a:4} -> {b:2}" for a, b in zip(before, after)))
    return passes(totals)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("generate").add_argument("folder", type=Path)
    scoring = commands.add_parser("score")
    scoring.add_argument("manifest", type=Path)
    scoring.add_argument("results", type=Path)
    args = parser.parse_args()
    if args.command == "generate":
        print(generate(args.folder))
    elif not score(args.manifest, args.results):
        sys.exit("Noise evaluation targets not met")
