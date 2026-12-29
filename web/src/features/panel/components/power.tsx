// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronDown, Play, RotateCw, Skull, Square } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/ui/button';
import { Confirm, Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { Menu, MenuItem, MenuSeparator } from '@/ui/menu';
import { useOrder } from '../api';
import { usePanel } from '../context';
import { Choose } from './controls';

/** How long players have before the server closes, in seconds. */
const WAITS: [string, string][] = [
  ['0', 'Now'],
  ['60', 'In 1 minute'],
  ['300', 'In 5 minutes'],
  ['900', 'In 15 minutes'],
  ['3600', 'In an hour'],
];
/** With players on, they get this long unless something else is picked. */
const WAIT_WITH_PLAYERS = '60';
/** The longest reason: the server's limit. */
const REASON_MAX = 200;

type Way = 'restart' | 'stop';

/** Start, or restart and stop, whichever fits the server's state now. */
export function PowerButtons() {
  const panel = usePanel();
  const [way, setWay] = useState<Way | null>(null);
  const [killing, setKilling] = useState(false);
  const start = useOrder(panel.id, 'power.start', { done: 'The server is starting.' });
  const kill = useOrder(panel.id, 'power.kill', { done: 'The server’s process was ended.' });
  if (!panel.server) {
    if (!panel.keeper) return null;
    const isStuck = panel.keeper.state?.phase === 'running';
    return isStuck ? (
      <Button variant="danger" loading={kill.isPending} onClick={() => kill.mutate({})}>
        <Skull /> End the process
      </Button>
    ) : (
      <Button variant="primary" loading={start.isPending} onClick={() => start.mutate({})}>
        <Play /> Start
      </Button>
    );
  }
  if (panel.server.state && !panel.server.state.kept) return null;
  return (
    <>
      <div className="flex gap-1">
        <Button onClick={() => setWay('restart')}>
          <RotateCw /> Restart
        </Button>
        <Menu
          trigger={
            <Button size="icon" aria-label="More ways to close the server">
              <ChevronDown />
            </Button>
          }
        >
          <MenuItem onClick={() => setWay('stop')}>
            <Square className="size-4" /> Stop
          </MenuItem>
          {panel.keeper && (
            <>
              <MenuSeparator />
              <MenuItem danger onClick={() => setKilling(true)}>
                <Skull className="size-4" /> End the process
              </MenuItem>
            </>
          )}
        </Menu>
      </div>
      {way && <CloseDialog way={way} players={panel.server.state?.players ?? 0} onClose={() => setWay(null)} />}
      <Confirm
        open={killing}
        onOpenChange={setKilling}
        title="End the server’s process?"
        description="Only for a server that hangs. It has no time to save: what happened in the last moments may be lost."
        confirmLabel="End the process"
        loading={kill.isPending}
        onConfirm={() => kill.mutate({}, { onSettled: () => setKilling(false) })}
      />
    </>
  );
}

interface CloseProps {
  way: Way;
  players: number;
  onClose: () => void;
  /** What is lost by it, said before everything else. */
  loss?: string;
}

/** Asks when the server closes, and why. */
export function CloseDialog({ way, players, onClose, loss }: CloseProps) {
  const { id } = usePanel();
  const [wait, setWait] = useState(players > 0 ? WAIT_WITH_PLAYERS : '0');
  const [reason, setReason] = useState('');
  const close = useOrder(id, `power.${way}`);
  const verb = way === 'restart' ? 'Restart' : 'Stop';
  return (
    <Dialog
      open
      onOpenChange={onClose}
      title={`${verb} the server?`}
      description={`${loss ? `${loss} ` : ''}${players > 0 ? `${players} playing now. They are told in the game, and again as it gets near.` : 'Nobody plays now.'}`}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant={way === 'stop' || loss ? 'danger-solid' : 'primary'} type="submit" form="close-server" loading={close.isPending}>
            {verb}
          </Button>
        </>
      }
    >
      <form
        id="close-server"
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          close.mutate({ seconds: Number(wait), reason: reason.trim() }, { onSuccess: onClose });
        }}
      >
        <Field label="When">{({ id: field }) => <Choose id={field} value={wait} options={WAITS} onChange={setWait} />}</Field>
        <Field label="Reason" hint="Players read it. You can leave it out.">
          {(props) => <Input {...props} value={reason} maxLength={REASON_MAX} onChange={(e) => setReason(e.target.value)} placeholder="A new garage is coming" />}
        </Field>
        {way === 'stop' && <p className="text-secondary text-fg-3">It stays down until you start it here or on its machine.</p>}
      </form>
    </Dialog>
  );
}
