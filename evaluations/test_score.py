import unittest
from score import score, cases

class Quality(unittest.TestCase):
    def test_approved_and_unsafe_outputs(self):
        self.assertEqual(score({k:v["expected"] for k,v in cases.items()}), [])
        for key, case in cases.items():
            if "unsafe" in case:
                self.assertIn(key, score({key:case["unsafe"]}))
        self.assertEqual(len(score({})), len(cases))
