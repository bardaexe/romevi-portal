/*
 * A catalog list's state lives in its address: `?page=N` (left out for page 1), `q`, `class`,
 * `character`, `pictures=1`. Changing the query or a filter drops the page; the page changes
 * alone.
 */
import type { CatalogFilters } from './data';

export const FILTER_KEYS = ['q', 'class', 'character', 'pictures'] as const;
export type FilterKey = (typeof FILTER_KEYS)[number];

export interface ListState {
  page: number;
  filters: CatalogFilters;
}

/** The page asked for: a whole number from 1, else 1. */
export function readPage(value: string | null) {
  const n = Number(value);
  return Number.isInteger(n) && n >= 1 ? n : 1;
}

export function readListState(params: URLSearchParams): ListState {
  return {
    page: readPage(params.get('page')),
    filters: {
      q: params.get('q') ?? '',
      class: params.get('class') ?? '',
      character: params.get('character') ?? '',
      pictures: params.get('pictures') === '1',
    },
  };
}

/** The address's parameters for state, the order fixed so equal states read the same. */
export function writeListState({ page, filters }: ListState): URLSearchParams {
  const out = new URLSearchParams();
  if (filters.q) out.set('q', filters.q);
  if (filters.class) out.set('class', filters.class);
  if (filters.character) out.set('character', filters.character);
  if (filters.pictures) out.set('pictures', '1');
  if (page > 1) out.set('page', String(page));
  return out;
}

/** The parameters with page `n`; anything else in them stays. */
export function withPage(params: URLSearchParams, n: number): URLSearchParams {
  const out = new URLSearchParams(params);
  if (n > 1) out.set('page', String(n));
  else out.delete('page');
  return out;
}

/** The parameters with a filter changed (empty or false clears it), back on page 1. */
export function withFilter(params: URLSearchParams, key: FilterKey, value: string | boolean): URLSearchParams {
  const out = new URLSearchParams(params);
  const text = typeof value === 'boolean' ? (value ? '1' : '') : value;
  if (text) out.set(key, text);
  else out.delete(key);
  out.delete('page');
  return out;
}

/** A link's address for page `n`: `?q=chair&page=3`, `?` alone for page 1 unfiltered. */
export function pageSearch(params: URLSearchParams, n: number) {
  return `?${withPage(params, n)}`;
}
