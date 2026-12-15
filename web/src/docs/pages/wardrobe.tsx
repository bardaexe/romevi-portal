import { ChevronRight, Search } from 'lucide-react';
import { useEffect, useMemo, useRef } from 'react';
import { Link, useSearchParams } from 'react-router';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Pagination } from '@/components/ui/pagination';
import { cn } from '@/lib/cn';
import { CopyValue, PartTitle } from '../components';
import { readPage, withPage } from '../catalog-state';
import { encodeName } from '../names';
import type { CatalogEntry, CatalogWardrobe, WardrobeOutfit, WardrobePiece } from '../types';

/*
 * A ped's wardrobe on its page: its outfits, a page of them at a time, each opening onto the
 * pieces it holds; and on a garment's page, the peds whose wardrobes hold it. The page's address
 * keeps the state: `page`, `q` (narrows the outfits) and `outfit` (the one open).
 */

/** Outfits a page. */
export const OUTFITS_PAGE = 20;

/** An outfit as the page names it: its name, or its hash when the game's data spells none. */
export function outfitLabel(o: WardrobeOutfit) {
  return o[1] ?? o[0];
}

/**
 * The outfits a query keeps, with their place in the wardrobe: by the outfit's name, hash or
 * description, or by a piece it holds (its key, state, description or category). Upper and
 * lower case alike; an empty query keeps them all.
 */
export function findOutfits(w: CatalogWardrobe, query: string): { outfit: WardrobeOutfit; at: number }[] {
  const all = w.outfits.map((outfit, at) => ({ outfit, at }));
  const q = query.trim().toLowerCase();
  if (!q) return all;
  const piece = (p: WardrobePiece | undefined) => !!p && p.slice(0, 4).some((v) => typeof v === 'string' && v.toLowerCase().includes(q));
  return all.filter(({ outfit: o }) => [o[0], o[1], o[4]].some((v) => v?.toLowerCase().includes(q)) || o[5].some((i) => piece(w.pieces[i])));
}

/** The page an outfit is on, among `list`; 1 when it is not in it. */
export function pageOf(list: { outfit: WardrobeOutfit }[], wanted: string) {
  const i = list.findIndex(({ outfit }) => outfit[0] === wanted || outfit[1] === wanted);
  return i < 0 ? 1 : Math.floor(i / OUTFITS_PAGE) + 1;
}

