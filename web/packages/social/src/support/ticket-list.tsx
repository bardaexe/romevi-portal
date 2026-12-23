// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronRight } from 'lucide-react';
import { ago } from '../lib/format';
import { Card } from '../ui/card';
import type { Ticket } from '../api';
import { PlaceLink, useSocial } from '../host';
import { useText, type SocialKey } from '../text';
import { TicketStatus } from './ticket-status';

/** What a ticket is about: the API's code and the message it reads as. */
export const CATEGORIES: readonly (readonly [string, SocialKey])[] = [
  ['server', 'support.category.server'],
  ['asset', 'support.category.asset'],
  ['account', 'support.category.account'],
  ['billing', 'support.category.billing'],
  ['bug', 'support.category.bug'],
  ['other', 'support.category.somethingElse'],
];

export function TicketList({ tickets, showUser }: { tickets: Ticket[]; showUser?: boolean }) {
  const text = useText();
  const { locale } = useSocial();
  const category = (code: string) => {
    const key = CATEGORIES.find(([known]) => known === code)?.[1];
    return key ? text(key) : code;
  };
  return (
    <Card className="divide-y divide-line overflow-hidden">
      {tickets.map((ticket) => (
        <PlaceLink key={ticket.id} place={{ kind: 'ticket', id: ticket.id }} className="group flex items-center gap-3 px-4 py-4 transition-colors duration-150 hover:bg-fill-1 sm:gap-4 sm:px-5">
          <span className="tabular-nums w-9 shrink-0 font-mono text-caption text-fg-4 sm:w-12">#{ticket.number}</span>
          <div className="min-w-0 flex-1">
            <div className="truncate font-medium">{ticket.subject}</div>
            <div className="mt-0.5 text-secondary text-fg-3">
              {showUser && <><bdi>@{ticket.username}</bdi> · </>}
              {category(ticket.category)} · {text('support.updated', { ago: ago(ticket.updated_at, undefined, locale, text('times.justNow')) })}
            </div>
          </div>
          <TicketStatus status={ticket.status} />
          <ChevronRight className="size-4 text-fg-4 group-hover:text-fg-3 rtl:rotate-180" />
        </PlaceLink>
      ))}
    </Card>
  );
}
