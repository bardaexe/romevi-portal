// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Ban, LogOut, Megaphone, X } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/ui/button';
import { Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { Skeleton } from '@/ui/skeleton';
import { ago, dateTime } from '@/lib/format';
import { useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import { iso } from '../format';
import type { OnePlayer } from '../types';
import { Choose } from './controls';
import { Failed } from './gate';

/** Whom the dialog is about: a seat on the server now, an account it knows, or both. */
export interface Picked {
  player: number | null;
  profile: string | null;
  name: string;
}

const DAY = 86_400;
const LENGTHS: [string, string][] = [
  ['3600', 'An hour'],
  [String(DAY), 'A day'],
  [String(7 * DAY), 'A week'],
  [String(30 * DAY), 'A month'],
  ['', 'For ever'],
];
/** The server takes reasons of 256 bytes, and notes of 1000 characters. */
const REASON_MAX = 200;
const NOTE_MAX = 1000;

const DID: Record<string, string> = { warn: 'Warned', kick: 'Kicked', ban: 'Banned', unban: 'Unbanned' };

export function PlayerDialog({ picked, onClose }: { picked: Picked; onClose: () => void }) {
  return (
    <Dialog open onOpenChange={onClose} title={picked.name} description={picked.player === null ? undefined : `Player ${picked.player}, on the server now`}>
      <div className="flex flex-col gap-6 pb-5">
        {picked.profile ? <Account picked={picked} profile={picked.profile} onClose={onClose} /> : <Act picked={picked} onClose={onClose} />}
      </div>
    </Dialog>
  );
}

function Account({ picked, profile, onClose }: { picked: Picked; profile: string; onClose: () => void }) {
  const { id } = usePanel();
  const answer = useAnswer<OnePlayer>(id, 'players.one', { profile });
  const unban = useOrder(id, 'players.unban', { done: `${picked.name} may join again.`, changes: ['players.one', 'players.known'] });
  if (answer.isPending) return <Skeleton className="h-40 w-full" />;
  if (answer.isError) return <Failed error={answer.error} />;
  const { ban, first_seen, last_seen, actions } = answer.data;
  return (
    <>
      <p className="text-secondary text-fg-3">
        First seen {dateTime(iso(first_seen))} · {answer.data.playing ? 'playing now' : `last seen ${ago(iso(last_seen))}`}
      </p>
      {ban ? (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-bad/20 bg-bad/8 px-4 py-3">
          <div className="min-w-0 text-body">
            <p className="font-medium text-bad">{ban.until === null ? 'Banned for ever' : `Banned until ${dateTime(iso(ban.until))}`}</p>
            <p className="mt-0.5 break-words text-fg-2">{ban.reason}</p>
          </div>
          <Button size="sm" loading={unban.isPending} onClick={() => unban.mutate({ profile })}>
            Unban
          </Button>
        </div>
      ) : (
        <Act picked={picked} onClose={onClose} />
      )}
      <Notes profile={profile} notes={answer.data.notes} />
      {!!actions.length && (
        <section>
          <h3 className="mb-2 text-body font-semibold">Before</h3>
          <ul className="flex flex-col gap-2 text-secondary">
            {actions.map((done, i) => (
              <li key={i} className="text-fg-2">
                <span className="font-medium text-fg">{DID[done.action] ?? done.action}</span> by {done.by}, {ago(iso(done.at))}
                {done.reason && <span className="block break-words text-fg-3">{done.reason}</span>}
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** Warn, kick and ban, with one reason for whichever is pressed. */
function Act({ picked, onClose }: { picked: Picked; onClose: () => void }) {
  const { id } = usePanel();
  const { player, profile, name } = picked;
  const [reason, setReason] = useState('');
  const [length, setLength] = useState(String(DAY));
  const changes = ['players.list', 'players.one', 'players.known'] as const;
  const warn = useOrder(id, 'players.warn', { done: `${name} was warned.`, changes: [...changes] });
  const kick = useOrder(id, 'players.kick', { done: `${name} was kicked.`, changes: [...changes] });
  const ban = useOrder(id, 'players.ban', { done: `${name} was banned.`, changes: [...changes] });
  const isBusy = warn.isPending || kick.isPending || ban.isPending;
  const target = player === null ? { profile } : { player };
  const why = reason.trim();
  return (
    <section className="flex flex-col gap-4">
      <Field label="Reason" hint={player === null ? 'Shown when they try to join.' : 'They read it.'}>
        {(props) => <Input {...props} value={reason} maxLength={REASON_MAX} onChange={(e) => setReason(e.target.value)} />}
      </Field>
      <div className="flex flex-wrap gap-2">
        {player !== null && (
          <>
            <Button disabled={isBusy || !why} loading={warn.isPending} onClick={() => warn.mutate({ player, reason: why }, { onSuccess: () => setReason('') })}>
              <Megaphone /> Warn
            </Button>
            <Button disabled={isBusy} loading={kick.isPending} onClick={() => kick.mutate({ player, reason: why }, { onSuccess: onClose })}>
              <LogOut /> Kick
            </Button>
          </>
        )}
        <div className="flex gap-1">
          <Button
            variant="danger"
            disabled={isBusy || (player !== null && !profile)}
            loading={ban.isPending}
            onClick={() => ban.mutate({ ...target, reason: why, ...(length && { seconds: Number(length) }) }, { onSuccess: onClose })}
          >
            <Ban /> Ban
          </Button>
          <Choose label="How long the ban lasts" value={length} options={LENGTHS} onChange={setLength} />
        </div>
      </div>
    </section>
  );
}

function Notes({ profile, notes }: { profile: string; notes: OnePlayer['notes'] }) {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const add = useOrder(id, 'players.note', { changes: ['players.one'] });
  const forget = useOrder(id, 'players.forget_note', { changes: ['players.one'] });
  return (
    <section>
      <h3 className="mb-2 text-body font-semibold">Notes for your staff</h3>
      {!!notes.length && (
        <ul className="mb-3 flex flex-col gap-2">
          {notes.map((note) => (
            <li key={note.id} className="flex items-start gap-2 rounded-md bg-fill-1 px-3 py-2">
              <div className="min-w-0 flex-1">
                <p className="text-body break-words whitespace-pre-wrap">{note.text}</p>
                <p className="mt-0.5 text-caption text-fg-3">
                  {note.by}, {ago(iso(note.at))}
                </p>
              </div>
              <Button variant="ghost" size="icon-sm" aria-label="Delete the note" disabled={forget.isPending} onClick={() => forget.mutate({ profile, note: note.id })}>
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          add.mutate({ profile, text: text.trim() }, { onSuccess: () => setText('') });
        }}
      >
        <Input aria-label="A new note" placeholder="Players never see these" value={text} maxLength={NOTE_MAX} onChange={(e) => setText(e.target.value)} />
        <Button type="submit" disabled={!text.trim()} loading={add.isPending}>
          Add
        </Button>
      </form>
    </section>
  );
}
