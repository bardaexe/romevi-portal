#!/usr/bin/env python3
"""Give every ped in the local catalog.json its wardrobe: its outfits and the pieces they hold.

    python -I scripts/catalog-wardrobes.py <ped-kits.jsonl> <ped-outfits.tsv> <catalog.json> [--dry-run]

<ped-kits.jsonl>: the ped models' wardrobe kit files, as scripts/catalog-wardrobes-kits.mjs
reads them from the game: per file its key (the 64-bit model key of the ped it belongs to), its
items (item key, parent key, category hash), its kits (kit key, members: item or kit key and a
state key) and the drawable label of each (item, state) the kits use, where one is known.
<ped-outfits.tsv>: the game's table "ped model -> outfits", one row an outfit in the table's order,
tab-separated with a header: `model` (the model's 32-bit JOAAT), `outfit` (the outfit's name
hash), `kit` (the kit of the model's kit file it stands for), `flag` (1: the game may pick it by
itself for a ped of that model), `weight` (the pick's weight), keys as 0x hex.

Each ped entry of `peds` gets `wardrobe` when the table lists outfits for its model:

    {"items": <how many items its kit file holds>,
     "outfits": [[hash, name, picked, weight, description, [piece, ...]], ...],
     "pieces": [[key, category, description, state, clothing], ...]}

An outfit: `hash` its name hash (0x + 8 hex); `name` the name where its hash is the JOAAT of
`outfit_` and two or three digits (`outfit_03`), else null: no name is made up; `picked` 1 when
the game may pick it by itself, `weight` that pick's weight (3 decimals, null when not picked);
`description` its main garments in body order ("jacketbomber · pantscargo · boots", from the
drawable labels, as the asset reader describes an outfit), null when no piece has a label;
`pieces` indices into `pieces`, in the kit's order (a kit inside the kit expanded in place).
A piece is an (item, state) pair, its list without trailing nulls: `key` the item key (0x + 8
hex), `category` the item's category: its word where the hash is the JOAAT of a known word
(`shoes`, `hair`), else 0x + 8 hex; `description` the item word of its drawable's label
(`jacketbomber`) or null; `state` null for the state `base` (most pieces) or its key;
`clothing` the address of its entry in `clothing` (its name, or its key for an item with no
name), or null.

Each clothing entry whose key is an item of a kit file gets `peds` (the peds whose kit files
hold it, story protagonists first, then by name, at most PEDS_LISTED; a ped with no name by its
model key) and `peds_count` (how many in all); an unnamed one also gets `stats.Drawable` (its
drawable's label) and a `character` in place of Unknown: Jason or Lucia when a story
protagonist's kit holds it (by the fit marker of that kit's labels, mr1 or fr1), Both for both,
else `Other peds`. Writes catalog.json in place (keep a copy), with `sources.wardrobes` and
`counts.wardrobes`. Standard library only.
"""

import argparse
import collections
import json
import re
import sys
from pathlib import Path

BASE_STATE = 0x44E21C90  # JOAAT of `base`
PEDS_LISTED = 10
OTHER_PEDS = "Other peds"
UNKNOWN = "Unknown"
STORY_CLASS = "Story protagonists"
FIT_CHARACTER = {"mr1": "Jason", "fr1": "Lucia"}
MAX_DEPTH = 12

