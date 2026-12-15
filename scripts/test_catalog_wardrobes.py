"""Tests for catalog-wardrobes.py and the wardrobes' part of sync-docs.py.

    python -I -m unittest discover -s scripts -p "test_*.py"
"""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


wardrobes = load("catalog-wardrobes")
sync = load("sync-docs")
BASE = wardrobes.BASE_STATE


def kit_line(key, items, kits, worn):
    return wardrobes.KitFile({"key": f"{key:016x}", "items": items, "kits": kits, "worn": worn})


class Labels(unittest.TestCase):
    def test_the_item_word_comes_before_the_fit_marker(self):
        self.assertEqual(wardrobes.part_item("jacketbomber_mr1_004_regular_full"), "jacketbomber")
        self.assertEqual(wardrobes.part_item("s_m_x_guard_00_tshirtpolo_mr1_000_u"), "tshirtpolo")
        # No marker: the first word.
        self.assertEqual(wardrobes.part_item("cra_frog_body"), "cra")

    def test_slots_follow_the_longest_word(self):
        self.assertEqual(wardrobes.part_slot("jacketbomber_mr1_004"), "outer")
        self.assertEqual(wardrobes.part_slot("tshirtpolo_mr1_000"), "top")
        self.assertEqual(wardrobes.part_slot("bootstactical_mr1_000"), "feet")
        self.assertEqual(wardrobes.part_slot("hatcapcasual_mr1_000"), "hat")
        self.assertEqual(wardrobes.part_slot("bracelet_fr1_000"), "wrist")
        self.assertIsNone(wardrobes.part_slot("widget_mr1_000"))

    def test_an_outfit_is_described_by_its_main_garments_in_body_order(self):
        labels = [
            "hairbob_mr1_014_full", "bootstactical_mr1_000_full", "pantscargo_mr1_001_full",
            "tshirtpolo_mr1_000_full", "jacketbomber_mr1_004_full", "invisible_tshirt_mr1_000_full",
            "hatcapcasual_mr1_000_full", "jacketbomber_alt_mr1_004_full",
        ]
        self.assertEqual(wardrobes.describe(labels), "jacketbomber · tshirtpolo · pantscargo · bootstactical · hatcapcasual")
        # A full-body piece stands for top and bottom.
        self.assertEqual(wardrobes.describe(["dresslong_fr1_000", "tshirtpolo_fr1_000", "heelsstrap_fr1_000"]), "dresslong · heelsstrap")
        self.assertEqual(wardrobes.describe(["hairbob_mr1_014"]), "body only")
        self.assertIsNone(wardrobes.describe([]))

    def test_outfit_names_are_spelled_only_from_their_hash(self):
        names = wardrobes.spelled_outfits()
        self.assertEqual(names[0x31979DC0], "outfit_00")
        self.assertEqual(names[wardrobes.joaat("outfit_03")], "outfit_03")
        self.assertEqual(names[wardrobes.joaat("outfit_000")], "outfit_000")
        self.assertNotIn(wardrobes.joaat("costume_x"), names)


class Kits(unittest.TestCase):
    def test_kits_inside_kits_expand_in_place_each_pair_once(self):
        f = kit_line(
            1,
            [[10, 0, 1], [11, 0, 1], [12, 0, 2]],
            [[100, [[10, BASE], [200, 0], [12, 7]]], [200, [[11, BASE], [10, BASE], [999, BASE]]]],
            [],
        )
        self.assertEqual(f.expand(100), [(10, BASE), (11, BASE), (12, 7)])
        self.assertEqual(f.expand(404), [])

    def test_a_kit_that_holds_itself_ends(self):
        f = kit_line(1, [[10, 0, 1]], [[100, [[100, 0], [10, BASE]]]], [])
        self.assertEqual(f.expand(100), [(10, BASE)])

    def test_the_fit_marker_most_labels_carry(self):
        f = kit_line(1, [], [], [[1, BASE, "hair_fr1_000"], [2, BASE, "shoes_fr1_001"], [3, BASE, "x_mr1_000"]])
        self.assertEqual(f.fit(), "fr1")


