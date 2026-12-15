"""Tests for catalog-blips-markers.py.

    python -I -m unittest discover -s scripts -p "test_*.py"
"""

import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


blips = load("catalog-blips-markers")


class Hashes(unittest.TestCase):
    def test_the_marker_type_names_are_their_keys(self):
        self.assertEqual(blips.joaat("markertype_cylinder"), 0x94FDAE17)
        self.assertEqual(blips.joaat("MARKERTYPE_RING"), 0xEC032ADD)
        self.assertEqual(blips.joaat("markertype_arrow"), 0x0C5B4035)

    def test_the_marker_models_are_their_keys(self):
        self.assertEqual(blips.model_key("prop_am_ic_cr_arrow_1"), 0xCD9410AF4AF8A0C9)
        self.assertEqual(blips.model_key("prop_am_ic_cr_cylinder_1"), 0x69058DC31F4CCA84)
        self.assertEqual(blips.model_key("prop_am_ic_cr_ring_1"), 0x3A281E7CF8CD503C)


class Names(unittest.TestCase):
    def test_a_name_must_hash_to_its_key(self):
        names = blips.Names()
        with self.assertRaises(ValueError):
            names.offer(0x12345678, "color_red", blips.WORD_SEARCH)

    def test_better_evidence_then_fewer_words_wins_and_the_other_is_kept(self):
        names = blips.Names()
        key = blips.joaat("color_red")
        names.offer(key, "COLOR_RED", blips.WORD_SEARCH, 1)
        names.offer(key, "color_red", blips.GAME_TEXT)
        self.assertEqual(names.get(key)[1], blips.GAME_TEXT)
        self.assertEqual(names.others.get(key), None)


class Merge(unittest.TestCase):
    STAGING = {
        "sources": {"blip_icons": "icons", "marker_types": "types"},
        "counts": {"blip_icons": 1, "blip_icons_named": 1, "marker_types": 1, "marker_types_named": 1},
        "blip_icons": [{"name": "blip_a", "hash": "0x00000001", "image": "blips/blip_a.webp"}],
        "marker_types": [{"name": "MARKERTYPE_RING", "hash": "0xEC032ADD"}],
    }

    def test_only_its_own_lists_and_their_sources_and_counts_change(self):
        catalog = {
            "game_build": "x",
            "sources": {"peds": "peds", "blip_icons": "old"},
            "counts": {"peds": 2, "blip_icons": 9},
            "peds": [{"name": "a"}, {"name": "b"}],
            "blip_icons": [{"name": "old"}],
        }
        out = blips.merge(self.STAGING, catalog)
        self.assertEqual(out["peds"], catalog["peds"])
        self.assertEqual(out["game_build"], "x")
        self.assertEqual(out["sources"], {"peds": "peds", "blip_icons": "icons", "marker_types": "types"})
        self.assertEqual(out["counts"]["peds"], 2)
        self.assertEqual(out["counts"]["blip_icons"], 1)
        self.assertEqual(out["blip_icons"][0]["name"], "blip_a")
        self.assertEqual(out["marker_types"], self.STAGING["marker_types"])
        self.assertNotIn("blip_styles", out)

    def test_pictures_are_made_relative_to_the_catalog_they_go_into(self):
        base = Path(HERE.anchor) / "catalog"
        out = blips.merge(self.STAGING, {}, base, base / "copy")
        self.assertEqual(out["blip_icons"][0]["image"], "../blips/blip_a.webp")
        out = blips.merge(self.STAGING, {}, base, base)
        self.assertEqual(out["blip_icons"][0]["image"], "blips/blip_a.webp")
        # The staging file itself is left as it was.
        self.assertEqual(self.STAGING["blip_icons"][0]["image"], "blips/blip_a.webp")


class Classes(unittest.TestCase):
    def test_the_word_after_the_prefix_or_other(self):
        self.assertEqual(blips.class_of("blip_ambient_atm", "blip_", 0), "ambient")
        self.assertEqual(blips.class_of("BLIP_STYLE_STORE_GUN", "BLIP_STYLE_", 0), "store")
        self.assertEqual(blips.class_of(None, "blip_", 0), "other")


if __name__ == "__main__":
    unittest.main()
