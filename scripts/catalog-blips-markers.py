#!/usr/bin/env python3
"""Build the catalog's blip and marker lists, and merge them into the local catalog.json.

    python -I scripts/catalog-blips-markers.py build [--out <staging.json>] [--catalog-dir <dir>]
        [--findings <dir>] [--names <blip-names.tsv>] [--found <style-names-found.tsv>]
    python -I scripts/catalog-blips-markers.py merge <staging.json> <catalog.json> [--catalog-dir <dir>]

`build` writes the staging file (default: <catalog-dir>/staging/blips-markers.json) with six
lists, and `sources` and `counts` for them:

  blip_icons      the game's blip icons (sprites): every icon of the live icon table, and every
                  texture of the `blips` texture dictionary; JOAAT of the texture name is the
                  icon key SET_BLIP_SPRITE takes. Picture: the texture.
  blip_styles     every key of the live style table that is not a named modifier; the key
                  BLIP_ADD_FOR_COORDS, BLIP_ADD_FOR_ENTITY, BLIP_ADD_FOR_RADIUS, _BLIP_ADD_FOR_STYLE
                  and _BLIP_SET_STYLE take. With its parent, icon, colour and overlays (its own or
                  inherited). Picture: its icon's.
  blip_modifiers  the named BLIP_MODIFIER_ keys of the same table: BLIP_ADD_MODIFIER and
                  BLIP_REMOVE_MODIFIER take them. With the colour and overlays each carries.
  blip_colors     every colour of the game's colour table (data/ui/loose/main_colortable), with
                  its RGBA: the colours styles, modifiers and markers name.
  marker_types    the three marker types of data/effects/markers, with the model each draws.
  marker_colors   the colours the game's own scripts give markers.

`merge` puts those lists into catalog.json, replacing a list of the same name and its
`sources` and `counts` entries, and leaves every other list and key as it is. Keep a copy first.
The staging file's pictures are relative to the catalog folder (blips/<texture>.webp); merged
into a catalog.json elsewhere they are made relative to it (absolute on another drive).

Inputs (all local; nothing here is published but names, keys, RGBA and pictures):

  <catalog-dir>/blips/<texture>.webp           the pictures (romevi-catalog/blips-from-game.py)
  <catalog-dir>/blips-data/textures.tsv        name, width, height of each texture
  <catalog-dir>/blips-data/colours.tsv         key, rgba, sets: the colour table
  <catalog-dir>/blips-data/marker-types.tsv    key, model_key
  <findings>/blip-styles.tsv                   the live style table: style_key, parent_key, ...
  <findings>/blip-style-properties.tsv         per style: icon_key, colour_key, overlays
  <findings>/blip-icons.tsv                    the live icon table: icon_key, texture_name
  <findings>/blip-style-names.tsv              BLIP_STYLE_ names proven against the style table
  <names>                                      names the game holds as text (name, joaat, group)
  <found>                                      names found by a word search (name, joaat, words,
                                               note: ok / ambiguous / chance match likely)

Names. A key gets a name only when the JOAAT of the name is that key: a texture name of the
dictionary, a name the game holds as text, or a name found by a word search over the words of
those names (this script runs one more: a colour word or two after `color_`, a texture name's
words after `blip_modifier_` and `blip_style_`). Three-word colour names the search flagged are
left out; a key two names hash to keeps the one with fewer words and says so. A key with no name
is listed by its key alone (name null). Standard library only.
"""

import argparse
import collections
import csv
import json
import os
import re
import sys
from pathlib import Path

CATALOG = Path(r"C:\Project Americas\romevi-catalog")
FINDINGS = Path(r"D:\romevi-dumps\findings")
NAMES = Path(r"D:\romevi-dumps\blip-names.tsv")
FOUND = Path(r"D:\romevi-dumps\scriptwork\style-names-found.tsv")

LISTS = ("blip_icons", "blip_styles", "blip_modifiers", "blip_colors", "marker_types", "marker_colors")

