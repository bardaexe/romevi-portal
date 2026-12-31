// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ListChecks, Search, UserPlus } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { Avatar } from '@/ui/avatar';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { Field, Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { Switch } from '@/ui/switch';
import { ago, date, dateTime } from '@/lib/format';
import { useDebounced } from '@/lib/use-debounced';
import { useSetWhitelist, useWhitelist } from '../api';
import { usePanel } from '../context';
import { plural } from '../format';
import type { Whitelist, Whitelisted } from '../types';
import { Failed } from './gate';
import { AddDialog, PlayerDialog, RemoveDialog } from './whitelist-dialogs';

const SEARCH_WAIT_MS = 250;
/** Players in one answer: the API's page. */
const PAGE = 50;
/** The API takes 256 bytes; most scripts fit in this many characters. */
const MESSAGE_MAX = 200;

/** Who may join while the whitelist is on. It is kept here, so it can be changed while the server is down. */
export function WhitelistPart() {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const [offset, setOffset] = useState(0);
  const [open, setOpen] = useState<'add' | { change: Whitelisted } | { remove: Whitelisted } | null>(null);
  const answer = useWhitelist(id, useDebounced(text.trim(), SEARCH_WAIT_MS), offset);
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError && !answer.data) return <Failed error={answer.error} />;
  const { players, total, locked, enabled } = answer.data;
  const add = (
    <Button variant="primary" disabled={locked} onClick={() => setOpen('add')}>
      <UserPlus /> Add players
    </Button>
  );
  const close = () => setOpen(null);
  return (
    <>
      <Settings whitelist={answer.data} />
      <div className="mt-6 mb-4 flex flex-wrap items-center justify-between gap-3">
        <label className="relative block w-full max-w-sm">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input
            type="search"
            aria-label="Search the whitelist"
            placeholder="A name, or a word of a note"
            className="pl-9"
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setOffset(0);
            }}
          />
        </label>
        {add}
      </div>
      {players.length ? (
        <Card className="divide-y divide-line overflow-hidden">
          {players.map((player) => (
            <PlayerRow key={player.id} player={player} locked={locked} onChange={() => setOpen({ change: player })} onRemove={() => setOpen({ remove: player })} />
          ))}
        </Card>
      ) : (
        <Card>
          <Empty icon={ListChecks} title={text ? 'Nobody like that' : 'Nobody is on it yet'}>
            {!text && 'You and the people of this panel always get in.'}
          </Empty>
        </Card>
      )}
      <Pages total={total} offset={offset} onGo={setOffset} />
      {open === 'add' && <AddDialog onClose={close} />}
      {open && open !== 'add' && 'change' in open && <PlayerDialog player={open.change} onClose={close} />}
      {open && open !== 'add' && 'remove' in open && <RemoveDialog player={open.remove} canKick={enabled} onClose={close} />}
    </>
  );
}

/** The switch, and what a refused player reads. */
function Settings({ whitelist }: { whitelist: Whitelist }) {
  const { id } = usePanel();
  const { enabled, locked, message } = whitelist;
  const [words, setWords] = useState(message);
  const set = useSetWhitelist(id);
  return (
    <Card className="flex flex-col gap-5 p-5">
      <div className="flex items-start justify-between gap-4">
        <div>
          <p className="font-medium">Only players on the list may join</p>
          <p className="mt-1 text-secondary text-fg-3">You and the people of this panel always get in. Whoever plays when you switch it on stays until they leave.</p>
        </div>
        <Switch label="Whitelist" checked={enabled} disabled={locked || set.isPending} onCheckedChange={(next) => set.mutate({ enabled: next })} />
      </div>
      <Standing whitelist={whitelist} />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          set.mutate({ message: words });
        }}
      >
        <Field label="What a refused player reads" hint="For example where to apply. Empty: that the server has a whitelist and they are not on it.">
          {(props) => (
            <div className="flex gap-2">
              <Input {...props} value={words} maxLength={MESSAGE_MAX} disabled={locked} onChange={(e) => setWords(e.target.value)} />
              <Button type="submit" className="h-9 shrink-0" disabled={locked || words.trim() === message} loading={set.isPending && set.variables.message !== undefined}>
                Save
              </Button>
            </div>
          )}
        </Field>
      </form>
    </Card>
  );
}

/** What keeps the list from counting on the server now; nothing when nothing does. */
function Standing({ whitelist: { locked, taken, known } }: { whitelist: Whitelist }) {
  const { server } = usePanel();
  const note = (text: ReactNode) => (
    <p role="status" className="rounded-lg border border-warn/20 bg-warn/8 px-4 py-3 text-body text-fg-2">
      {text}
    </p>
  );
  if (locked) return note('The server’s server.toml does not let the portal change its whitelist ([portal_control]). Its console does: whitelist.');
  if (taken) return null;
  if (server && !known) return note('The server has not taken the list. A build without whitelists lets everyone in until it has updated.');
  return note(server ? 'The server has not taken the last change yet.' : 'The server is not connected. It takes the last change when it is back.');
}

function PlayerRow({ player, locked, onChange, onRemove }: { player: Whitelisted; locked: boolean; onChange: () => void; onRemove: () => void }) {
  const by = player.by_console ? 'the server’s console' : (player.added_by ?? 'a deleted account');
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3">
      <Avatar name={player.nickname} url={player.avatar_url} />
      <div className="min-w-0 flex-1 basis-52">
        <p className="flex items-center gap-2">
          <span className="truncate font-medium">
            {player.nickname} <span className="font-normal text-fg-3">{player.username}</span>
          </span>
          {player.ends_at && <End at={player.ends_at} />}
        </p>
        {player.note && <p className="mt-0.5 break-words text-secondary text-fg-2">{player.note}</p>}
        <p className="mt-0.5 text-secondary text-fg-3">
          Added by {by}{' '}
          <time dateTime={player.added_at} title={dateTime(player.added_at)}>
            {ago(player.added_at)}
          </time>
        </p>
      </div>
      <div className="flex gap-1">
        <Button size="sm" disabled={locked} onClick={onChange}>
          Change
        </Button>
        <Button size="sm" variant="ghost" disabled={locked} onClick={onRemove}>
          Remove
        </Button>
      </div>
    </div>
  );
}

function End({ at }: { at: string }) {
  const isOver = Date.parse(at) <= Date.now();
  return (
    <span title={dateTime(at)}>
      <Badge tone={isOver ? 'danger' : 'neutral'}>{isOver ? 'Ended' : `Until ${date(at)}`}</Badge>
    </span>
  );
}

function Pages({ total, offset, onGo }: { total: number; offset: number; onGo: (offset: number) => void }) {
  return (
    <div className="mt-4 flex items-center justify-between gap-4 text-secondary text-fg-3">
      <span className="tabular-nums">{plural(total, 'player')}</span>
      {total > PAGE && (
        <div className="flex gap-2">
          <Button size="sm" disabled={offset === 0} onClick={() => onGo(offset - PAGE)}>
            Back
          </Button>
          <Button size="sm" disabled={offset + PAGE >= total} onClick={() => onGo(offset + PAGE)}>
            More
          </Button>
        </div>
      )}
    </div>
  );
}
