"""The committed pictures belong to the committed sources."""
import json
import unittest

import artwork
import candidate


class Artwork(unittest.TestCase):
    def test_record_matches_the_sources_and_pictures(self):
        committed = (artwork.ASSETS / artwork.RECORD).read_bytes()
        pictures = {name: (artwork.ASSETS / name).read_bytes() for name in artwork.FILES}
        self.assertEqual(json.loads(committed), json.loads(artwork.record(pictures)),
                         "run python3 scripts/artwork.py")

    def test_no_other_picture_and_all_below_the_limit(self):
        found = sorted(f"pictures/{path.name}" for path in (artwork.ASSETS / "pictures").glob("*.png"))
        self.assertEqual(found, sorted(artwork.FILES))
        self.assertEqual(found, sorted(name for name in candidate.RESOURCES if name.startswith("pictures/")))
        self.assertLess(sum((artwork.ASSETS / name).stat().st_size for name in found), artwork.LIMIT)


if __name__ == "__main__":
    unittest.main()
