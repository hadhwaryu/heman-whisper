import tempfile
import unittest
import wave
from pathlib import Path

import noise_eval as ev


class TestNoiseEvaluation(unittest.TestCase):
    def test_word_errors_and_foreground_losses(self):
        expected = "Do not send twelve copies"
        self.assertEqual(ev.metrics(expected, "rain this evening", "Do not send 12 copies."), (0, 0, 0, 0))
        self.assertEqual(ev.metrics(expected, "rain this evening", "Do send rain copies"), (2, 2, 1, 2))

    def test_acceptance(self):
        rows = [(key, "do not move", "rain", "do not move rain", "do not move")
                for key in ("clean", "soft", "traffic", "fan", "household", "tv", "voice", "equal")]
        rows.extend([("silence", "", "", "", ""), ("traffic_only", "", "", "", "")])
        self.assertTrue(ev.passes(ev.summarize(rows)))
        for idx in range(len(rows)):
            key, ref, bg, raw, _ = rows[idx]
            changed = rows.copy()
            changed[idx] = (key, ref, bg, raw, "rain rain")
            self.assertEqual(ev.passes(ev.summarize(changed)), key == "equal")

    def test_manifest(self):
        with tempfile.TemporaryDirectory(prefix="noise-eval-") as folder:
            manifest = ev.generate(Path(folder))
            rows = [line.split("\t") for line in manifest.read_text().splitlines()]
            self.assertEqual(len(rows[:18]), 18)
            self.assertEqual(len(rows[18:]), 32)
            self.assertEqual(len({r[1] for r in rows[18:]}), 4)
            self.assertEqual({r[3] for r in rows}, {
                "traffic", "fan", "household", "clean", "soft", "tv",
                "voice", "equal", "silence", "traffic_only",
            })
            for wav, reference, background, category in rows:
                with wave.open(wav) as f:
                    self.assertEqual(f.getparams()[:3], (1, 2, 16000))
                    self.assertGreater(f.getnframes(), 16000)
                self.assertEqual(bool(background), category in {"tv", "voice", "equal"})
                self.assertEqual(bool(reference), category not in {"silence", "traffic_only"})


if __name__ == "__main__":
    unittest.main()
