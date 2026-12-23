// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MessageSquarePlus, Search, UserPlus, X } from 'lucide-react';
import { classNames } from '../lib/class-names';
import { useText } from '../text';
import { iconButton } from './rows';

/** The list's title row (new group, add a friend, close) and, once there is anyone, the search. */
export function ListHeader({
  canGroup,
  onGroup,
  adding,
  onAdding,
  onClose,
  search,
  query,
  onQuery,
}: {
  canGroup: boolean;
  onGroup: () => void;
  adding: boolean;
  onAdding: () => void;
  onClose?: () => void;
  search: boolean;
  query: string;
  onQuery: (query: string) => void;
}) {
  const text = useText();
  return (
    <>
      <div className="flex shrink-0 items-center justify-between gap-1 pt-[18px] pe-[14px] ps-[22px]">
        <h2 className="text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{text('friends.title')}</h2>
        <span className="flex-1" />
        {canGroup && (
          <button className={classNames(iconButton, 'size-8 [&_svg]:size-4')} aria-label={text('friends.newGroup')} title={text('friends.newGroup')} onClick={onGroup}>
            <MessageSquarePlus />
          </button>
        )}
        <button
          className={classNames(iconButton, 'size-8 [&_svg]:size-4', adding && 'bg-fill-2 text-fg')}
          aria-label={text('friends.add')}
          aria-expanded={adding}
          onClick={onAdding}
        >
          <UserPlus />
        </button>
        {onClose && (
          <button className={classNames(iconButton, 'size-8 [&_svg]:size-4')} aria-label={text('friends.close')} onClick={onClose}>
            <X />
          </button>
        )}
      </div>

      {search && (
        <div className="px-[14px] pt-3">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 start-2.5 size-3.5 -translate-y-1/2 text-fg-4" aria-hidden />
            <input
              type="search"
              value={query}
              onChange={(e) => onQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Escape' && query) {
                  e.stopPropagation();
                  onQuery('');
                }
              }}
              placeholder={text('friends.search')}
              aria-label={text('friends.search')}
              autoComplete="off"
              spellCheck={false}
              className="h-8 w-full rounded-md border border-transparent bg-fill-1 pe-2.5 ps-8 text-secondary text-fg placeholder:text-fg-4 transition-colors duration-150 hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
            />
          </div>
        </div>
      )}
    </>
  );
}
