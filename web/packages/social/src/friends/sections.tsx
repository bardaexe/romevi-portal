// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, ChevronDown, X } from 'lucide-react';
import { useState } from 'react';
import { classNames } from '../lib/class-names';
import type { Person, SocialApi } from '../api';
import { useText } from '../text';
import { iconButton, Label, Row } from './rows';

// The list's sections for requests to you, requests you sent, and the people you blocked.

/** What a row's buttons do to a person. */
export type Act = { action: 'accept' | 'remove' | 'block' | 'unblock'; id: string };

export function doAction(api: SocialApi, { action, id }: Act): Promise<unknown> {
  switch (action) {
    case 'accept':
      return api.acceptFriend(id);
    case 'remove':
      return api.removeFriend(id);
    case 'block':
      return api.blockPerson(id);
    case 'unblock':
      return api.unblockPerson(id);
  }
}

interface Acting {
  people: Person[];
  act: (action: Act) => void;
  busy: (action: Act['action'], id: string) => boolean;
}

export function Requests({ people, act, busy }: Acting) {
  const text = useText();
  if (people.length === 0) return null;
  return (
    <section aria-label={text('friends.requestsLabel')}>
      <Label count={people.length}>{text('friends.requests')}</Label>
      <ul>
        {people.map((person) => (
          <Row
            key={person.id}
            person={person}
            below={text('friends.wantsToBeFriends')}
            actions={
              <>
                <button className={classNames(iconButton, 'text-ok hover:text-ok')} aria-label={text('friends.accept', { name: person.nickname })} disabled={busy('accept', person.id)} onClick={() => act({ action: 'accept', id: person.id })}>
                  <Check />
                </button>
                <button className={iconButton} aria-label={text('friends.decline', { name: person.nickname })} disabled={busy('remove', person.id)} onClick={() => act({ action: 'remove', id: person.id })}>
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
  const text = useText();
  if (people.length === 0) return null;
  return (
    <section aria-label={text('friends.sentLabel')}>
      <Label count={people.length}>{text('friends.sent')}</Label>
      <ul>
        {people.map((person) => (
          <Row
            key={person.id}
            person={person}
            dim
            below={text('friends.requestSent')}
            actions={
              <button className={iconButton} aria-label={text('friends.cancelRequest', { name: person.nickname })} disabled={busy('remove', person.id)} onClick={() => act({ action: 'remove', id: person.id })}>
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
  const text = useText();
  const [showBlocked, setShowBlocked] = useState(false);
  if (people.length === 0) return null;
  return (
    <section aria-label={text('friends.blocked')}>
      <button
        className="flex w-full cursor-pointer items-center gap-1.5 pt-5 pb-1.5 ps-[22px] text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase hover:text-fg-3"
        aria-expanded={showBlocked || searching}
        onClick={() => setShowBlocked((previous) => !previous)}
      >
        {text('friends.blocked')} <span className="tabular-nums tracking-normal">{people.length}</span>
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
                  {text('friends.unblock')}
                </button>
              }
            />
          ))}
        </ul>
      )}
    </section>
  );
}
