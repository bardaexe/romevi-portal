#!/usr/bin/env node
/*
 * Read every ped model's wardrobe kit file from the game and write what the catalog needs of it,
 * one JSON line a file, for scripts/catalog-wardrobes.py.
 *
 *   node scripts/catalog-wardrobes-kits.mjs --game <game folder> --reader <asset reader app folder>
 *       --index <asset reader library index folder> --out <ped-kits.jsonl>
 *
 * --game: the game folder (read only). Its packs.rpf holds the kit files (`.zkit`), one a ped
 *   model, under the model's name.
 * --reader: the folder of the asset reader's modules (rpf9.mjs, wardrobe-catalog.mjs,
 *   library-index.mjs): the archive and kit file decoders.
 * --index: the asset reader's library index of the same game (index.bin, labels.jsonl): the
 *   labels stored inside the drawables, by archive hash. A piece's description comes from them.
 *
 * A line: { "key": "<64-bit name hash of the file, the ped's model key>", "items": [[item key,
 * parent key, category hash]…], "kits": [[kit key, [[member key, state key]…]]…], "worn":
 * [[item key, state key, drawable label]…] } with every key a number. `worn` covers the (item,
 * state) pairs the kits use whose drawable has a label (the state's own, or one inherited from the
 * item's parents, as the game resolves it). Nothing of the game's files is written but these keys
 * and labels. Needs Node 20 or later.
 */
import { createWriteStream } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const { values: args } = parseArgs({ options: { game: { type: 'string' }, reader: { type: 'string' }, index: { type: 'string' }, out: { type: 'string' } } });
if (!args.game || !args.reader || !args.index || !args.out) {
  console.error('usage: node scripts/catalog-wardrobes-kits.mjs --game <dir> --reader <dir> --index <dir> --out <file>');
  process.exit(2);
}
const load = (name) => import(pathToFileURL(join(args.reader, name)).href);
const { GameExecutable, openArchive, streamPayload, joaatName32 } = await load('rpf9.mjs');
const { decodeWardrobeCatalog, wornState } = await load('wardrobe-catalog.mjs');
const { loadIndex, loadLabels, modelExtensions } = await load('library-index.mjs');

const NONE = '0000000000000000';
const exe = new GameExecutable(join(args.game, 'game_scarlett_master.exe'));
const index = loadIndex(args.index);
if (!index) throw new Error(`no library index in ${args.index}`);
index.extensionOf = (type) => exe.extension(type);
loadLabels(args.index, index);

// Drawable archive hash → its label (the largest copy, the highest detail), and the JOAAT of each
// label → the same, for items that name their drawables by name hash.
const byHash = new Map();
const byName = new Map();
for (const [row, entry] of index.labels) {
  if (index.isArchive(row) || !modelExtensions.has(index.extension(row)) || !entry.labels.length) continue;
  const label = entry.labels[0].toLowerCase();
  const hash = index.hash64(row);
  const known = byHash.get(hash);
  if (!known || index.size[row] > known.size) byHash.set(hash, { label, size: index.size[row] });
  for (const l of entry.labels) {
    const key = parseInt(joaatName32(Buffer.from(l.toLowerCase())), 16);
    const had = byName.get(key);
    if (!had || index.size[row] > had.size) byName.set(key, { label: l.toLowerCase(), size: index.size[row] });
  }
}
console.log(`labels: ${byHash.size} drawables by archive hash, ${byName.size} by name hash`);

const packs = join(args.game, 'packs.rpf');
const top = openArchive(exe, packs);
const out = createWriteStream(args.out);
let files = 0, bad = 0, pairs = 0, labelled = 0;
for (const nested of top.rows.filter((r) => r.kind === 'archive')) {
  const archive = openArchive(exe, packs, top.start + nested.offset, nested.size);
  for (const row of archive.rows) {
    if (exe.extension(row.type) !== 'zkit') continue;
    const chunks = [];
    for await (const part of streamPayload(exe, archive, row)) chunks.push(part);
    let catalog;
    try {
      catalog = decodeWardrobeCatalog(Buffer.concat(chunks));
    } catch {
      bad++;
      continue;
    }
    const worn = [];
    const seen = new Set();
    for (const kit of catalog.kits) {
      for (const { child, state } of kit.members) {
        const item = catalog.presets.get(child);
        const pair = `${child}:${state}`;
        if (!item || seen.has(pair)) continue;
        seen.add(pair);
        pairs++;
        const w = wornState(catalog, item, state);
        const found = w.drawable !== NONE ? byHash.get(w.drawable) : w.names.map((n) => byName.get(n)).find(Boolean);
        if (found) {
          worn.push([child, state, found.label]);
          labelled++;
        }
      }
    }
    const line = {
      key: row.hash64,
      items: [...catalog.presets.values()].map((p) => [p.id, p.parent, p.category]),
      kits: catalog.kits.map((k) => [k.id, k.members.map((m) => [m.child, m.state])]),
      worn,
    };
    out.write(JSON.stringify(line) + '\n');
    files++;
  }
}
await new Promise((resolve, reject) => out.end((error) => (error ? reject(error) : resolve())));
console.log(`kit files: ${files} read, ${bad} not decoded; (item, state) pairs used by kits: ${pairs}, ${labelled} with a drawable label`);