# Where a garment is worn, by the item word of its drawable's label (the asset reader's slots).
SLOTS = (
    ("hair", "hair"), ("beard", "beard"), ("brows", "brows"), ("lashes", "lashes"), ("eyes", "eyes"),
    ("teeth", "teeth"), ("bodyupper", "body upper"), ("bodylower", "body lower"), ("fullbody", "full"),
    ("dress", "full"), ("jumpsuit", "full"), ("overalls", "full"), ("jacket", "outer"), ("coat", "outer"),
    ("blazer", "outer"), ("cardigan", "outer"), ("tshirt", "top"), ("shirt", "top"), ("sweatshirt", "top"),
    ("hoodie", "top"), ("tanktop", "top"), ("blouse", "top"), ("bra", "top"), ("pants", "bottom"),
    ("shorts", "bottom"), ("skirt", "bottom"), ("undies", "bottom"), ("leggings", "bottom"),
    ("boots", "feet"), ("shoes", "feet"), ("sneakers", "feet"), ("sandals", "feet"), ("heels", "feet"),
    ("piercing", "piercing"),
)
ACCESSORIES = (
    ("hat", "hat"), ("cap", "hat"), ("helmet", "hat"), ("beanie", "hat"), ("sunglasses", "glasses"),
    ("glasses", "glasses"), ("backpack", "bag"), ("bag", "bag"), ("watch", "watch"), ("necklace", "neck"),
    ("chain", "neck"), ("earring", "ears"), ("glove", "gloves"), ("mask", "mask"), ("bracelet", "wrist"),
    ("anklet", "ankle"),
)
# Body helpers that are not clothes: hidden polygons, anatomy and body hair.
HIDDEN = re.compile(r"^invisible_|hiddenpoly|genital|eyecap|nipple|chesthair|leghair|armpithair|bodyhair")
ALTERNATIVE = re.compile(r"_alt_|holster")
DESCRIBED = ("full", "outer", "top", "bottom", "feet", "hat")
# Category words tried beside the label words and the clothing script's categories.
CATEGORY_WORDS = (
    "hair heads head eyes brows lashes teeth beard bodyhair body bodies skin makeup tattoos face hands feet "
    "accessories props masks bags gloves socks belts scarves ties earrings"
).split()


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


def hex32(value):
    return f"0x{value:08X}"


def is_fit(token):
    """A fit marker of a drawable label: `mr1`, `fr1`."""
    return len(token) == 3 and token[0] in "mf" and token[1].isalpha() and token[2].isdigit()


def label_tokens(label):
    return label.lower().split("_")


def part_item(label):
    """The item word of a label: the word before the fit marker (`jacketbomber_mr1_004` -> jacketbomber)."""
    tokens = label_tokens(label)
    at = next((i for i, t in enumerate(tokens) if is_fit(t)), -1)
    return tokens[at - 1] if at > 0 else tokens[0]


def _longest(table, item):
    best = None
    for word, slot in table:
        if item.startswith(word) and (best is None or len(word) > len(best[0])):
            best = (word, slot)
    return best[1] if best else None


def part_slot(label):
    """Where the piece of a label is worn, or None when its word is in no slot."""
    item = part_item(label)
    if item == "head":
        return "head"
    slot = None if item.startswith("bracelet") else _longest(SLOTS, item)
    return slot or _longest(ACCESSORIES, item)


def pick_look(pieces):
    """The pieces worn by default, one a slot: (label, slot) pairs, hidden body helpers left out,
    an alternative only when its garment has no plain version, a full-body piece in place of top
    and bottom."""
    visible = [(label, slot) for label, slot in pieces if not HIDDEN.search(label)]
    plain = [p for p in visible if not ALTERNATIVE.search(p[0])]
    families = {part_item(label) for label, _ in plain}
    usable = plain + [p for p in visible if ALTERNATIVE.search(p[0]) and part_item(p[0]) not in families]
    by_slot = {}
    for label, slot in usable:
        key = slot or part_item(label)
        by_slot.setdefault(key, label)
    if "full" in by_slot:
        by_slot.pop("top", None)
        by_slot.pop("bottom", None)
    return by_slot


def describe(labels):
    """An outfit's main garments in body order, from its pieces' labels; None without labels."""
    if not labels:
        return None
    look = pick_look([(label, part_slot(label)) for label in labels])
    words = [part_item(look[slot]) for slot in DESCRIBED if slot in look]
    return " · ".join(words) if words else "body only"


