import { Dialog } from '@base-ui/react/dialog';
import { useQuery } from '@tanstack/react-query';
import { CornerDownLeft, Search } from 'lucide-react';
import { useMemo, useState } from 'react';
import { useNavigate } from 'react-router';
import { Spinner } from '@/components/ui/spinner';
import { cn } from '@/lib/cn';
import { useDebounced } from '@/lib/use-debounced';
import { fetchDocFile, useNatives } from './data';
import { search, type SearchResult } from './search';
import type { SearchDoc } from './types';

const KIND_LABEL: Record<string, string> = {
  guide: 'Guide',
  section: 'Guide',
  class: 'Class',
  function: 'Function',
  method: 'Method',
  property: 'Property',
  hook: 'Hook',
  page: 'Page',
  global: 'Lua',
  shape: 'Table',
  reason: 'Reason',
  event: 'Event',
  command: 'Command',
  setting: 'Setting',
  manifest: 'Manifest',
  convar: 'Convar',
  ace: 'ACE',
  principal: 'Principal',
  native: 'Native',
  vehicle: 'Vehicle',
  weapon: 'Weapon',
  'weapon spec': 'Weapon spec',
  ped: 'Ped',
};

/** Search across everything, Ctrl K (or /) from any docs page. The index loads on first open. */
export function SearchDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/50 backdrop-blur-[2px]" />
        <Dialog.Popup className="glass popup-motion fixed top-[max(16px,10dvh)] left-1/2 z-50 flex max-h-[min(640px,80dvh)] w-[min(640px,calc(100vw-24px))] -translate-x-1/2 flex-col overflow-hidden rounded-xl bg-glass-solid focus:outline-none">
          <Dialog.Title className="sr-only">Search the docs</Dialog.Title>
          {open && <SearchPanel onDone={() => onOpenChange(false)} />}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function SearchPanel({ onDone }: { onDone: () => void }) {
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const navigate = useNavigate();
  const docs = useQuery({ queryKey: ['docs-search'], queryFn: () => fetchDocFile<SearchDoc[]>('search.json'), staleTime: Infinity, gcTime: Infinity });
  const natives = useNatives();
  const q = useDebounced(query, 60);
  const results: SearchResult[] = useMemo(() => (docs.data ? search(q, docs.data, natives.data?.rows, { limit: 40 }) : []), [q, docs.data, natives.data]);
  const loading = docs.isPending || natives.isPending;

  const go = (r: SearchResult | undefined) => {
    if (!r) return;
    onDone();
    navigate(r.url);
  };

  return (
    <>
      <div className="flex items-center gap-3 border-b border-line px-4">
        <Search className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} />
        <input
          autoFocus
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setActive(0);
          }}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown') {
              e.preventDefault();
              setActive((a) => Math.min(a + 1, results.length - 1));
            } else if (e.key === 'ArrowUp') {
              e.preventDefault();
              setActive((a) => Math.max(a - 1, 0));
            } else if (e.key === 'Enter') {
              e.preventDefault();
              go(results[active]);
            }
          }}
          placeholder="Search guides, classes, methods, hooks, natives, vehicles…"
          aria-label="Search"
          role="combobox"
          aria-expanded={results.length > 0}
          aria-controls="docs-search-results"
          aria-activedescendant={results[active] ? `docs-search-${active}` : undefined}
          className="h-14 min-w-0 flex-1 bg-transparent text-lead text-fg placeholder:text-fg-4 focus:outline-none"
        />
        {loading && <Spinner className="size-4 text-fg-3" />}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-2">
        {!q.trim() ? (
          <p className="px-3 py-6 text-center text-secondary text-fg-4">Names (Player:GetHealth, OnDied, GET_ENTITY_COORDS), hashes (0x…), or words (open ports, saving data).</p>
        ) : results.length === 0 && !loading ? (
          <p className="px-3 py-6 text-center text-secondary text-fg-3">Nothing matches “{q}”.</p>
        ) : (
          <ul id="docs-search-results" role="listbox" aria-label="Results">
            {results.map((r, i) => (
              <li key={`${r.url}-${i}`} id={`docs-search-${i}`} role="option" aria-selected={i === active}>
                <button
                  type="button"
                  onMouseMove={() => setActive(i)}
                  onClick={() => go(r)}
                  className={cn('flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2 text-left', i === active && 'bg-fill-2')}
                >
                  <span className="w-[74px] shrink-0 text-[11px] font-semibold tracking-[0.06em] text-fg-4 uppercase">{KIND_LABEL[r.kind] ?? r.kind}</span>
                  <span className="min-w-0 flex-1">
                    <span className={cn('block truncate text-body text-fg', r.kind !== 'guide' && r.kind !== 'section' && 'font-mono text-[13px]')}>{r.title}</span>
                    {r.detail && <span className="block truncate text-caption text-fg-3">{r.detail}</span>}
                  </span>
                  {i === active && <CornerDownLeft className="size-3.5 shrink-0 text-fg-4" />}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </>
  );
}