def ped(name, key, joaat, cls="Gang members"):
    return {"name": name, "hash": f"0x{key:016X}", "joaat": f"0x{joaat:08X}", "class": cls}


class Build(unittest.TestCase):
    def setUp(self):
        self.catalog = {
            "peds": [
                ped("player_story000_00", 0xA, 0xA0, "Story protagonists"),
                ped("player_story000_01", 0xB, 0xB0, "Story protagonists"),
                ped("g_m_y_guard_00", 0xC, 0xC0),
                ped(None, 0xD, 0xD0),
                ped("a_m_y_nokit_00", 0xE, 0xE0),
            ],
            "clothing": [
                {"name": "garment_s01_hatbucket_fr1_001_001", "hash": "0x00000010", "character": "Lucia"},
                {"name": None, "hash": "0x00000011", "character": "Unknown", "stats": {"Category": "hats"}},
                {"name": None, "hash": "0x00000012", "character": "Unknown"},
                {"name": None, "hash": "0x00000013", "character": "Unknown"},
                {"name": None, "hash": "0x00000099", "character": "Unknown"},
            ],
        }
        shoes = wardrobes.joaat("shoes")
        self.kits = {
            0xA: kit_line(0xA, [[0x10, 0, shoes], [0x11, 0, 0x1234]], [[1, [[0x10, BASE], [0x11, BASE]]]],
                          [[0x10, BASE, "hatbucket_fr1_001_full"], [0x11, BASE, "shoesflat_fr1_000_full"]]),
            0xB: kit_line(0xB, [[0x11, 0, 0x1234], [0x12, 0, 0x1234]], [[2, [[0x12, BASE]]]], [[0x12, BASE, "bootswork_mr1_000"]]),
            0xC: kit_line(0xC, [[0x12, 0, 0x1234], [0x13, 0, shoes], [0x20, 0, shoes]],
                          [[3, [[0x13, BASE], [4, 0]]], [4, [[0x20, 0x77], [0x12, BASE]]]],
                          [[0x20, 0x77, "g_m_y_guard_00_tshirtpolo_mr1_000_u"]]),
            0xD: kit_line(0xD, [[0x13, 0, shoes]], [[5, [[0x13, BASE]]]], []),
        }
        self.table = {
            0xA0: [(wardrobes.joaat("outfit_00"), 1, 1, 0.97299999)],
            0xB0: [(0x459CAB43, 2, 0, 0.0)],
            0xC0: [(wardrobes.joaat("outfit_01"), 3, 1, 1.0), (wardrobes.joaat("outfit_02"), 4, 0, 0.5)],
            0xD0: [(wardrobes.joaat("outfit_00"), 5, 1, 1.0)],
            0xE0: [(wardrobes.joaat("outfit_00"), 6, 1, 1.0)],
            0xF0: [(0x1, 1, 1, 1.0)],
        }
        self.report = wardrobes.build(self.catalog, self.kits, self.table, ("shoes",))
        self.peds = {p["name"] or p["hash"]: p for p in self.catalog["peds"]}
        self.clothing = {c["hash"]: c for c in self.catalog["clothing"]}

    def test_each_ped_gets_its_outfits_and_their_pieces(self):
        w = self.peds["g_m_y_guard_00"]["wardrobe"]
        self.assertEqual(w["items"], 3)
        first, second = w["outfits"]
        self.assertEqual(first[:5], [f"0x{wardrobes.joaat('outfit_01'):08X}", "outfit_01", 1, 1.0, "tshirtpolo"])
        self.assertEqual([w["pieces"][i][0] for i in first[5]], ["0x00000013", "0x00000020", "0x00000012"])
        # An unpicked outfit has no weight; a piece in a state other than base names it.
        self.assertEqual(second[2:4], [0, None])
        self.assertEqual(w["pieces"][second[5][0]], ["0x00000020", "shoes", "tshirtpolo", "0x00000077"])
        # Trailing nulls are left out; an unknown category keeps its hash; clothing links by name or key.
        self.assertEqual(w["pieces"][first[5][2]], ["0x00000012", "0x00001234", None, None, "0x00000012"])
        self.assertEqual(self.peds["player_story000_00"]["wardrobe"]["outfits"][0][3], 0.973)
        self.assertEqual(self.peds["player_story000_00"]["wardrobe"]["pieces"][0][4], "garment_s01_hatbucket_fr1_001_001")

    def test_no_name_is_made_up_and_a_ped_without_a_kit_keeps_its_outfits(self):
        self.assertEqual(self.peds["player_story000_01"]["wardrobe"]["outfits"][0][:2], ["0x459CAB43", None])
        nokit = self.peds["a_m_y_nokit_00"]["wardrobe"]
        self.assertEqual((nokit["items"], nokit["outfits"][0][5], nokit["pieces"]), (0, [], []))
        self.assertIn("wardrobe", self.peds["0x000000000000000D"])
        self.assertEqual(self.report["models_not_peds"], 1)
        self.assertEqual(self.report["peds"], 5)

    def test_clothing_learns_its_peds_and_whose_it_is(self):
        named = self.clothing["0x00000010"]
        self.assertEqual((named["peds"], named["peds_count"], named["character"]), (["player_story000_00"], 1, "Lucia"))
        both = self.clothing["0x00000011"]
        self.assertEqual((both["peds"], both["character"]), (["player_story000_00", "player_story000_01"], "Both"))
        self.assertEqual(both["stats"], {"Category": "hats", "Drawable": "shoesflat_fr1_000_full"})
        jason = self.clothing["0x00000012"]
        self.assertEqual((jason["peds"], jason["character"]), (["player_story000_01", "g_m_y_guard_00"], "Jason"))
        # Peds with no name come after the named, by their key.
        street = self.clothing["0x00000013"]
        self.assertEqual((street["peds"], street["character"]), (["g_m_y_guard_00", "0x000000000000000D"], wardrobes.OTHER_PEDS))
        self.assertEqual(self.clothing["0x00000099"]["character"], "Unknown")
        self.assertNotIn("peds", self.clothing["0x00000099"])
        self.assertEqual((self.report["unnamed_owned"], self.report["unnamed_unknown"]), (3, 1))

    def test_a_second_run_gives_the_same(self):
        before = json.dumps(self.catalog, sort_keys=True)
        wardrobes.build(self.catalog, self.kits, self.table, ("shoes",))
        self.assertEqual(json.dumps(self.catalog, sort_keys=True), before)

    def test_the_owners_list_is_cut_short(self):
        catalog = {"peds": [ped(f"p_{i:02d}", 0x100 + i, 0x200 + i) for i in range(15)],
                   "clothing": [{"name": None, "hash": "0x00000031", "character": "Unknown"}]}
        kits = {0x100 + i: kit_line(0x100 + i, [[0x31, 0, 0]], [], []) for i in range(15)}
        wardrobes.build(catalog, kits, {})
        item = catalog["clothing"][0]
        self.assertEqual((len(item["peds"]), item["peds_count"], item["peds"][0]), (wardrobes.PEDS_LISTED, 15, "p_00"))


class Sync(unittest.TestCase):
    def test_wardrobes_go_to_the_details_file_and_catalog_json_keeps_their_summary(self):
        w = {"items": 9, "outfits": [["0x31979DC0", "outfit_00", 1, 1.0, "x", [0]], ["0x459CAB43", None, 0, None, None, []]], "pieces": [["0x1", "shoes"]]}
        out = {"peds": [{"name": "a", "hash": "0x1", "wardrobe": w}, {"name": None, "hash": "0x2"}]}
        with tempfile.TemporaryDirectory() as folder:
            counts = sync.write_details(out, Path(folder))
            lines = (Path(folder) / "peds-details.jsonl").read_text(encoding="utf-8").splitlines()
        self.assertEqual([json.loads(line) for line in lines], [{"slug": "a", "wardrobe": w}])
        self.assertEqual(out["peds"][0]["wardrobe"], {"items": 9, "outfits": 2, "picked": 1, "names": ["outfit_00", "0x459CAB43"]})
        self.assertNotIn("wardrobe", out["peds"][1])
        self.assertEqual(counts, {"peds": 1, "wardrobes": {"peds": 1, "outfits": 2}})


if __name__ == "__main__":
    unittest.main()
