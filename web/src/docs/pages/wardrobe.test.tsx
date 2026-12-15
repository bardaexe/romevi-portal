import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router';
import { afterEach, describe, expect, it } from 'vitest';
import type { CatalogEntry, CatalogWardrobe, WardrobeOutfit } from '../types';
import { findOutfits, OUTFITS_PAGE, outfitLabel, pageOf, Wardrobe, WornBy } from './wardrobe';

const pad = (n: number) => String(n).padStart(2, '0');
const outfit = (n: number): WardrobeOutfit => [`0x0000AA${pad(n)}`, n === 24 ? null : `outfit_${pad(n)}`, n % 2 ? 1 : 0, n % 2 ? 0.973 : null, n === 3 ? 'jacketbomber · bootstactical' : 'tshirtpolo · pantscargo', n === 22 ? [0, 2] : [0, 1]];
const wardrobe: CatalogWardrobe = {
  items: 177,
  outfits: Array.from({ length: 25 }, (_, i) => outfit(i)),
  pieces: [['0x00000010', 'tshirts', 'tshirtpolo', null, 'garment_s01_tshirtpolo_mr1_000_001'], ['0x00000011', '0xD7C6BADD'], ['0x0EE1C578', 'armortorso', 'armortorsomilitary', '0x00000077', '0x0EE1C578']],
};

function Where() {
  const at = useLocation();
  return <output data-testid="where">{at.search}</output>;
}

function show(path: string, node: React.ReactNode) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route
          path="/docs/catalog/:kind/:name"
          element={
            <>
              {node}
              <Where />
            </>
          }
        />
      </Routes>
    </MemoryRouter>,
  );
}

afterEach(cleanup);

describe('finding outfits', () => {
  it('by name, hash, description or a piece they hold, in any case', () => {
    const at = (q: string) => findOutfits(wardrobe, q).map(({ at }) => at);
    expect(at('')).toHaveLength(25);
    expect(at('OUTFIT_03')).toEqual([3]);
    expect(at('0x0000aa24')).toEqual([24]);
    expect(at('jacketbomber')).toEqual([3]);
    // A piece's key, description or category: only the outfit that holds it.
    expect(at('0x0EE1C578')).toEqual([22]);
    expect(at('armortorso')).toEqual([22]);
    expect(at('nothing')).toEqual([]);
    expect(outfitLabel(wardrobe.outfits[24]!)).toBe('0x0000AA24');
  });

  it('knows which page an outfit is on', () => {
    const all = findOutfits(wardrobe, '');
    expect(pageOf(all, 'outfit_03')).toBe(1);
    expect(pageOf(all, 'outfit_22')).toBe(2);
    expect(pageOf(all, '0x0000AA24')).toBe(2);
    expect(pageOf(all, 'missing')).toBe(1);
    expect(OUTFITS_PAGE).toBe(20);
  });
});

describe('a ped’s wardrobe', () => {
  it('lists a page of outfits with their counts, and opens one onto its pieces', () => {
    show('/docs/catalog/peds/g_m_y_guard_00', <Wardrobe wardrobe={wardrobe} />);
    expect(screen.getByText(/25 outfits, 12 of them picked by the game/)).toBeTruthy();
    expect(screen.getByText(/use 3 of the 177 items/)).toBeTruthy();
    expect(screen.getByText('Page 1 of 2 · 25 outfits')).toBeTruthy();
    expect(screen.getAllByRole('button', { expanded: false })).toHaveLength(OUTFITS_PAGE);
    expect(screen.getAllByText('Picked by the game · 0.973')).toHaveLength(10);
    fireEvent.click(screen.getByRole('button', { name: /outfit_03/ }));
    expect(screen.getByTestId('where').textContent).toBe('?outfit=outfit_03');
    const table = screen.getByRole('table');
    // A piece in the clothing list links to its page; one with no label says so.
    expect(within(table).getByRole('link', { name: '0x00000010' }).getAttribute('href')).toBe('/docs/catalog/clothing/garment_s01_tshirtpolo_mr1_000_001');
    expect(within(table).getByText('no label')).toBeTruthy();
    expect(within(table).getAllByText('base')).toHaveLength(2);
  });

  it('opens the outfit its address names on that outfit’s page', () => {
    show('/docs/catalog/peds/g_m_y_guard_00?outfit=outfit_22', <Wardrobe wardrobe={wardrobe} />);
    expect(screen.getByText('Page 2 of 2 · 25 outfits')).toBeTruthy();
    expect(screen.getByRole('button', { expanded: true }).textContent).toContain('outfit_22');
    expect(screen.getByText('0x00000077')).toBeTruthy();
  });

  it('narrows the outfits to those holding a key, and marks the piece', () => {
    show('/docs/catalog/peds/g_m_y_guard_00?q=0x0ee1c578&outfit=outfit_22', <Wardrobe wardrobe={wardrobe} />);
    expect(screen.getByText('1 of 25 outfits')).toBeTruthy();
    expect((screen.getByRole('searchbox') as HTMLInputElement).value).toBe('0x0ee1c578');
    const marked = screen.getAllByRole('row').filter((r) => r.getAttribute('aria-current'));
    expect(marked.map((r) => r.textContent)).toEqual([expect.stringContaining('0x0EE1C578')]);
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: '' } });
    expect(screen.getByTestId('where').textContent).toBe('?outfit=outfit_22');
  });
});

describe('a garment’s peds', () => {
  const entry: CatalogEntry = { name: null, hash: '0x0EE1C578', peds: ['player_story000_01', '0x000000000000000D'], peds_count: 50 };

  it('links each to its wardrobe narrowed to the garment, and counts the rest', () => {
    show('/docs/catalog/clothing/0x0EE1C578', <WornBy entry={entry} />);
    expect(screen.getByText(/50 peds’ wardrobe kits hold this item; the first 2/)).toBeTruthy();
    expect(screen.getByRole('link', { name: 'player_story000_01' }).getAttribute('href')).toBe('/docs/catalog/peds/player_story000_01?q=0x0EE1C578');
    expect(screen.getByRole('link', { name: '0x000000000000000D' })).toBeTruthy();
    expect(screen.getByText('and 48 more')).toBeTruthy();
  });

  it('shows nothing for a garment no ped holds', () => {
    const { container } = show('/docs/catalog/clothing/x', <WornBy entry={{ name: 'x', hash: '0x1' }} />);
    expect(container.querySelector('h2')).toBeNull();
  });
});
