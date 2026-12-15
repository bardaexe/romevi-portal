#!/usr/bin/env python3
"""Put the game's clothing (garments and costumes) into the local catalog.json as `clothing`.

    python -I scripts/catalog-clothing.py <names.tsv> <catalog.json> [--items <items.tsv>]
        [--outfits <outfits.tsv>] [--item-keys <typed_item_census.jsonl>] [--known <items.tsv>]
        [--named-only] [--dry-run]

<names.tsv>: tab-separated with a header and a `name` column (lower or upper case), as read
from the game's memory; a `joaat` column is checked against the name, and a `category` column
(the category word of the game's own item record, `shoes`, `tshirts`…) is used when present.
Only `garment_` and `costume_` names are taken.

--items: the item database of the running game (a TSV with `key` and `category_hash`, read
from the same memory). Its category is used where the names TSV has none. Every item in a
clothing category (one of the category words below) that has no name becomes an entry known by
its key only (--named-only leaves them out). Prints how many garment names are its items, and
how many of its items in the garments' categories have a name.
--outfits: the outfit database (a TSV with `outfit_key`, `element_key`, `element_name`, one row
an element). A costume is an outfit: its entry lists its elements (a garment's name, or the
hash of an item with no known name) under Elements.
--item-keys: the item keys the game's data files refer to (JSON lines with `domain` and
`hash`; the `item_reference` domain). Prints how many of them the names cover.
--known: more names (a TSV with a `name` column). One is added only when its hash is one of
those item keys, so --known needs --item-keys; each entry records where its name came from
(`source`: `game-memory` or `known-names`).

Every named entry: `name`, `hash` (the 32-bit JOAAT of the lowercase name, the item's key),
`class` (the catalog's filter: Tops, Footwear, Costumes…), `character` (Jason for `mr1`/`m`, Lucia
for `fr1`/`f`, Both when the name has neither), `costume` (true for `costume_` names: outfits, not
items), `source`, and `stats` with what the name says: Category, Type (`jacketbomber`), Model
(`004`) and Variant (`029`, or what follows the model: `036_555`, `short_423_001`), and a
costume's Elements. No addresses.

An item with no name: `name` null (its page's address is its hash), `hash` (its item key),
`display_name` `Unnamed <category> 0x…` (a label, not the game's), `class` from its category,
`character` Unknown (nothing says whose it is), `source` `unnamed`, and `stats` with its
Category. The named entries come first, by name, then the unnamed, by category and key: the
site and the API list the kind in this order.

The class comes from the category, the category from the item record or else from the type
(the longest known prefix). A type no rule knows is classed Other and printed, so the table
below can grow. Writes catalog.json in place (keep a copy), with `sources.clothing`,
`counts.clothing` and `counts.clothing_named`. Standard library only.
"""

import argparse
import collections
import json
import re
import sys
from pathlib import Path

NAME = re.compile(r"^(garment|costume)_[a-z0-9_]+$")
SEASON = re.compile(r"^s\d\d$")
CHARACTERS = {"mr1": "Jason", "fr1": "Lucia", "m": "Jason", "f": "Lucia"}
BOTH = "Both"
UNKNOWN = "Unknown"
COSTUMES = "Costumes"
OTHER = "Other"
UNNAMED = "unnamed"

