"""Tests for catalog-clothing.py and catalog-clothing-pictures.py.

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


clothing = load("catalog-clothing")
pictures = load("catalog-clothing-pictures")


class Classify(unittest.TestCase):
    def check(self, name, **expected):
        got = clothing.classify(name)
        for key, value in expected.items():
            self.assertEqual(got[key], value, f"{name}: {key}")

    def test_the_usual_six_parts(self):
        self.check("garment_s01_jacketbomber_mr1_004_029", kind="garment", character="Jason", category="jackets",
                   type="jacketbomber", model="004", variant="029")
        self.check("garment_s01_shadessquare_fr1_004_029", character="Lucia", category="shades", **{"class": "Eyewear"})

    def test_a_third_number_stays_with_the_variant(self):
        self.check("garment_s01_hatcapcasual_fr1_001_036_555", category="hats", model="001", variant="036_555")
        self.check("garment_s01_tshirtcrewneck_fr1_015_001_001", category="tshirts", model="015", variant="001_001")

    def test_nails_keep_their_length_in_the_variant(self):
        self.check("garment_s01_fingernailsnatural_fr1_000_short_423_001", category="fingernails",
                   model="000", variant="short_423_001", **{"class": "Gloves and nails"})

    def test_a_name_with_a_model_and_no_variant(self):
        self.check("garment_s01_lingeriebodysuit_fr1_001", category="fullbody", model="001", variant=None)

    def test_names_without_the_season_or_the_usual_marker(self):
        self.check("garment_undiesgstring_fr1_004_018_004_0001", category="undies", model="004", variant="018_004_0001")
        self.check("garment_phone_f_001", character="Lucia", category="phone", model="001")
        self.check("garment_s01_parachuterambag_orange_001", character="Both", category="parachute", model=None,
                   variant="orange_001")

    def test_longest_start_wins(self):
        self.assertEqual(clothing.category_of_type("braceletbangle")[0], "bracelets")
        self.assertEqual(clothing.category_of_type("brabikini")[0], "bras")
        self.assertEqual(clothing.category_of_type("shirtcasual")[0], "shirts")
        self.assertEqual(clothing.category_of_type("sweatshirtcrewneck")[0], "sweatshirts")
        self.assertEqual(clothing.category_of_type("shortsports")[0], "shorts")
        self.assertEqual(clothing.category_of_type("shoessneakers")[0], "shoes")
        self.assertIsNone(clothing.category_of_type("zzz"))

    def test_an_unknown_type_is_other(self):
        self.check("garment_s01_zzzthing_mr1_001_001", **{"class": "Other"}, category=None)

    def test_the_item_record_category_wins(self):
        got = clothing.classify("garment_s01_shirtcrop_fr1_001_001", "tshirts")
        self.assertEqual((got["category"], got["class"]), ("tshirts", "Tops"))

    def test_costumes(self):
        self.check("costume_sh_ch1_wardrobe_mr1_001", kind="costume", character="Jason", type="sh_ch1_wardrobe",
                   model="001", **{"class": "Costumes"})
        self.check("costume_m_ch4_moneyescort_mr1_002", character="Jason", type="m_ch4_moneyescort", model="002")
        self.check("costume_mannequin_sg109_launch_f_00", character="Lucia", type="mannequin_sg109_launch", model="00")
        self.check("costume_s01_rob_veh_f_001a", character="Lucia", type="s01_rob_veh", model="001a")


class Build(unittest.TestCase):
    def test_entries_hashes_sources_and_known_names(self):
        rows = [
            {"name": "GARMENT_S01_SHADESSQUARE_MR1_004_029", "joaat": "0x14D06DCA"},
            {"name": "costume_sh_ch1_wardrobe_mr1_001"},
            {"name": "vehiclemod_something_01"},
        ]
        known = ["garment_s01_jacketbomber_mr1_001_001", "garment_s01_jacketbomber_mr1_001_002"]
        keys = {clothing.joaat(known[0])}
        out, report = clothing.build(rows, keys, known)
        self.assertEqual([e["name"] for e in out], [
            "costume_sh_ch1_wardrobe_mr1_001",
            "garment_s01_jacketbomber_mr1_001_001",
            "garment_s01_shadessquare_mr1_004_029",
        ])
        self.assertEqual(out[2]["hash"], "0x14D06DCA")
        self.assertEqual(out[2]["stats"], {"Category": "shades", "Type": "shadessquare", "Model": "004", "Variant": "029"})
        self.assertEqual([e["source"] for e in out], ["game-memory", "known-names", "game-memory"])
        self.assertTrue(out[0]["costume"])
        self.assertNotIn("costume", out[1])
        self.assertEqual(report["known_added"], 1)

    def test_a_costume_lists_its_elements(self):
        costume = "costume_sh_ch1_wardrobe_mr1_001"
        shades = "garment_s01_shadessquare_mr1_004_029"
        outfits = {clothing.joaat(costume): [(clothing.joaat(shades), None), (0xABCDEF01, None), (0x12345678, "garment_x")]}
        out, _ = clothing.build([{"name": costume}, {"name": shades}], outfits=outfits)
        self.assertEqual(out[0]["stats"]["Category"], "outfit")
        self.assertEqual(out[0]["stats"]["Elements"], [shades, "0xABCDEF01", "garment_x"])
        self.assertNotIn("Elements", out[1]["stats"])

    def test_items_with_no_name_come_last_known_by_their_key(self):
        shades = "garment_s01_shadessquare_mr1_004_029"
        items = {
            clothing.joaat(shades): clothing.joaat("shades"),
            0xABCDEF01: clothing.joaat("tshirts"),
            0x00000002: clothing.joaat("tshirts"),
            0x00000003: clothing.joaat("bras"),
            0x00000004: clothing.joaat("vehicles"),  # not a clothing category
        }
        out, report = clothing.build([{"name": shades}], items=items)
        self.assertEqual([e["name"] for e in out], [shades, None, None, None])
        self.assertEqual(report["unnamed"], 3)
        # By category, then key.
        self.assertEqual([e["hash"] for e in out[1:]], ["0x00000003", "0x00000002", "0xABCDEF01"])
        self.assertEqual(out[2], {
            "name": None,
            "hash": "0x00000002",
            "display_name": "Unnamed tshirts 0x00000002",
            "class": "Tops",
            "character": "Unknown",
            "stats": {"Category": "tshirts"},
            "source": "unnamed",
        })
        self.assertEqual(out[1]["class"], "Underwear and swimwear")
        named_only, report = clothing.build([{"name": shades}], items=items, unnamed=False)
        self.assertEqual(len(named_only), 1)
        self.assertEqual(report["unnamed"], 0)

    def test_a_wrong_hash_or_name_is_reported(self):
        _, report = clothing.build([{"name": "garment_s01_a_mr1_001_001", "joaat": "0x00000001"}, {"name": "garment_s01_é"}])
        self.assertEqual(report["bad_hash"], ["garment_s01_a_mr1_001_001"])
        self.assertEqual(report["refused"], ["garment_s01_é"])


class Pictures(unittest.TestCase):
    def test_texture_key(self):
        self.assertEqual(pictures.texture_key("airbus"), 0xEEBAE6AD3830E800)
        self.assertEqual(pictures.texture_key("AIRBUS"), 0xEEBAE6AD3830E800)

    def test_spellings_cover_the_name_and_its_type(self):
        entry = clothing.entry("garment_s01_jacketbomber_mr1_004_029", "game-memory")
        texts = {text for _, text in pictures.spellings(entry)}
        for text in ("garment_s01_jacketbomber_mr1_004_029", "grid_sml_l_garment_s01_jacketbomber_mr1_004_029",
                     "jacketbomber", "garment_s01_jacketbomber_mr1_004", "jackets"):
            self.assertIn(text, texts)


if __name__ == "__main__":
    unittest.main()
