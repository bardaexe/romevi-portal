// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Confirm, Dialog } from '@/ui/dialog';
import { Field, Input, Textarea } from '@/ui/input';
import { Checkbox } from '@/ui/switch';
import { useAddToWhitelist, useChangeWhitelisted, useRemoveFromWhitelist, type AboutPlayer } from '../api';
import { usePanel } from '../context';
import { plural } from '../format';
import type { Whitelisted } from '../types';

/** The API's own bounds. */
const NAMES_MAX = 500;
const NOTE_MAX = 200;

/** The names of a pasted list: apart by spaces, commas, semicolons or lines, each once. */
export const names = (text: string) => [...new Set(text.split(/[\s,;]+/).filter(Boolean))];

/** A day as a date field has it, in this browser's time; empty for none. */
export function day(at: string | null): string {
  if (!at) return '';
  const end = new Date(at);
  return [end.getFullYear(), end.getMonth() + 1, end.getDate()].map((part) => String(part).padStart(2, '0')).join('-');
}

/** The end of that day. */
export const endOf = (picked: string) => (picked ? new Date(`${picked}T23:59:59`).toISOString() : null);

/** The note and the end, for one player or for all that are added together. */
function AboutFields({ note, end, onNote, onEnd }: { note: string; end: string; onNote: (note: string) => void; onEnd: (end: string) => void }) {
  return (
    <>
      <Field label="Note" hint="For the staff. The player never sees it.">
        {(props) => <Input {...props} value={note} maxLength={NOTE_MAX} onChange={(e) => onNote(e.target.value)} />}
      </Field>
      <Field label="Last day" hint="Empty: until you remove them.">
        {(props) => <Input {...props} type="date" min={day(new Date().toISOString())} value={end} onChange={(e) => onEnd(e.target.value)} />}
      </Field>
    </>
  );
}

export function AddDialog({ onClose }: { onClose: () => void }) {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const [note, setNote] = useState('');
  const [end, setEnd] = useState('');
  const [unknown, setUnknown] = useState<string[]>([]);
  const add = useAddToWhitelist(id);
  const listed = names(text);
  const submit = () =>
    add.mutate(
      { names: listed, note, ends_at: endOf(end) },
      {
        onSuccess: ({ added, already, unknown }) => {
          if (added || already) toast.success(`${plural(added, 'player')} added.${already ? ` ${already} on it already.` : ''}`);
          if (!unknown.length) return onClose();
          // What was not found stays, to be put right.
          setUnknown(unknown);
          setText(unknown.join('\n'));
        },
      },
    );
  return (
    <Dialog
      open
      onOpenChange={onClose}
      title="Add players"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" type="submit" form="whitelist-add" disabled={!listed.length || listed.length > NAMES_MAX} loading={add.isPending}>
            {listed.length > 1 ? `Add ${listed.length}` : 'Add'}
          </Button>
        </>
      }
    >
      <form
        id="whitelist-add"
        className="flex flex-col gap-5"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <Field
          label="Players"
          hint={`Their ROME VI usernames or account IDs: one, or a list of up to ${NAMES_MAX}.`}
          error={unknown.length ? `No account has ${unknown.length === 1 ? 'this name' : 'these names'}. The others were added.` : null}
        >
          {(props) => (
            <Textarea
              {...props}
              value={text}
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              onChange={(e) => {
                setText(e.target.value);
                setUnknown([]);
              }}
            />
          )}
        </Field>
        <AboutFields note={note} end={end} onNote={setNote} onEnd={setEnd} />
      </form>
    </Dialog>
  );
}

export function PlayerDialog({ player, onClose }: { player: Whitelisted; onClose: () => void }) {
  const { id } = usePanel();
  const [note, setNote] = useState(player.note);
  const [end, setEnd] = useState(day(player.ends_at));
  const change = useChangeWhitelisted(id);
  // An end from the console has an hour of its own: it stays unless another day is picked.
  const about: AboutPlayer = { note, ends_at: end === day(player.ends_at) ? player.ends_at : endOf(end) };
  return (
    <Dialog
      open
      onOpenChange={onClose}
      title={player.nickname}
      description={player.username}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" type="submit" form="whitelist-change" loading={change.isPending}>
            Save
          </Button>
        </>
      }
    >
      <form
        id="whitelist-change"
        className="flex flex-col gap-5"
        onSubmit={(e) => {
          e.preventDefault();
          change.mutate({ player: player.id, ...about }, { onSuccess: onClose });
        }}
      >
        <AboutFields note={note} end={end} onNote={setNote} onEnd={setEnd} />
      </form>
    </Dialog>
  );
}

/** `canKick`: the whitelist is on, so it keeps them out. */
export function RemoveDialog({ player, canKick, onClose }: { player: Whitelisted; canKick: boolean; onClose: () => void }) {
  const { id } = usePanel();
  const [kick, setKick] = useState(false);
  const remove = useRemoveFromWhitelist(id);
  const submit = () =>
    remove.mutate(
      { player: player.id, kick },
      {
        onSuccess: ({ kicked }) => {
          if (kick) toast.success(kicked ? `${player.nickname} was removed and kicked.` : `${player.nickname} was removed. The server kicked nobody: they do not play there now, or it is not connected.`);
          onClose();
        },
      },
    );
  return (
    <Confirm
      open
      onOpenChange={onClose}
      title={`Remove ${player.nickname}?`}
      description="They cannot join any more while the whitelist is on. If they play now, they stay until they leave."
      confirmLabel={kick ? 'Remove and kick' : 'Remove'}
      loading={remove.isPending}
      onConfirm={submit}
    >
      {canKick && (
        <div className="flex items-center gap-3">
          <Checkbox checked={kick} label="Kick them too" onCheckedChange={setKick} />
          <button type="button" tabIndex={-1} aria-hidden className="cursor-pointer text-left text-body" onClick={() => setKick(!kick)}>
            Kick them now if they play
          </button>
        </div>
      )}
    </Confirm>
  );
}