# (start of the type, category, class). The longest start that fits wins. The categories are
# the words of the game's own item records where it has one (shoes, tshirts, pants…).
CATEGORY_RULES = (
    ("tshirt", "tshirts", "Tops"),
    ("sweatshirt", "sweatshirts", "Tops"),
    ("shirt", "shirts", "Tops"),
    ("hoodie", "hoodies", "Tops"),
    ("tanktop", "tanktops", "Tops"),
    ("jacket", "jackets", "Tops"),
    ("gilet", "gilets", "Tops"),
    ("bodice", "bodice", "Tops"),
    ("basetop", "basetops", "Tops"),
    ("pants", "pants", "Bottoms"),
    ("short", "shorts", "Bottoms"),
    ("skirt", "skirts", "Bottoms"),
    ("basebottom", "basebottoms", "Bottoms"),
    ("dress", "dress", "Dresses and full body"),
    ("fullbody", "fullbody", "Dresses and full body"),
    ("lingeriebodysuit", "fullbody", "Dresses and full body"),
    ("costume", "costume", "Dresses and full body"),
    ("shoe", "shoes", "Footwear"),
    ("boot", "boots", "Footwear"),
    ("sock", "socks", "Footwear"),
    ("hat", "hats", "Headwear"),
    ("helmet", "helmets", "Headwear"),
    ("bandana", "bandanas", "Headwear"),
    ("mask", "masks", "Masks and wraps"),
    ("wrap", "wraps", "Masks and wraps"),
    ("shades", "shades", "Eyewear"),
    ("specs", "specs", "Eyewear"),
    ("goggles", "goggles", "Eyewear"),
    ("bracelet", "bracelets", "Jewellery and watches"),
    ("watch", "watches", "Jewellery and watches"),
    ("necklace", "necklaces", "Jewellery and watches"),
    ("ring", "rings", "Jewellery and watches"),
    ("piercings", "piercings", "Jewellery and watches"),
    ("piercinginvbrowlt", "piercinginvbrowlt", "Jewellery and watches"),
    ("piercinginvbrowrt", "piercinginvbrowrt", "Jewellery and watches"),
    ("piercinginvearlobes", "piercinginvearlobes", "Jewellery and watches"),
    ("piercinginvlip", "piercinginvlip", "Jewellery and watches"),
    ("piercinginvnose", "piercinginvnose", "Jewellery and watches"),
    ("piercinginvupearlt", "piercinginvupearlt", "Jewellery and watches"),
    ("piercinginvupearrt", "piercinginvupearrt", "Jewellery and watches"),
    ("teethaccs", "teethaccs", "Jewellery and watches"),
    ("bra", "bras", "Underwear and swimwear"),
    ("undies", "undies", "Underwear and swimwear"),
    ("swimsuit", "swimsuit", "Underwear and swimwear"),
    ("towel", "towel", "Underwear and swimwear"),
    ("glove", "gloves", "Gloves and nails"),
    ("fingernails", "fingernails", "Gloves and nails"),
    ("toenails", "toenails", "Gloves and nails"),
    ("armortorso", "armortorso", "Armour"),
    ("headphones", "headphones", "Accessories"),
    ("phone", "phone", "Accessories"),
    ("parachute", "parachute", "Accessories"),
)
CLASS_OF_CATEGORY = {category: cls for _, category, cls in CATEGORY_RULES}
# Categories the game's item records use that no type starts with.
CLASS_OF_CATEGORY["braceletleft"] = "Jewellery and watches"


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


def category_of_type(garment_type):
    """(category, class) of a garment type by the longest rule that starts it, or None."""
    best = None
    for start, category, cls in CATEGORY_RULES:
        if garment_type.startswith(start) and (best is None or len(start) > len(best[0])):
            best = (start, category, cls)
    return best[1:] if best else None


def classify(name, record_category=None):
    """What a garment's or costume's name says.

    Returns {kind, character, category, class, type, model, variant}; `model` and `variant` are
    None when the name has none, `class` is Other when no rule knows the type.
    """
    parts = name.split("_")
    kind, rest = parts[0], parts[1:]
    if kind == "costume":
        # costume_<group…>_<character>_<number>: the character marker comes right before the last
        # part (costume_m_ch4_moneyescort_mr1_002: the first `m` is not one).
        at = len(rest) - 2
        character = CHARACTERS.get(rest[at]) if at >= 1 else None
        group = rest[:at] if character else rest[:-1]
        return {
            "kind": "costume",
            "character": character or BOTH,
            "category": "outfit",
            "class": COSTUMES,
            "type": "_".join(group) or None,
            "model": rest[-1] if rest else None,
            "variant": None,
        }
    if rest and SEASON.match(rest[0]):
        rest = rest[1:]
    garment_type, rest = (rest[0], rest[1:]) if rest else ("", [])
    character = None
    if rest and rest[0] in CHARACTERS:
        character, rest = CHARACTERS[rest[0]], rest[1:]
    model = None
    if rest and rest[0].isdigit():
        model, rest = rest[0], rest[1:]
    found = category_of_type(garment_type)
    category = record_category or (found[0] if found else None)
    cls = CLASS_OF_CATEGORY.get(category) or (found[1] if found else OTHER)
    return {
        "kind": "garment",
        "character": character or BOTH,
        "category": category,
        "class": cls,
        "type": garment_type or None,
        "model": model,
        "variant": "_".join(rest) or None,
    }


def entry(name, source, record_category=None, elements=None):
    c = classify(name, record_category)
    stats = {"Category": c["category"], "Type": c["type"], "Model": c["model"], "Variant": c["variant"]}
    if c["kind"] == "costume" and elements:
        stats["Elements"] = elements
    out = {
        "name": name,
        "hash": f"0x{joaat(name):08X}",
        "class": c["class"],
        "character": c["character"],
        "stats": {k: v for k, v in stats.items() if v},
        "source": source,
    }
    if c["kind"] == "costume":
        out["costume"] = True
    return out


