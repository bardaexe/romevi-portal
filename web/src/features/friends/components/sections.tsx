// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, ChevronDown, X } from 'lucide-react';
import { useState } from 'react';
import { classNames } from '@/lib/class-names';
import { acceptFriend, block, removeFriend, unblock, type Person } from '../api';
import { iconButton, Label, Row } from './rows';

// The list's sections for requests to you, requests you sent, and the people you blocked.

/** What a row's buttons do to a person, by name. */
export const ACTIONS = { accept: acceptFriend, remove: removeFriend, block, unblock };
export type Act = { action: keyof typeof ACTIONS; id: string };

interface Acting {
  people: Person[];
  act: (action: Act) => void;
  busy: (action: Act['action'], id: string) => boolean;
}

export function Requests({ people, act, busy }: Acting) {
  if (people.length === 0) return null;
  return (
    <section aria-label="Friend requests">
      <Label count={people.length}>Requests</Label>
      <ul>
        {people.map((person) => (
          <Row
            key={person.id}
            person={person}
            below="Wants to be friends"
            actions={
              <>
                <button className={classNames(iconButton, 'text-ok hover:text-ok')} aria-label={`Accept ${person.nickname}`} disabled={busy('accept', person.id)} onClick={() => act({ action: 'accept', id: person.id })}>
                  <Check />
                </button>
                <button className={iconButton} aria-label={`Decline ${person.nickname}`} disabled={busy('remove', person.id)} onClick={() => act({ action: 'remove', id: person.id })}>
                  <X />
                </button>
              </>
            }
          />
        ))}
      </ul>
    </section>
  );
}

export function Sent({ people, act, busy }: Acting) {
  if (people.length === 0) return null;
  return (
    <section aria-label="Requests you sent">
      <Label count={people.length}>Sent</Label>
      <ul>
        {people.map((person) => (
          <Row
            key={person.id}
            person={person}
            dim
            below="Request sent"
            actions={
              <button className={iconButton} aria-label={`Cancel the request to ${person.nickname}`} disabled={busy('remove', person.id)} onClick={() => act({ action: 'remove', id: person.id })}>
                <X />
              </button>
            }
          />
        ))}
      </ul>
    </section>
  );
}

/** The people you blocked: folded away, unless a search is on. */
export function Blocked({ people, act, busy, searching }: Acting & { searching: boolean }) {
  const [showBlocked, setShowBlocked] = useState(false);
  if (people.length === 0) return null;
  return (
    <section aria-label="Blocked">
      <button
        className="flex w-full cursor-pointer items-center gap-1.5 pt-5 pb-1.5 pl-[22px] text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase hover:text-fg-3"
        aria-expanded={showBlocked || searching}
        onClick={() => setShowBlocked((previous) => !previous)}
      >
        Blocked <span className="tabular-nums tracking-normal">{people.length}</span>
        <ChevronDown className={classNames('size-3 transition-transform duration-200 ease-out', (showBlocked || searching) && 'rotate-180')} />
      </button>
      {(showBlocked || searching) && (
        <ul>
          {people.map((person) => (
            <Row
              key={person.id}
              person={person}
              dim
              actions={
                <button
                  className="pressable h-7 cursor-pointer rounded-md px-2 text-caption text-fg-3 hover:bg-fill-3 hover:text-fg"
                  disabled={busy('unblock', person.id)}
                  onClick={() => act({ action: 'unblock', id: person.id })}
                >
                  Unblock
                </button>
              }
            />
          ))}
        </ul>
      )}
    </section>
  );
}
