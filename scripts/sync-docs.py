#!/usr/bin/env python3
"""Copy ROME VI's documentation from a romevi-server checkout into the portal.

    python scripts/sync-docs.py <romevi-server checkout> [--catalog <catalog.json>]

What it copies, into web/content/ (read by the website's build and embedded in the API):

  site/**             docs/site/: the guides (Markdown with front matter) and _nav.yml
  nav.json            _nav.yml as JSON, so neither the website nor the API needs a YAML parser
  romevi-api.json     docs/api/romevi-api.json: the generated reference (natives included)
  catalog/            the game catalog, when --catalog is given: catalog.json (vehicles,
                      weapons, weapon specs, peds, clothing, each in the order the site
                      lists it, and where the data comes from; what the hashes are, in our
                      words),
                      peds-details.jsonl (each ped's wardrobe in full, one line a ped: what
                      only its own page shows; catalog.json keeps its counts and its
                      outfits' names) and
                      objects.txt (every object's name, one a line: an object's keys are
                      hashes of its name, which the website and the API compute)
  SOURCE.json         where it all came from: the server commit, whether its docs had
                      uncommitted changes, the catalog's counts, and when the copy was made

With --catalog, the images the entries name (the weapons' icons) are copied to
web/public/catalog/<folder>/, which the website serves as /catalog/<folder>/<name>.webp; an
image that is not WebP is converted. The catalog's unnamed renders (ui_renders) are not copied.
Without --catalog, a catalog copied earlier stays as it is.

Line ends become LF, and the reference's \\r\\n inside strings become \\n. Everything else is
copied as it is. Needs PyYAML, and Pillow for --catalog (pip install pyyaml pillow).
"""

import json
import re
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "web" / "content"
IMAGES = ROOT / "web" / "public" / "catalog"


def git(repo, *args):
    result = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def lf(text):
    return text.replace("\r\n", "\n")


def copy_site(server):
    source = server / "docs" / "site"
    if not (source / "_nav.yml").is_file():
        sys.exit(f"{source} has no _nav.yml: is {server} a romevi-server checkout?")
    target = CONTENT / "site"
    if target.exists():
        shutil.rmtree(target)
    count = 0
    for path in sorted(source.rglob("*")):
        if not path.is_file():
            continue
        out = target / path.relative_to(source)
        out.parent.mkdir(parents=True, exist_ok=True)
        if path.suffix in (".md", ".yml", ".yaml"):
            out.write_text(lf(path.read_text(encoding="utf-8")), encoding="utf-8", newline="\n")
        else:
            shutil.copyfile(path, out)
        count += 1
    return count