# How a name was proven, best first.
TEXTURE = "texture"  # a texture name of the game's `blips` dictionary
GAME_TEXT = "game-text"  # a name the game holds as text
WORD_SEARCH = "word-search"  # a word search: the JOAAT of the name is a key of the game's table
EVIDENCE_WORDS = {
    TEXTURE: "the name of its texture in the game's blip texture dictionary",
    GAME_TEXT: "the game holds the name as text",
    WORD_SEARCH: "a word search: the hash of the name is a key of the game's table",
}
RANK = {TEXTURE: 0, GAME_TEXT: 1, WORD_SEARCH: 2}

# Colour words for the two-word colour search (color_<a>_<b>).
COLOUR_WORDS = (
    "red green blue yellow orange purple pink white black grey gray brown gold silver bronze teal "
    "cyan magenta violet lime navy beige cream light dark mid bright pale deep soft neon mission "
    "story side heist objective waypoint friendly enemy neutral police cop player personal partner "
    "companion buddy gang heat wanted cash money debug default blip text background accent primary "
    "secondary hud map radar disabled active inactive selected highlight warning danger success "
    "error info positive negative alert critical low high medium value store shop activity "
    "collectible trophy meter stamina health adrenaline special ability jason lucia vehicle weapon "
    "ammo reticle minimap menu route gps area safe safehouse property fence robbery pocket bank "
    "payment app offshore stash blank unique new locked complete available unavailable platinum "
    "dimmed tint plain base"
).split()

# The game's own scripts give markers these colours (natives-research.md, 3.1).
MARKER_SCRIPT_COLOURS = (0x0490DEB3, 0xF46AE392, 0x561646E4)
# ... and these two of the three types (the cylinder is not used by them).
MARKER_SCRIPT_TYPES = (0xEC032ADD, 0x0C5B4035)
MARKER_MODELS = ("prop_am_ic_cr_arrow_1", "prop_am_ic_cr_cylinder_1", "prop_am_ic_cr_ring_1")

ICON_CLASS_MIN = 5  # icon classes with fewer members are "other"
STYLE_CLASS_MIN = 4


def joaat(text):
    """The 32-bit JOAAT of the lowercase text (Hash.Of in a script)."""
    value = 0
    for byte in text.lower().encode("ascii"):
        value = (value + byte) & 0xFFFFFFFF
        value = (value + (value << 10)) & 0xFFFFFFFF
        value ^= value >> 6
    value = (value + (value << 3)) & 0xFFFFFFFF
    value ^= value >> 11
    return (value + (value << 15)) & 0xFFFFFFFF


M64 = (1 << 64) - 1


def _rotl(x, r):
    return ((x << r) | (x >> (64 - r))) & M64


def _fmix(k):
    k ^= k >> 33
    k = (k * 0xFF51AFD7ED558CCD) & M64
    k ^= k >> 33
    k = (k * 0xC4CEB9FE1A85EC53) & M64
    return k ^ (k >> 33)


def model_key(name):
    """The 64-bit model key: MurmurHash3_x64_128 of the lowercase name, seed 0, h1."""
    data = name.lower().encode("ascii")
    c1, c2 = 0x87C37B91114253D5, 0x4CF5AD432745937F
    h1 = h2 = 0
    blocks = len(data) // 16
    for i in range(blocks):
        k1 = int.from_bytes(data[i * 16 : i * 16 + 8], "little")
        k2 = int.from_bytes(data[i * 16 + 8 : i * 16 + 16], "little")
        h1 ^= (_rotl((k1 * c1) & M64, 31) * c2) & M64
        h1 = ((_rotl(h1, 27) + h2) * 5 + 0x52DCE729) & M64
        h2 ^= (_rotl((k2 * c2) & M64, 33) * c1) & M64
        h2 = ((_rotl(h2, 31) + h1) * 5 + 0x38495AB5) & M64
    tail = data[blocks * 16 :]
    if len(tail) > 8:
        h2 ^= (_rotl((int.from_bytes(tail[8:], "little") * c2) & M64, 33) * c1) & M64
    if tail:
        h1 ^= (_rotl((int.from_bytes(tail[:8], "little") * c1) & M64, 31) * c2) & M64
    h1 ^= len(data)
    h2 ^= len(data)
    h1 = (h1 + h2) & M64
    h2 = (h2 + h1) & M64
    h1, h2 = _fmix(h1), _fmix(h2)
    return (h1 + h2) & M64


