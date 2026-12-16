// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import { Link, type To } from 'react-router';
import { classNames } from '@/lib/class-names';
import { buttonClass } from './button';

/** Slots around the current page's numbers: the first and last page, and a gap on each side. */
const FRAME_SLOTS = 4;
/** With more pages than this, a form takes a page number. */
const PAGE_FORM_AFTER = 10;

/**
 * The page numbers to show: the first, the last, and the current one with `around` on each
 * side; `gap` where numbers are left out. A gap never hides a single number: that number is
 * shown instead. Few pages are all shown.
 */
export function paginationWindow(page: number, pages: number, around = 1): (number | 'gap')[] {
  if (pages < 1) return [];
  if (pages <= 2 * around + 1 + FRAME_SLOTS) return Array.from({ length: pages }, (_, i) => i + 1);
  const current = Math.min(Math.max(page, 1), pages);
  const shown = new Set([1, pages]);
  for (let near = current - around; near <= current + around; near++) if (near >= 1 && near <= pages) shown.add(near);
  const sorted = [...shown].sort((a, b) => a - b);
  const result: (number | 'gap')[] = [];
  for (const shownPage of sorted) {
    const last = result.at(-1);
    if (typeof last === 'number' && shownPage - last === 2) result.push(shownPage - 1);
    else if (typeof last === 'number' && shownPage - last > 2) result.push('gap');
    result.push(shownPage);
  }
  return result;
}

const item = classNames(buttonClass({ variant: 'ghost', size: null }), 'h-8 min-w-8 px-1.5 text-secondary tabular-nums sm:px-2 pointer-coarse:h-10 pointer-coarse:min-w-10 [&_svg]:size-4');

function PageLink({ to, label, current, disabled, className, children }: { to: To; label: string; current?: boolean; disabled?: boolean; className?: string; children: ReactNode }) {
  if (disabled) {
    return (
      <span role="link" aria-disabled="true" aria-label={label} className={classNames(item, 'cursor-default opacity-35 hover:bg-transparent hover:text-fg-2', className)}>
        {children}
      </span>
    );
  }
  return (
    <Link to={to} aria-label={label} aria-current={current ? 'page' : undefined} className={classNames(item, current && 'bg-accent-soft text-accent-fg hover:bg-accent-soft hover:text-accent-fg', className)}>
      {children}
    </Link>
  );
}

interface PaginationProps {
  page: number;
  pages: number;
  /** Where page `n` is: its link, so a page opens in a new tab too. */
  to: (page: number) => To;
  /** Goes to page `n` (the "Go to page" field). */
  onGo: (page: number) => void;
  /** Its name for screen readers: two on one page need two names. */
  label?: string;
  className?: string;
}

/**
 * Pages of a list: First, Previous, the numbers around the current one, Next, Last, as links;
 * with more than ten pages, a field to go to any page. The ends are disabled and out of the tab
 * order where there is nowhere to go.
 */
export function Pagination({ page, pages, to, onGo, label = 'Pagination', className }: PaginationProps) {
  const id = useId();
  const [typed, setTyped] = useState('');
  if (pages <= 1) return null;
  const first = page <= 1;
  const last = page >= pages;
  return (
    <nav aria-label={label} className={classNames('flex flex-wrap items-center justify-between gap-x-4 gap-y-2', className)}>
      <ul className="flex flex-wrap items-center gap-0.5 sm:gap-1">
        <li className="hidden sm:block">
          <PageLink to={to(1)} label="First page" disabled={first}>
            <ChevronsLeft />
          </PageLink>
        </li>
        <li>
          <PageLink to={to(page - 1)} label="Previous page" disabled={first}>
            <ChevronLeft />
          </PageLink>
        </li>
        {paginationWindow(page, pages).map((entry, i) =>
          entry === 'gap' ? (
            <li key={`gap-${i}`} aria-hidden="true" className="px-1 text-secondary text-fg-4 select-none">
              …
            </li>
          ) : (
            <li key={entry}>
              <PageLink to={to(entry)} label={`Page ${entry}`} current={entry === page}>
                {entry}
              </PageLink>
            </li>
          ),
        )}
        <li>
          <PageLink to={to(page + 1)} label="Next page" disabled={last}>
            <ChevronRight />
          </PageLink>
        </li>
        <li className="hidden sm:block">
          <PageLink to={to(pages)} label="Last page" disabled={last}>
            <ChevronsRight />
          </PageLink>
        </li>
      </ul>
      {pages > PAGE_FORM_AFTER && (
        <form
          className="flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            const typedPage = Math.trunc(Number(typed));
            if (!Number.isFinite(typedPage) || typed.trim() === '') return;
            onGo(Math.min(Math.max(typedPage, 1), pages));
            setTyped('');
          }}
        >
          <label htmlFor={id} className="text-caption whitespace-nowrap text-fg-3">
            Go to page
          </label>
          <input
            id={id}
            type="number"
            inputMode="numeric"
            min={1}
            max={pages}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            placeholder={String(page)}
            className="h-8 w-20 rounded-md border border-line bg-fill-1 px-2 text-secondary text-fg tabular-nums placeholder:text-fg-4 hover:border-line-2 focus-visible:border-accent/60 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none pointer-coarse:h-10"
          />
        </form>
      )}
    </nav>
  );
}