def unnamed_entry(key, category):
    """An item known by its key only: what its category says, and no more."""
    return {
        "name": None,
        "hash": f"0x{key:08X}",
        "display_name": f"Unnamed {category} 0x{key:08X}",
        "class": CLASS_OF_CATEGORY[category],
        "character": UNKNOWN,
        "stats": {"Category": category},
        "source": UNNAMED,
    }


def unnamed_entries(items, named):
    """The items in a clothing category whose keys are not in `named`, by category and key."""
    words = {joaat(word): word for word in CLASS_OF_CATEGORY}
    found = sorted((words[category], key) for key, category in items.items() if category in words and key not in named)
    return [unnamed_entry(key, category) for category, key in found]


def read_tsv(path, column="name"):
    with open(path, encoding="utf-8") as handle:
        header = handle.readline().rstrip("\r\n").split("\t")
        if column not in header:
            sys.exit(f"{path}: no `{column}` column")
        for line in handle:
            if line.strip():
                yield dict(zip(header, line.rstrip("\r\n").split("\t")))


def item_keys(path):
    keys = set()
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            if line.strip():
                row = json.loads(line)
                if row.get("domain") == "item_reference":
                    value = row["hash"]
                    keys.add(int(value, 16) if isinstance(value, str) else int(value))
    return keys


def read_items(path):
    """{item key: category hash} of the item database."""
    return {int(row["key"], 16): int(row["category_hash"], 16) for row in read_tsv(path, "key")}


def read_outfits(path):
    """{outfit key: [(element key, its name or None)]}, in the database's order."""
    outfits = {}
    for row in read_tsv(path, "outfit_key"):
        name = (row.get("element_name") or "").strip().lower() or None
        outfits.setdefault(int(row["outfit_key"], 16), []).append((int(row["element_key"], 16), name))
    return outfits


def element_names(elements, names):
    """An outfit's elements as names, or `0x` hashes where no name is known."""
    return [names.get(key) or name or f"0x{key:08X}" for key, name in elements]


def wanted(name):
    return name.startswith(("garment_", "costume_"))