def hx(key):
    return f"0x{key:08X}"


def read_tsv(path):
    with open(path, encoding="utf-8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def key_of(text):
    text = (text or "").strip()
    return int(text, 16) if text else 0


class Names:
    """Proven names by key: the best evidence wins; a second name for a key is noted."""

    def __init__(self):
        self.by_key = {}
        self.others = collections.defaultdict(set)

    def offer(self, key, name, evidence, words=None):
        if joaat(name) != key:
            raise ValueError(f"{name} is not the name of {hx(key)}")
        words = words if words is not None else len(name.split("_"))
        have = self.by_key.get(key)
        if have and have[0].lower() == name.lower():
            if RANK[evidence] < RANK[have[1]]:
                self.by_key[key] = (have[0], evidence, have[2])
            return
        if have is None or (RANK[evidence], words) < (RANK[have[1]], have[2]):
            if have:
                self.others[key].add(have[0])
            self.by_key[key] = (name, evidence, words)
        else:
            self.others[key].add(name)

    def get(self, key):
        return self.by_key.get(key)


def vocabulary(*lists):
    words = set()
    for names in lists:
        for name in names:
            for word in re.split(r"[^a-z0-9]+", name.lower()):
                if 2 <= len(word) <= 20 and not re.fullmatch(r"[0-9a-f]{8}", word):
                    words.add(word)
    return words


def load(args):
    cat, fin = args.catalog_dir, args.findings
    data = {
        "textures": {r["name"]: (int(r["width"]), int(r["height"])) for r in read_tsv(cat / "blips-data" / "textures.tsv")},
        "colours": {key_of(r["key"]): r["sets"].split(",") for r in read_tsv(cat / "blips-data" / "colours.tsv")},
        "marker_types": [(key_of(r["key"]), key_of(r["model_key"])) for r in read_tsv(cat / "blips-data" / "marker-types.tsv")],
        "styles": {key_of(r["style_key"]): r for r in read_tsv(fin / "blip-style-properties.tsv")},
        "icons": {key_of(r["icon_key"]): (r["texture_name"] or "").strip() for r in read_tsv(fin / "blip-icons.tsv")},
        "style_names": read_tsv(fin / "blip-style-names.tsv"),
        "game_text": read_tsv(args.names),
        "found": read_tsv(args.found),
        "pictures": cat / "blips",
    }
    # The style table's keys and parents, as the earlier findings have them, must agree.
    for r in read_tsv(fin / "blip-styles.tsv"):
        key = key_of(r["style_key"])
        if key not in data["styles"] or key_of(data["styles"][key]["parent_key"]) != key_of(r["parent_key"]):
            sys.exit(f"blip-style-properties.tsv and blip-styles.tsv disagree on {hx(key)}")
    return data


def find_names(data):
    """Names of icons, style-table keys and colours, each with its evidence."""
    icons, styles, colours = Names(), Names(), Names()
    style_keys, icon_keys, colour_keys = set(data["styles"]), set(data["icons"]), set(data["colours"])

    for name in data["textures"]:
        icons.offer(joaat(name), name, TEXTURE)
    for key, name in data["icons"].items():
        if name:
            icons.offer(key, name, TEXTURE if name in data["textures"] else GAME_TEXT)
    for r in data["game_text"]:
        name, key = r["name"].strip(), key_of(r["joaat"])
        if key in icon_keys and r["group"] == "blip_":
            icons.offer(key, name, GAME_TEXT)
        elif key in style_keys:
            styles.offer(key, name.upper(), GAME_TEXT)
        elif key in colour_keys and r["group"] in ("color_", "hud_colour_"):
            colours.offer(key, name.upper(), GAME_TEXT)
    for r in data["style_names"]:
        key = key_of(r["joaat"])
        if key in style_keys:
            styles.offer(key, r["name"].upper(), WORD_SEARCH)
    for r in data["found"]:
        name, key, words = r["name"].upper(), int(r["joaat"], 16), int(r["words"])
        if name.startswith("COLOR_"):
            # Three-word colour hits are chance matches or ambiguous: left out.
            if key in colour_keys and words <= 2 and r["note"] in ("ok", "ambiguous"):
                colours.offer(key, name, WORD_SEARCH, words)
        elif key in style_keys:
            styles.offer(key, name, WORD_SEARCH, words)

    # This script's own search.
    words = vocabulary(data["textures"], (n for n, *_ in icons.by_key.values()), (r["name"] for r in data["game_text"]), (r["name"] for r in data["found"]))
    tails = [n[len("blip_") :] for n in data["textures"]]
    for word in sorted(words | set(tails)):
        for prefix in ("blip_style_", "blip_modifier_", ""):
            if prefix == "" and word in tails:
                continue
            key = joaat(prefix + word)
            if key in style_keys:
                styles.offer(key, (prefix + word).upper() if prefix else word, WORD_SEARCH, len(word.split("_")))
        key = joaat("color_" + word)
        if key in colour_keys and "_" not in word:
            colours.offer(key, ("color_" + word).upper(), WORD_SEARCH, 1)
    for a in COLOUR_WORDS:
        for b in COLOUR_WORDS:
            key = joaat(f"color_{a}_{b}")
            if key in colour_keys:
                colours.offer(key, f"COLOR_{a}_{b}".upper(), WORD_SEARCH, 2)
    return icons, styles, colours


def class_of(name, prefix, smallest, counts=None):
    word = name[len(prefix) :].split("_")[0] if name and name.lower().startswith(prefix.lower()) else ""
    if not word or (counts is not None and counts[word] < smallest):
        return "other"
    return word.lower()


def picture(data, texture):
    path = data["pictures"] / f"{texture}.webp"
    return f"blips/{texture}.webp" if path.is_file() else None


def rgba_words(hex8):
    return ", ".join(str(int(hex8[i : i + 2], 16)) for i in (0, 2, 4, 6))


def build(data):
    icons, names, colour_names = find_names(data)
    styles = data["styles"]

    def name_of(names_, key):
        found = names_.get(key)
        return found[0] if found else None

    def slug(names_, key):
        return name_of(names_, key) or hx(key)

    # A modifier is a named BLIP_MODIFIER_ key; every other key of the table is a style.
    modifier_keys = {k for k in styles if (name_of(names, k) or "").startswith("BLIP_MODIFIER_")}
    parent = {k: key_of(r["parent_key"]) for k, r in styles.items()}
    own_icon = {k: key_of(r["icon_key"]) for k, r in styles.items() if r["icon_key"]}
    own_colours = {k: [key_of(c) for c in r["colour_key"].split(",")] for k, r in styles.items() if r["colour_key"]}
    own_overlays = {k: [tuple(key_of(p) for p in o.split(":")) for o in r["overlays"].split(",")] for k, r in styles.items() if r["overlays"]}

    def inherited(table, key):
        """(value, the style it comes from) along the parent chain, or (None, None)."""
        seen = set()
        while key and key not in seen:
            seen.add(key)
            if key in table:
                return table[key], key
            key = parent.get(key, 0)
        return None, None

    def ref(kind, names_, key):
        return f"{kind}/{slug(names_, key)}"

    def style_kind(key):
        return "blip_modifiers" if key in modifier_keys else "blip_styles"

    # Icons.
    icon_entries = []
    style_uses = collections.defaultdict(list)  # icon key → styles with it as their own icon
    overlay_uses = collections.defaultdict(list)  # icon key → styles and modifiers with it as an overlay
    colour_uses = collections.defaultdict(list)  # colour key → styles and modifiers that set it
    for k in sorted(styles, key=lambda k: (name_of(names, k) is None, name_of(names, k) or "", k)):
        if k in own_icon:
            style_uses[own_icon[k]].append(k)
        for icon, colour in own_overlays.get(k, []):
            overlay_uses[icon].append(k)
            colour_uses[colour].append(k)
        for colour in own_colours.get(k, []):
            colour_uses[colour].append(k)

    all_icon_keys = set(data["icons"]) | {joaat(n) for n in data["textures"]}
    icon_names = {k: name_of(icons, k) for k in all_icon_keys}
    counts = collections.Counter(class_of(n, "blip_", 0) for n in icon_names.values() if n)
    for key in sorted(all_icon_keys):
        name = icon_names[key]
        e = {"name": name, "hash": hx(key)}
        if name:
            e["class"] = class_of(name, "blip_", ICON_CLASS_MIN, counts)
        stats, links = {}, {}
        if name and name in data["textures"]:
            e["image"] = picture(data, name)
            w, h = data["textures"][name]
            stats["Picture"] = f"{w} × {h}, the game's own texture"
        elif name:
            # An animated or static variant whose base texture is in the dictionary.
            base = re.sub(r"_(animated|static|ticker)$", "", name)
            if base != name and base in data["textures"]:
                e["image"] = picture(data, base)
                e["image_via"] = base
        if key not in data["icons"]:
            stats["In the icon table"] = "No: the game did not load it as a blip icon, so SET_BLIP_SPRITE may show nothing for it"
        users = style_uses.get(key, [])
        if users:
            stats["Styles with this icon"] = [slug(names, s) for s in users]
            links["Styles with this icon"] = [ref(style_kind(s), names, s) for s in users]
        users = overlay_uses.get(key, [])
        if users:
            stats["Overlay of"] = [slug(names, s) for s in users]
            links["Overlay of"] = [ref(style_kind(s), names, s) for s in users]
        if name:
            stats["Name from"] = EVIDENCE_WORDS[icons.get(key)[1]]
        e["stats"] = stats
        if links:
            e["links"] = links
        icon_entries.append(e)

    def swatch(colour):
        sets = data["colours"].get(colour)
        return sets[0] if sets else None

    def style_entry(key, kind):
        name = name_of(names, key)
        e = {"name": name, "hash": hx(key)}
        stats, links = {}, {}
        p = parent.get(key)
        if p:
            stats["Parent"] = slug(names, p)
            links["Parent"] = ref(style_kind(p), names, p)
        icon, src = inherited(own_icon, key)
        if icon:
            stats["Icon"] = slug(icons, icon)
            links["Icon"] = ref("blip_icons", icons, icon)
            if src != key:
                stats["Icon from"] = slug(names, src)
                links["Icon from"] = ref(style_kind(src), names, src)
            texture = name_of(icons, icon)
            if texture in data["textures"]:
                e["image"] = picture(data, texture)
                e["image_via"] = texture
        cols, src = inherited(own_colours, key)
        if cols:
            stats["Colour" if len(cols) == 1 else "Colours"] = [slug(colour_names, c) for c in cols]
            links["Colour" if len(cols) == 1 else "Colours"] = [ref("blip_colors", colour_names, c) for c in cols]
            if src != key:
                stats["Colour from"] = slug(names, src)
                links["Colour from"] = ref(style_kind(src), names, src)
            if swatch(cols[0]):
                e["swatch"] = swatch(cols[0])
        overlays = own_overlays.get(key, [])
        if overlays:
            stats["Overlay icons"] = [slug(icons, i) for i, _ in overlays]
            links["Overlay icons"] = [ref("blip_icons", icons, i) for i, _ in overlays]
            stats["Overlay colours"] = [slug(colour_names, c) for _, c in overlays]
            links["Overlay colours"] = [ref("blip_colors", colour_names, c) for _, c in overlays]
            if "image" not in e:
                texture = name_of(icons, overlays[0][0])
                if texture in data["textures"]:
                    e["image"] = picture(data, texture)
                    e["image_via"] = texture
        children = [k for k, v in parent.items() if v == key]
        children.sort(key=lambda k: (name_of(names, k) is None, name_of(names, k) or "", k))
        if children:
            stats["Styles built on it"] = [slug(names, c) for c in children]
            links["Styles built on it"] = [ref(style_kind(c), names, c) for c in children]
        if name:
            found = names.get(key)
            stats["Name from"] = EVIDENCE_WORDS[found[1]]
            if names.others.get(key):
                stats["Another spelling with the same hash"] = sorted(names.others[key])
        elif kind == "blip_styles":
            stats["Name"] = "Not known: a key of the game's style table, a style or a modifier"
        e["stats"] = stats
        if links:
            e["links"] = links
        if name:
            prefix = "BLIP_MODIFIER_" if kind == "blip_modifiers" else "BLIP_STYLE_"
            e["class"] = class_of(name, prefix, 0) if name.startswith(prefix) else "other"
        return e

    style_entries = [style_entry(k, "blip_styles") for k in styles if k not in modifier_keys]
    modifier_entries = [style_entry(k, "blip_modifiers") for k in modifier_keys]
    for entries, prefix, smallest in ((style_entries, "BLIP_STYLE_", STYLE_CLASS_MIN), (modifier_entries, "BLIP_MODIFIER_", STYLE_CLASS_MIN)):
        counted = collections.Counter(e.get("class") for e in entries if e.get("class"))
        for e in entries:
            if e.get("class") and counted[e["class"]] < smallest:
                e["class"] = "other"
    by_name = lambda e: (e["name"] is None, e["name"] or "", e["hash"])  # noqa: E731
    style_entries.sort(key=by_name)
    modifier_entries.sort(key=by_name)

    def colour_entry(key, uses=True):
        name = name_of(colour_names, key)
        sets = data["colours"][key]
        e = {"name": name, "hash": hx(key), "swatch": sets[0]}
        stats = {"RGBA": rgba_words(sets[0]), "Hex": "#" + sets[0].upper()}
        stats["The other three sets"] = ["#" + s.upper() for s in sets[1:]]
        links = {}
        users = colour_uses.get(key, [])
        if uses:
            e["class"] = "used by blips" if users else "other colours"
            if users:
                stats["Styles and modifiers with it"] = [slug(names, s) for s in users]
                links["Styles and modifiers with it"] = [ref(style_kind(s), names, s) for s in users]
        if name:
            found = colour_names.get(key)
            stats["Name from"] = EVIDENCE_WORDS[found[1]]
            if colour_names.others.get(key):
                stats["Another spelling with the same hash"] = sorted(colour_names.others[key])
        e["stats"] = stats
        if links:
            e["links"] = links
        return e

    colour_entries = sorted((colour_entry(k) for k in data["colours"]), key=by_name)
    marker_colours = []
    for key in MARKER_SCRIPT_COLOURS:
        e = colour_entry(key, uses=False)
        e["stats"]["Colour table entry"] = slug(colour_names, key)
        e.setdefault("links", {})["Colour table entry"] = ref("blip_colors", colour_names, key)
        marker_colours.append(e)
    marker_colours.sort(key=by_name)

    models = {model_key(m): m for m in MARKER_MODELS}
    marker_entries = []
    for key, model in data["marker_types"]:
        name = next((f"MARKERTYPE_{w}" for w in ("CYLINDER", "RING", "ARROW") if joaat(f"markertype_{w}") == key), None)
        model_name = models.get(model)
        stats = {"Model": model_name or f"0x{model:016X}", "Model key": f"0x{model:016X}"}
        if model_name:
            stats["Shape"] = model_name.split("_")[-2]
        stats["Used by the game's scripts"] = "Yes" if key in MARKER_SCRIPT_TYPES else "No"
        if name:
            stats["Name from"] = EVIDENCE_WORDS[WORD_SEARCH]
        e = {"name": name, "hash": hx(key), "stats": stats}
        if model_name:
            e["links"] = {"Model": f"objects?q={model_name}"}
        marker_entries.append(e)
    marker_entries.sort(key=by_name)

    lists = {
        "blip_icons": icon_entries,
        "blip_styles": style_entries,
        "blip_modifiers": modifier_entries,
        "blip_colors": colour_entries,
        "marker_types": marker_entries,
        "marker_colors": marker_colours,
    }
    report = {
        "icons_in_table": len(data["icons"]),
        "textures": len(data["textures"]),
        "textures_not_in_table": len({joaat(n) for n in data["textures"]} - set(data["icons"])),
        "parented_modifiers": sorted(name_of(names, k) for k in modifier_keys if parent.get(k)),
        "collisions": {hx(k): sorted(v) for k, v in {**names.others, **colour_names.others}.items()},
    }
    return lists, report


def describe(lists, report):
    def named(kind):
        return sum(1 for e in lists[kind] if e["name"])

    def pictured(kind):
        return sum(1 for e in lists[kind] if e.get("image"))

    icons = lists["blip_icons"]
    sources = {
        "blip_icons": (
            f"The game's blip icons (sprites): the {report['icons_in_table']} keys of its live icon table (read "
            f"from the memory of the running game) and the {report['textures']} textures of its `blips` texture "
            f"dictionary (textures.rpf); {report['textures_not_in_table']} of those textures are not in the icon "
            "table. hash = the icon key, the 32-bit JOAAT of the texture's name: SET_BLIP_SPRITE(blip, hash, true) "
            f"takes it. {named('blip_icons')} have a name (the texture's, or one the game holds as text), "
            f"{len(icons) - named('blip_icons')} are known by their key only. Pictures: the textures themselves "
            f"(64 × 64 and a few 128 × 128, BC7 in the console's tiled layout), decoded to lossless WebP: "
            f"{pictured('blip_icons')} entries, an animated or static variant showing its base texture (image_via)."
        ),
        "blip_styles": (
            "The game's blip styles: every key of its live style table (1,101 keys, read from the memory of the "
            "running game) that is not a named modifier. hash = the style key, the 32-bit JOAAT of the name: "
            "BLIP_ADD_FOR_COORDS, BLIP_ADD_FOR_ENTITY, BLIP_ADD_FOR_RADIUS, _BLIP_ADD_FOR_STYLE and _BLIP_SET_STYLE "
            "take it. Each with its parent, its icon and colours (its own, or its parent's: Icon from, Colour from) "
            "and its overlays (a small icon with a colour on top). Picture: its icon's texture. Names: a name the "
            "game holds as text, or a word search whose hash is a key of the table; the rest are known by their "
            "key only and may be styles or modifiers."
        ),
        "blip_modifiers": (
            "The game's blip modifiers: the BLIP_MODIFIER_ keys of the same style table, entries without a parent "
            "that change a blip they are added to (hidden, flashing, half alpha, an overlay, a colour). "
            "BLIP_ADD_MODIFIER(blip, hash) and BLIP_REMOVE_MODIFIER take the hash, the 32-bit JOAAT of the name. "
            "Names from a word search over the game's own words, kept when the hash is a key of the table. With "
            "the colour and overlays each one carries; what the others do is said by their names only."
        ),
        "blip_colors": (
            "The game's named colours: every entry of its colour table (data/ui/loose/main_colortable), a 32-bit "
            "key and four RGBA colours. The first is the colour (a live blip showed it); the other three are the "
            "alternatives the game keeps beside it (assumed: its colour-blind settings). Blip styles and modifiers "
            "name their colour by this key, and so do markers. Names: the game's own text, or a word search whose "
            "hash is a key of the table; the RGBA agrees with each name."
        ),
        "marker_types": (
            "The game's three marker types: the keys of data/effects/markers, each with the model it draws "
            "(prop_am_ic_cr_*: cylinder, ring, arrow, by the table's own link from type to model). The names are "
            "proven by their hashes. A marker is made by _CREATE_MARKER from a structure (type key, position, "
            "colour key, rotation in radians, scale, a float 1.0), which a script cannot build."
        ),
        "marker_colors": (
            "The colours the game's own scripts give markers: keys of the same colour table as the blip colours."
        ),
    }
    counts = {kind: len(lists[kind]) for kind in LISTS} | {f"{kind}_named": named(kind) for kind in LISTS}
    return sources, counts


def cmd_build(args):
    data = load(args)
    lists, report = build(data)
    sources, counts = describe(lists, report)
    staging = {"sources": sources, "counts": counts, **lists}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(staging, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
    for kind in LISTS:
        entries = lists[kind]
        print(f"{kind}: {len(entries)} ({counts[kind + '_named']} named, {sum(1 for e in entries if e.get('image'))} with a picture)")
    if report["parented_modifiers"]:
        print(f"  modifiers with a parent: {report['parented_modifiers']}")
    if report["collisions"]:
        print(f"  keys with a second name: {report['collisions']}")
    print(f"wrote {args.out}")


def picture_path(image, catalog_dir, target_dir):
    """A staging picture's path (relative to the catalog folder) as seen from target_dir."""
    if catalog_dir is None or target_dir is None:
        return image
    full = Path(catalog_dir, image).resolve()
    try:
        return Path(os.path.relpath(full, Path(target_dir).resolve())).as_posix()
    except ValueError:  # another drive
        return full.as_posix()


def merge(staging, catalog, catalog_dir=None, target_dir=None):
    """catalog.json with the staging lists in: each list, and its `sources` and `counts`
    entries, added or replaced; nothing else touched."""
    out = dict(catalog)
    for kind in LISTS:
        if kind not in staging:
            continue
        entries = [dict(e) for e in staging[kind]]
        for e in entries:
            if e.get("image"):
                e["image"] = picture_path(e["image"], catalog_dir, target_dir)
        out[kind] = entries
        out.setdefault("sources", {})
        out["sources"][kind] = staging["sources"][kind]
        out.setdefault("counts", {})
        for key in (kind, f"{kind}_named"):
            if key in staging["counts"]:
                out["counts"][key] = staging["counts"][key]
    return out


def cmd_merge(args):
    staging = json.loads(args.staging.read_text(encoding="utf-8"))
    catalog = json.loads(args.catalog.read_text(encoding="utf-8"))
    merged = merge(staging, catalog, args.catalog_dir, args.catalog.parent)
    args.catalog.write_text(json.dumps(merged, ensure_ascii=False, separators=(",", ":")), encoding="utf-8", newline="\n")
    print(f"merged {', '.join(k for k in LISTS if k in staging)} into {args.catalog}")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    b = sub.add_parser("build")
    b.add_argument("--catalog-dir", type=Path, default=CATALOG)
    b.add_argument("--findings", type=Path, default=FINDINGS)
    b.add_argument("--names", type=Path, default=NAMES)
    b.add_argument("--found", type=Path, default=FOUND)
    b.add_argument("--out", type=Path)
    m = sub.add_parser("merge")
    m.add_argument("staging", type=Path)
    m.add_argument("catalog", type=Path)
    m.add_argument("--catalog-dir", type=Path, default=CATALOG, help="the folder the staging pictures are relative to")
    args = parser.parse_args(argv)
    if args.command == "build":
        args.out = args.out or args.catalog_dir / "staging" / "blips-markers.json"
        cmd_build(args)
    else:
        cmd_merge(args)


if __name__ == "__main__":
    main(sys.argv[1:])