def spelled_outfits():
    """{JOAAT: name} of `outfit_` and two or three digits."""
    names = {}
    for n in range(1000):
        for name in (f"outfit_{n:02d}", f"outfit_{n:03d}"):
            names[joaat(name)] = name
    return names


class KitFile:
    def __init__(self, line):
        self.key = int(line["key"], 16)
        self.items = {item: (parent, category) for item, parent, category in line["items"]}
        self.kits = {kit: [(child, state) for child, state in members] for kit, members in line["kits"]}
        self.worn = {(item, state): label for item, state, label in line["worn"]}

    def expand(self, kit, seen=None, depth=0):
        """The (item, state) pairs of a kit, the kits inside it expanded in place, each pair once."""
        seen = set() if seen is None else seen
        if kit in seen or depth > MAX_DEPTH or kit not in self.kits:
            return []
        seen.add(kit)
        out = []
        for child, state in self.kits[kit]:
            if child in self.kits:
                out.extend(self.expand(child, seen, depth + 1))
            elif child in self.items:
                out.append((child, state))
        unique = []
        had = set()
        for pair in out:
            if pair not in had:
                had.add(pair)
                unique.append(pair)
        return unique

    def label(self, item, state):
        return self.worn.get((item, state))

    def fit(self):
        """The fit marker most of its labels carry (mr1, fr1), or None."""
        counts = collections.Counter(t for label in self.worn.values() for t in label_tokens(label) if is_fit(t))
        return counts.most_common(1)[0][0] if counts else None


def read_kits(path):
    with open(path, encoding="utf-8") as handle:
        files = [KitFile(json.loads(line)) for line in handle if line.strip()]
    return {f.key: f for f in files}


def read_outfits(path):
    """{model JOAAT: [(name hash, kit, flag, weight)]} in the table's order."""
    out = collections.defaultdict(list)
    with open(path, encoding="utf-8") as handle:
        header = handle.readline().rstrip("\r\n").split("\t")
        for column in ("model", "outfit", "kit", "flag", "weight"):
            if column not in header:
                sys.exit(f"{path}: no `{column}` column")
        for line in handle:
            if not line.strip():
                continue
            row = dict(zip(header, line.rstrip("\r\n").split("\t")))
            out[int(row["model"], 16)].append((int(row["outfit"], 16), int(row["kit"], 16), int(row["flag"]), float(row["weight"])))
    return out


def category_names(kits, extra=()):
    """{category hash: word} for the categories whose hash is the JOAAT of a word the labels, the
    clothing categories or CATEGORY_WORDS hold (a word with an `s` added or taken off too)."""
    words = set(CATEGORY_WORDS) | set(extra)
    for f in kits.values():
        for label in f.worn.values():
            for token in label_tokens(label):
                if token and not token.isdigit():
                    words.update((token, token + "s", token.rstrip("s")))
    wanted = {category for f in kits.values() for _, category in f.items.values()}
    table = {}
    for word in words:
        if word and re.fullmatch(r"[a-z0-9_]+", word):
            h = joaat(word)
            if h in wanted:
                table.setdefault(h, word)
    return table


def ped_slug(ped):
    return ped["name"] or ped["hash"]


def trimmed(values):
    """The list without its trailing nulls."""
    while values and values[-1] is None:
        values.pop()
    return values


def wardrobe(ped_kit, outfits, names, categories, clothing_slugs):
    """A ped's wardrobe (see the module's doc), from its kit file (or None) and its outfits."""
    pieces = []
    index = {}
    rows = []
    for name_hash, kit, flag, weight in outfits:
        pairs = ped_kit.expand(kit) if ped_kit else []
        refs = []
        labels = []
        for item, state in pairs:
            label = ped_kit.label(item, state)
            if label:
                labels.append(label)
            if (item, state) not in index:
                index[(item, state)] = len(pieces)
                category = ped_kit.items[item][1]
                pieces.append(trimmed([
                    hex32(item),
                    categories.get(category) or hex32(category),
                    part_item(label) if label else None,
                    None if state == BASE_STATE else hex32(state),
                    clothing_slugs.get(item),
                ]))
            refs.append(index[(item, state)])
        rows.append([
            hex32(name_hash),
            names.get(name_hash),
            1 if flag else 0,
            round(weight, 3) if flag else None,
            describe(labels),
            refs,
        ])
    return {"items": len(ped_kit.items) if ped_kit else 0, "outfits": rows, "pieces": pieces}