def build(names_rows, keys=None, known_names=(), outfits=None, items=None, unnamed=True):
    """The clothing list (the named entries by name, then the unnamed items) and a report of what
    was done. `unnamed`: add the items of `items` in a clothing category that have no name."""
    outfits = outfits or {}
    items = items or {}
    words = {joaat(word): word for word in CLASS_OF_CATEGORY}
    names_rows = list(names_rows)
    names = {}
    for row in names_rows:
        name = row["name"].strip().lower()
        if NAME.match(name):
            names[joaat(name)] = name
    entries, refused, bad_hash = {}, [], []
    for row in names_rows:
        name = row["name"].strip().lower()
        if not wanted(name):
            continue
        if not NAME.match(name):
            refused.append(name)
            continue
        given = row.get("joaat")
        if given and int(given, 16) != joaat(name):
            bad_hash.append(name)
            continue
        category = row.get("category") or words.get(items.get(joaat(name))) or None
        entries[name] = entry(name, "game-memory", category, element_names(outfits.get(joaat(name), []), names))
    added = 0
    if keys is not None:
        for name in known_names:
            name = name.strip().lower()
            if wanted(name) and NAME.match(name) and name not in entries and joaat(name) in keys:
                entries[name] = entry(name, "known-names")
                added += 1
    out = [entries[n] for n in sorted(entries)]
    other = collections.Counter(e["stats"].get("Type") for e in out if e["class"] == OTHER)
    nameless = unnamed_entries(items, {int(e["hash"], 16) for e in out}) if unnamed else []
    report = {"refused": refused, "bad_hash": bad_hash, "known_added": added, "other_types": other, "unnamed": len(nameless)}
    return out + nameless, report


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("names")
    parser.add_argument("catalog", type=Path)
    parser.add_argument("--items")
    parser.add_argument("--outfits")
    parser.add_argument("--item-keys")
    parser.add_argument("--known")
    parser.add_argument("--named-only", action="store_true", help="leave out the items with no name")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    if args.known and not args.item_keys:
        sys.exit("--known needs --item-keys: a known name is added only when the game has its key")

    keys = item_keys(args.item_keys) if args.item_keys else None
    known = [row["name"] for row in read_tsv(args.known)] if args.known else ()
    outfits = read_outfits(args.outfits) if args.outfits else None
    items = read_items(args.items) if args.items else None
    clothing, report = build(read_tsv(args.names), keys, known, outfits, items, not args.named_only)
    if report["refused"]:
        sys.exit(f"names that are not [a-z0-9_]: {report['refused'][:10]}")
    if report["bad_hash"]:
        sys.exit(f"names whose joaat column is not their hash: {report['bad_hash'][:10]}")

    named_entries = [e for e in clothing if e["name"]]
    costumes = sum(1 for e in clothing if e.get("costume"))
    print(f"clothing: {len(clothing)}: {len(named_entries)} named ({len(named_entries) - costumes} garments, "
          f"{costumes} costumes; {report['known_added']} added from known names), {report['unnamed']} unnamed")
    for label, group in (("named", named_entries), ("unnamed", clothing[len(named_entries):])):
        if group:
            by_class = collections.Counter(e["class"] for e in group)
            by_character = collections.Counter(e["character"] for e in group)
            print(f"  {label} by class: " + ", ".join(f"{k} {v}" for k, v in by_class.most_common()))
            print(f"  {label} by character: " + ", ".join(f"{k} {v}" for k, v in by_character.most_common()))
    if report["other_types"]:
        print(f"  types no rule knows (classed Other): {dict(report['other_types'])}")
    live = None
    if items is not None:
        garments = [e for e in named_entries if not e.get("costume")]
        named = {int(e["hash"], 16) for e in garments} & set(items)
        categories = {items[k] for k in named}
        in_categories = [k for k, c in items.items() if c in categories]
        live = (len(items), len(named), len(garments), len(in_categories))
        print(f"  item database: {len(items)} items; {len(named)} of the {len(garments)} garment names are "
              f"items; {len(in_categories)} items are in the garments' {len(categories)} categories, "
              f"{len(named)} of them named, {len(in_categories) - len(named)} not")
    if outfits is not None:
        costumes = [e for e in clothing if e.get("costume")]
        listed = sum(1 for e in costumes if int(e["hash"], 16) in outfits)
        print(f"  outfit database: {len(outfits)} outfits with elements; {listed} of the {len(costumes)} "
              "costume names are among them")
    coverage = None
    if keys is not None:
        hashes = {int(e["hash"], 16) for e in named_entries}
        coverage = len(hashes & keys)
        print(f"  {coverage} of the names are among the game's {len(keys)} item keys; "
              f"{len(hashes - keys)} are not (the game has them in memory only)")
    if args.dry_run:
        return

    catalog = json.loads(args.catalog.read_text(encoding="utf-8"))
    catalog["clothing"] = clothing
    catalog.setdefault("counts", {})["clothing"] = len(clothing)
    catalog["counts"]["clothing_named"] = len(named_entries)
    catalog.setdefault("sources", {})["clothing"] = (
        "names: the game's own name table, read from the memory of the running game: every "
        "garment_ and costume_ name it holds, hash = the "
        "32-bit JOAAT of the lowercase name, the key the table files it under (checked for every name). "
        + (f"{coverage} of them are among the {len(keys)} item keys the game's data files refer to. "
           if coverage is not None else "")
        + (f"The game's item database holds {live[0]} items: {live[1]} of the {live[2]} garment names are "
           f"items, and {live[3]} items share the garments' categories ({live[3] - live[1]} of them have "
           "no known name). " if live else "")
        + (f"Those {report['unnamed']} items with no known name are entries too, known by their key only: "
           "name null, display_name `Unnamed <category> 0x…` (a label, not the game's), class from the "
           "category, character Unknown (nothing says whose they are), source unnamed; they come after "
           "the named entries. " if report["unnamed"] else "")
        + "Costumes are outfits of the game's outfit database, not items; Elements lists the items "
        "each is made of (a hash where the item's name is not known). "
        + "category: the item's own record in memory where one was found, else from the type in the "
        "name; class, character, type, model, variant: from the name (mr1/m: Jason, fr1/f: Lucia). "
        "source per entry: game-memory, known-names (a name from earlier research whose hash is "
        "one of the game's item keys), or unnamed."
    )
    args.catalog.write_text(json.dumps(catalog, ensure_ascii=False, separators=(",", ":")), encoding="utf-8", newline="\n")
    print(f"wrote {args.catalog}")


if __name__ == "__main__":
    main(sys.argv[1:])