def write_nav():
    import yaml  # PyYAML

    nav = yaml.safe_load((CONTENT / "site" / "_nav.yml").read_text(encoding="utf-8"))
    pages = {p.relative_to(CONTENT / "site").as_posix() for p in (CONTENT / "site").rglob("*.md")}
    for entry in nav:
        listed = [entry["path"]] if "path" in entry else [p for s in entry.get("sections", []) for p in s["pages"]]
        for page in listed:
            if page not in pages:
                sys.exit(f"_nav.yml lists {page}, which docs/site does not have")
    (CONTENT / "nav.json").write_text(json.dumps(nav, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")


def copy_reference(server):
    source = server / "docs" / "api" / "romevi-api.json"
    text = lf(source.read_text(encoding="utf-8"))
    # A \r\n escape inside a string (not an escaped backslash before r) becomes \n.
    text = re.sub(r"(?<!\\)\\r\\n", r"\\n", text)
    data = json.loads(text)
    if data.get("schema_version") != 2:
        sys.exit(f"romevi-api.json has schema_version {data.get('schema_version')}; the portal reads version 2")
    (CONTENT / "romevi-api.json").write_text(text, encoding="utf-8", newline="\n")
    return data["counts"]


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
    """The 64-bit model key model natives take: MurmurHash3_x64_128 of the lowercase name, seed 0, h1."""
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


def joaat(name):
    """The 32-bit JOAAT of the lowercase name (Hash.Of in a script)."""
    h = 0
    for b in name.lower().encode("ascii"):
        h = (h + b) & 0xFFFFFFFF
        h = (h + (h << 10)) & 0xFFFFFFFF
        h ^= h >> 6
    h = (h + (h << 3)) & 0xFFFFFFFF
    h ^= h >> 11
    return (h + (h << 15)) & 0xFFFFFFFF


# The kinds the website shows. Objects are names only (their keys follow from the names);
# ui_renders are not published.
CATALOG_LISTS = (
    "vehicles",
    "weapons",
    "weapon_specs",
    "peds",
    "clothing",
    "blip_icons",
    "blip_styles",
    "blip_modifiers",
    "blip_colors",
    "marker_types",
    "marker_colors",
)
CATALOG_META = ("game_build", "generated", "sources", "counts")
# What the hashes are, in the portal's words (the catalog's own notes are not copied).
HASH_FIELDS = {
    "models": "vehicles, peds, objects: hash = the 64-bit model key that model natives take "
    "(REQUEST_MODEL, IS_MODEL_VALID, CREATE_VEHICLE, GET_ENTITY_MODEL read a full qword): "
    "MurmurHash3_x64_128 of the lowercase ASCII name, seed 0, its first 64-bit half. "
    "joaat = the 32-bit JOAAT of the lowercase name (Hash.Of in a script); the game stores it "
    "next to the key as the name hash, but model natives do not take it.",
    "weapons": "weapons, weapon_specs: hash = the 32-bit JOAAT of the lowercase name; weapon "
    "natives take a 32-bit key (Hash32), e.g. SET_CURRENT_PED_WEAPON.",
    "clothing": "clothing (garments and costumes): hash = the 32-bit JOAAT of the lowercase name, "
    "the key the game files a garment (an item) or a costume (an outfit) under. An item whose name "
    "is not known has name null and is used by this hash; its display_name is a label "
    "(Unnamed <category> 0x...), not the game's.",
    "wardrobes": "peds' wardrobes: an outfit's hash is its 32-bit name hash, the JOAAT of its name "
    "where the name is known (outfit_03); a piece's key is the 32-bit item key (the clothing's hash "
    "where the item is in the clothing list); its state, when given, the state's 32-bit key "
    "(none given: base, 0x44E21C90, the JOAAT of base).",
    "blips": "blip_icons, blip_styles, blip_modifiers, blip_colors: hash = the 32-bit JOAAT of the "
    "lowercase name, the key the game files the icon, style, modifier or colour under. "
    "SET_BLIP_SPRITE takes an icon's; BLIP_ADD_FOR_COORDS, BLIP_ADD_FOR_ENTITY, BLIP_ADD_FOR_RADIUS, "
    "_BLIP_ADD_FOR_STYLE and _BLIP_SET_STYLE a style's; BLIP_ADD_MODIFIER and BLIP_REMOVE_MODIFIER a "
    "modifier's. Styles and modifiers name their icon and colour by these keys (links). An entry "
    "whose name is not known has name null. swatch = a colour's RGBA as 8 hex digits.",
    "markers": "marker_types, marker_colors: hash = the 32-bit JOAAT of the lowercase name: the keys "
    "of a marker's type and colour, both carried in the structure _CREATE_MARKER reads.",
}


def wardrobe_summary(wardrobe):
    """What catalog.json (the lists, the API, MCP) keeps of a ped's wardrobe: its counts and its
    outfits' names (an outfit whose name is not known by its hash)."""
    outfits = wardrobe.get("outfits", [])
    return {
        "items": wardrobe.get("items", 0),
        "outfits": len(outfits),
        "picked": sum(1 for o in outfits if o[2]),
        "names": [o[1] or o[0] for o in outfits],
    }


# Fields only an entry's own page shows, by kind: written in full to <kind>-details.jsonl (one
# line an entry: {"slug", field: value}, in the kind's order) and kept in catalog.json as the
# summary the function gives.
DETAILS = {"peds": {"wardrobe": wardrobe_summary}}
# Kinds listed by name alone, the entries known by their key only last in the file's own order;
# the others put those with a picture first, then those with a display name, then the rest, each
# by name.
CATALOG_BY_NAME = ("clothing", "blip_styles", "blip_modifiers", "blip_colors", "marker_types", "marker_colors")


def catalog_order(kind, entries):
    """The order the website and the API list a kind in (both keep the file's order)."""

    def name(entry):
        return entry.get("name") or "~"

    if kind in CATALOG_BY_NAME:
        return sorted(entries, key=name)
    return sorted(entries, key=lambda e: (not e.get("image"), not e.get("display_name"), name(e)))


def copy_catalog(path):
    from PIL import Image  # Pillow, for an image that is not WebP yet

    catalog = json.loads(path.read_text(encoding="utf-8"))
    target = CONTENT / "catalog"
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    if IMAGES.exists():
        shutil.rmtree(IMAGES)
    out = {key: catalog[key] for key in CATALOG_META if key in catalog}
    out["hash_fields"] = HASH_FIELDS
    images = {}
    for kind in CATALOG_LISTS:
        entries = catalog.get(kind, [])
        for entry in entries:
            entry.pop("image_source", None)
            image = entry.get("image")
            if not image:
                entry.pop("image", None)
                continue
            source = Path(image) if Path(image).is_absolute() else path.parent / image
            if not source.is_file():
                print(f"note: {kind}/{entry['name']}: no image at {source}")
                entry.pop("image")
                continue
            name = source.stem + ".webp"
            folder = source.parent.name
            published = IMAGES / folder / name
            if published not in images:
                published.parent.mkdir(parents=True, exist_ok=True)
                if source.suffix.lower() == ".webp":
                    shutil.copyfile(source, published)
                else:
                    with Image.open(source) as picture:
                        picture.save(published, "WEBP", quality=80, method=6)
                images[published] = published.stat().st_size
            entry["image"] = f"/catalog/{folder}/{name}"
        out[kind] = catalog_order(kind, entries)
    details = write_details(out, target)
    (target / "catalog.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")

    # Objects: their names only. Each key is checked against model_key and joaat of the name;
    # the few that differ (none so far) are kept with their keys.
    names = []
    odd = {}
    for entry in catalog.get("objects", []):
        name = entry["name"]
        names.append(name)
        key, name_hash = int(entry["hash"], 16), int(entry["joaat"], 16) if entry.get("joaat") else None
        if key != model_key(name) or (name_hash is not None and name_hash != joaat(name)):
            odd[name] = [entry["hash"], entry.get("joaat")]
    names.sort()
    (target / "objects.txt").write_text("\n".join(names) + "\n", encoding="utf-8", newline="\n")
    if odd:
        (target / "objects-keys.json").write_text(json.dumps(odd, indent=1) + "\n", encoding="utf-8", newline="\n")
        print(f"note: {len(odd)} objects whose keys are not their names' hashes; kept in objects-keys.json")
    kinds = {kind: len(out[kind]) for kind in CATALOG_LISTS} | {"objects": len(names)}
    return kinds, details, len(images), sum(images.values())


def write_details(out, target):
    """Moves the DETAILS fields of `out`'s entries to <kind>-details.jsonl, leaving their
    summaries; returns {kind: how many entries have details} and the wardrobes' counts."""
    counts = {}
    for kind, fields in DETAILS.items():
        lines = []
        for entry in out.get(kind, []):
            line = {}
            for field, summary in fields.items():
                value = entry.pop(field, None)
                if value is not None:
                    line[field] = value
                    entry[field] = summary(value)
            if line:
                lines.append(json.dumps({"slug": entry["name"] or entry["hash"], **line}, ensure_ascii=False, separators=(",", ":")))
        if lines:
            (target / f"{kind}-details.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
            counts[kind] = len(lines)
    wardrobes = [e["wardrobe"] for e in out.get("peds", []) if "wardrobe" in e]
    if wardrobes:
        counts["wardrobes"] = {"peds": len(wardrobes), "outfits": sum(w["outfits"] for w in wardrobes)}
    return counts


def main(argv):
    catalog = None
    if "--catalog" in argv:
        at = argv.index("--catalog")
        catalog = Path(argv[at + 1]).resolve()
        del argv[at : at + 2]
    if len(argv) != 1:
        sys.exit(__doc__)
    server = Path(argv[0]).resolve()
    CONTENT.mkdir(parents=True, exist_ok=True)

    pages = copy_site(server)
    write_nav()
    counts = copy_reference(server)

    previous = CONTENT / "SOURCE.json"
    record = {
        "repository": "romevi-server",
        "commit": git(server, "rev-parse", "HEAD"),
        "commit_date": git(server, "log", "-1", "--format=%cI"),
        "branch": git(server, "rev-parse", "--abbrev-ref", "HEAD"),
        # Uncommitted changes under docs/ at the time of the copy: the commit alone does not say
        # what was copied.
        "docs_modified": bool(git(server, "status", "--porcelain", "--", "docs")),
        "synced_at": datetime.now(timezone.utc).replace(microsecond=0).isoformat(),
        "guides": pages,
        "reference": counts,
        "catalog": None,
    }
    if catalog:
        kinds, details, images, size = copy_catalog(catalog)
        record["catalog"] = {"source": catalog.name, "kinds": kinds, "details": details, "images": images, "image_bytes": size}
        print(f"catalog: {kinds}, details {details}, {images} images, {size / 1e6:.1f} MB of WebP")
    elif previous.is_file():
        record["catalog"] = json.loads(previous.read_text(encoding="utf-8")).get("catalog")
    previous.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"synced {pages} guide files and the reference from romevi-server {record['commit']}"
          + (" (with uncommitted changes in docs/)" if record["docs_modified"] else ""))


if __name__ == "__main__":
    main(sys.argv[1:])