export function Wardrobe({ wardrobe }: { wardrobe: CatalogWardrobe }) {
  const [params, setParams] = useSearchParams();
  const q = params.get('q') ?? '';
  const open = params.get('outfit') ?? '';
  const found = useMemo(() => findOutfits(wardrobe, q), [wardrobe, q]);
  const pages = Math.max(1, Math.ceil(found.length / OUTFITS_PAGE));
  // An outfit opened by its address, with no page given, is shown on its own page.
  const asked = params.get('page');
  const page = Math.min(asked ? readPage(asked) : open ? pageOf(found, open) : 1, pages);
  const shown = found.slice((page - 1) * OUTFITS_PAGE, page * OUTFITS_PAGE);
  const picked = wardrobe.outfits.filter((o) => o[2]).length;
  const used = useMemo(() => new Set(wardrobe.outfits.flatMap((o) => o[5].map((i) => wardrobe.pieces[i]?.[0]))).size, [wardrobe]);

  const set = (change: (p: URLSearchParams) => void, replace = true) =>
    setParams(
      (p) => {
        const out = new URLSearchParams(p);
        change(out);
        return out;
      },
      { replace, preventScrollReset: true },
    );
  const toggle = (o: WardrobeOutfit) =>
    set((p) => {
      if (open === o[0] || open === o[1]) p.delete('outfit');
      else p.set('outfit', outfitLabel(o));
    });
  const search = (value: string) =>
    set((p) => {
      if (value) p.set('q', value);
      else p.delete('q');
      p.delete('page');
    });
  const to = (n: number) => ({ search: `?${withPage(params, n).toString()}` });

  // The outfit opened by the address comes into view once.
  const target = useRef<HTMLLIElement>(null);
  const scrolled = useRef(false);
  useEffect(() => {
    if (scrolled.current || !open || !target.current) return;
    scrolled.current = true;
    target.current.scrollIntoView?.({ block: 'start' });
  }, [open]);

  return (
    <>
      <PartTitle id="wardrobe">Wardrobe</PartTitle>
      <p className="text-body text-fg-2">
        {wardrobe.outfits.length.toLocaleString('en')} {wardrobe.outfits.length === 1 ? 'outfit' : 'outfits'}
        {picked > 0 && `, ${picked.toLocaleString('en')} of them picked by the game`}. They use {used.toLocaleString('en')} of the {wardrobe.items.toLocaleString('en')} items its wardrobe kit holds.
      </p>
      <p className="mt-2 text-secondary text-fg-3">
        The game dresses a ped of this model in one of these outfits. <b className="font-semibold text-fg-2">Picked by the game</b> marks the outfits the game itself may choose for a ped of this model; the number is the weight of that choice. An outfit is
        known by its name hash; its name is shown where the hash spells one (<code className="font-mono text-[13px]">outfit_03</code>). Its pieces are items of the wardrobe kit, each in a state; the garment words come from the labels of their models.
      </p>
      {(wardrobe.outfits.length > OUTFITS_PAGE || q) && (
        <div className="relative mt-4">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input type="search" value={q} onChange={(e) => search(e.target.value)} maxLength={64} placeholder="Outfit, garment or key (0x…)" aria-label="Search the outfits" className="pl-9" />
        </div>
      )}
      <div className="flex flex-col gap-3 py-3 sm:flex-row sm:items-center sm:justify-between">
        <p className="text-caption text-fg-4" aria-live="polite" aria-atomic="true">
          {found.length === 0 ? 'No outfit matches.' : `${pages > 1 ? `Page ${page} of ${pages} · ` : ''}${q ? `${found.length.toLocaleString('en')} of ` : ''}${wardrobe.outfits.length.toLocaleString('en')} outfits`}
        </p>
        {pages > 1 && <Pagination page={page} pages={pages} to={to} onGo={(n) => set((p) => p.set('page', String(n)), false)} label="Outfit pages" />}
      </div>
      {shown.length > 0 && (
        <ul className="divide-y divide-line rounded-lg border border-line">
          {shown.map(({ outfit, at }) => {
            const isOpen = open === outfit[0] || open === outfit[1];
            return (
              <li key={`${outfit[0]}-${at}`} ref={isOpen ? target : undefined} className="scroll-mt-24">
                <button type="button" onClick={() => toggle(outfit)} aria-expanded={isOpen} className="flex w-full items-start gap-2 px-3 py-2.5 text-left hover:bg-fill-1">
                  <ChevronRight className={cn('mt-0.5 size-4 shrink-0 text-fg-4 transition-transform', isOpen && 'rotate-90')} />
                  <span className="min-w-0 flex-1">
                    <span className="flex flex-wrap items-center gap-2">
                      <code className="font-mono text-[13px] text-fg">{outfitLabel(outfit)}</code>
                      {outfit[2] === 1 && <Badge tone="accent">Picked by the game{outfit[3] !== null ? ` · ${outfit[3]}` : ''}</Badge>}
                      <span className="text-caption text-fg-4">{outfit[5].length} pieces</span>
                    </span>
                    {outfit[4] && <span className="block truncate text-caption text-fg-3">{outfit[4]}</span>}
                  </span>
                </button>
                {isOpen && <OutfitPieces wardrobe={wardrobe} outfit={outfit} query={q} />}
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

function OutfitPieces({ wardrobe, outfit, query }: { wardrobe: CatalogWardrobe; outfit: WardrobeOutfit; query: string }) {
  const pieces = outfit[5].map((i) => wardrobe.pieces[i]).filter((p): p is WardrobePiece => !!p);
  const q = query.trim().toLowerCase();
  const marked = (p: WardrobePiece) => !!q && p.slice(0, 4).some((v) => typeof v === 'string' && v.toLowerCase().includes(q));
  return (
    <div className="border-t border-line bg-fill-1/40 px-3 pt-3 pb-4">
      <div className="flex flex-wrap gap-1.5">
        {outfit[1] && <CopyValue value={outfit[1]} label="Name" />}
        <CopyValue value={outfit[0]} label="Hash" />
      </div>
      <div className="doc-table mt-3">
        <table>
          <thead>
            <tr>
              <th>Item key</th>
              <th>Garment</th>
              <th>Category</th>
              <th>State</th>
            </tr>
          </thead>
          <tbody>
            {pieces.map((p, i) => (
              <tr key={`${p[0]}-${p[3] ?? ''}-${i}`} className={cn(marked(p) && 'bg-accent-soft')} aria-current={marked(p) || undefined}>
                <td className="font-mono text-[13px] whitespace-nowrap">
                  {p[4] ? (
                    <Link to={`/docs/catalog/clothing/${encodeName(p[4])}`} className="text-accent-fg hover:underline">
                      {p[0]}
                    </Link>
                  ) : (
                    <span className="text-fg-2">{p[0]}</span>
                  )}
                </td>
                <td className="text-fg-2">{p[2] ?? <span className="text-fg-4">no label</span>}</td>
                <td className={cn('text-fg-3', p[1].startsWith('0x') && 'font-mono text-[13px]')}>{p[1]}</td>
                <td className="font-mono text-[13px] text-fg-3">{p[3] ?? 'base'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {pieces.some((p) => p[4]) && <p className="mt-2 text-caption text-fg-4">A linked key is in the clothing list.</p>}
    </div>
  );
}

/** On a garment's page: the peds whose wardrobe kits hold it, each linked, and how many more. */
export function WornBy({ entry }: { entry: CatalogEntry }) {
  const peds = entry.peds ?? [];
  if (!peds.length) return null;
  const more = (entry.peds_count ?? peds.length) - peds.length;
  return (
    <>
      <PartTitle id="peds">In the wardrobes of</PartTitle>
      <p className="mb-3 text-secondary text-fg-3">
        {(entry.peds_count ?? peds.length).toLocaleString('en')} {(entry.peds_count ?? peds.length) === 1 ? 'ped’s wardrobe kit holds' : 'peds’ wardrobe kits hold'} this item
        {more > 0 ? `; the first ${peds.length}, the story protagonists first:` : ':'}
      </p>
      <ul className="flex flex-wrap gap-1.5">
        {peds.map((slug) => (
          <li key={slug}>
            <Link to={`/docs/catalog/peds/${encodeName(slug)}?q=${encodeURIComponent(entry.hash)}`} className="inline-flex h-7 items-center rounded-md border border-line px-2 font-mono text-[13px] text-fg-2 hover:border-line-2 hover:text-accent-fg">
              {slug}
            </Link>
          </li>
        ))}
        {more > 0 && <li className="inline-flex h-7 items-center px-1 text-caption text-fg-4">and {more.toLocaleString('en')} more</li>}
      </ul>
    </>
  );
}