def owners_by_item(kits, peds_by_key):
    """{item key: [ped entry, ...]}: the peds whose kit files hold the item."""
    owners = collections.defaultdict(list)
    for f in kits.values():
        ped = peds_by_key.get(f.key)
        if ped is None:
            continue
        for item in f.items:
            owners[item].append(ped)
    return owners


def story_characters(kits, peds):
    """{ped slug: Jason or Lucia} for the story protagonists, by the fit marker of their kit's labels."""
    out = {}
    for ped in peds:
        if ped.get("class") != STORY_CLASS:
            continue
        f = kits.get(int(ped["hash"], 16))
        character = FIT_CHARACTER.get(f.fit()) if f else None
        if character:
            out[ped_slug(ped)] = character
    return out


def owner_order(story):
    return lambda ped: (ped_slug(ped) not in story, ped["name"] is None, ped_slug(ped))


def build(catalog, kits, outfit_table, category_words=()):
    """Adds the wardrobes and the clothing's owners to `catalog`; returns a report."""
    peds = catalog["peds"]
    clothing = catalog.get("clothing", [])
    peds_by_key = {int(p["hash"], 16): p for p in peds}
    peds_by_joaat = {int(p["joaat"], 16): p for p in peds if p.get("joaat")}
    names = spelled_outfits()
    categories = category_names(kits, category_words)
    clothing_slugs = {int(c["hash"], 16): c["name"] or c["hash"] for c in clothing}

    report = collections.Counter()
    for ped in peds:
        ped.pop("wardrobe", None)
    for model, outfits in outfit_table.items():
        ped = peds_by_joaat.get(model)
        if ped is None:
            report["models_not_peds"] += 1
            continue
        ped_kit = kits.get(int(ped["hash"], 16))
        if ped_kit is None:
            report["peds_without_kit_file"] += 1
        w = wardrobe(ped_kit, outfits, names, categories, clothing_slugs)
        ped["wardrobe"] = w
        report["peds"] += 1
        report["outfits"] += len(w["outfits"])
        report["outfits_named"] += sum(1 for o in w["outfits"] if o[1])
        report["outfits_picked"] += sum(1 for o in w["outfits"] if o[2])
        report["outfits_described"] += sum(1 for o in w["outfits"] if o[4])
        report["outfit_pieces"] += sum(len(o[5]) for o in w["outfits"])
        report["pieces"] += len(w["pieces"])
        report["pieces_described"] += sum(1 for p in w["pieces"] if len(p) > 2 and p[2])
        report["kit_items"] += w["items"]

    owners = owners_by_item(kits, peds_by_key)
    story = story_characters(kits, peds)
    order = owner_order(story)
    for entry in clothing:
        for field in ("peds", "peds_count"):
            entry.pop(field, None)
        key = int(entry["hash"], 16)
        held = sorted({ped_slug(p): p for p in owners.get(key, [])}.values(), key=order)
        if not held:
            continue
        entry["peds"] = [ped_slug(p) for p in held[:PEDS_LISTED]]
        entry["peds_count"] = len(held)
        report["clothing_with_peds"] += 1
        if entry["name"] is None:
            report["unnamed_owned"] += 1
            characters = {story[ped_slug(p)] for p in held if ped_slug(p) in story}
            entry["character"] = "Both" if len(characters) > 1 else characters.pop() if characters else OTHER_PEDS
            label = first_label(kits, held, key)
            if label:
                entry.setdefault("stats", {})["Drawable"] = label
                report["unnamed_with_drawable"] += 1
    report["unnamed"] = sum(1 for c in clothing if c["name"] is None)
    report["unnamed_unknown"] = sum(1 for c in clothing if c["name"] is None and c.get("character") == UNKNOWN)
    report["categories_named"] = len(categories)
    return report


def first_label(kits, held, item):
    """The label of an item's drawable in the first kit file that has one: its `base` state first."""
    for ped in held:
        f = kits.get(int(ped["hash"], 16))
        if not f:
            continue
        label = f.worn.get((item, BASE_STATE)) or next((l for (i, _), l in sorted(f.worn.items()) if i == item), None)
        if label:
            return label
    return None


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("kits")
    parser.add_argument("outfits")
    parser.add_argument("catalog", type=Path)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    catalog = json.loads(args.catalog.read_text(encoding="utf-8"))
    if "peds" not in catalog:
        sys.exit(f"{args.catalog} has no peds")
    kits = read_kits(args.kits)
    table = read_outfits(args.outfits)
    extra = ()
    clothing_script = Path(__file__).with_name("catalog-clothing.py")
    if clothing_script.is_file():
        import importlib.util

        spec = importlib.util.spec_from_file_location("catalog_clothing", clothing_script)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        extra = tuple(module.CLASS_OF_CATEGORY)
    r = build(catalog, kits, table, extra)
    print(f"kit files: {len(kits)}; outfit table: {len(table)} models, {sum(len(v) for v in table.values())} outfits")
    print(f"wardrobes: {r['peds']} peds, {r['outfits']} outfits ({r['outfits_named']} named, {r['outfits_picked']} "
          f"the game may pick, {r['outfits_described']} described), {r['outfit_pieces']} pieces in outfits, "
          f"{r['pieces']} distinct (item, state) pieces ({r['pieces_described']} with a label), {r['kit_items']} kit items")
    print(f"  models of the table that are no ped: {r['models_not_peds']}; peds with no kit file: {r['peds_without_kit_file']}; "
          f"categories with a word: {r['categories_named']}")
    print(f"clothing: {r['clothing_with_peds']} entries in a ped's kit file; {r['unnamed_owned']} of the {r['unnamed']} "
          f"unnamed now have their peds ({r['unnamed_with_drawable']} with a drawable label); "
          f"{r['unnamed_unknown']} still Unknown")
    if args.dry_run:
        return
    counts = catalog.setdefault("counts", {})
    counts["wardrobes"] = {
        "peds": r["peds"],
        "outfits": r["outfits"],
        "outfits_named": r["outfits_named"],
        "pieces": r["outfit_pieces"],
        "kit_items": r["kit_items"],
        "clothing_owned": r["unnamed_owned"],
    }
    catalog.setdefault("sources", {})["wardrobes"] = (
        "Each ped's wardrobe: its kit file in packs.rpf (one a ped model, under its model key; items, "
        "kits of items and other kits, and each piece's drawable, whose label gives the piece's "
        "description and slot), and the game's table of each model's outfits, read from the "
        "memory of the running game: each outfit's name hash, its kit, a flag (the game may pick "
        "it by itself for a ped of that model) and the pick's weight. An outfit's pieces are its "
        "kit's items with their states, inner kits expanded in place. Outfit names are spelled "
        "only where the hash is the JOAAT of outfit_ and two or three digits; the others are "
        "known by their hash. Categories are words only where the hash is the JOAAT of the word. "
        "Clothing entries list the peds whose kit files hold them (peds, peds_count); an unnamed "
        "one's character is the story protagonist whose kit holds it (by its labels' fit marker), "
        "else Other peds."
    )
    args.catalog.write_text(json.dumps(catalog, ensure_ascii=False, separators=(",", ":")), encoding="utf-8", newline="\n")
    print(f"wrote {args.catalog}")


if __name__ == "__main__":
    main(sys.argv[1:])
