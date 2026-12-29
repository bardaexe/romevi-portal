// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Search, Users } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { Badge, LiveDot } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { ago } from '@/lib/format';
import { useDebounced } from '@/lib/use-debounced';
import { useAnswer } from '../api';
import { usePanel } from '../context';
import { iso, lasted, plural } from '../format';
import type { Known, Playing } from '../types';
import { Segments } from './controls';
import { Failed, Gate } from './gate';
import { PlayerDialog, type Picked } from './player';

/** How often who plays is asked again while shown. */
const PLAYING_REFRESH_MS = 5_000;
const SEARCH_WAIT_MS = 250;
/** Players in one answer: the server's page. */
const PAGE = 50;

export function PlayersPart() {
  const [view, setView] = useState<'now' | 'all'>('now');
  const [picked, setPicked] = useState<Picked | null>(null);
  return (
    <Gate right="players" running>
      <div className="mb-4">
        <Segments
          label="Which players"
          value={view}
          options={[
            ['now', 'Playing now'],
            ['all', 'Everyone so far'],
          ]}
          onChange={setView}
        />
      </div>
      {view === 'now' ? <PlayingNow onPick={setPicked} /> : <Everyone onPick={setPicked} />}
      {picked && <PlayerDialog picked={picked} onClose={() => setPicked(null)} />}
    </Gate>
  );
}

/** One player in a list: opens what is known of them. */
function PlayerRow({ live, name, tags, detail, aside, onOpen }: { live: boolean; name: string; tags?: ReactNode; detail: string; aside?: string; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} className="flex w-full cursor-pointer items-center gap-4 px-5 py-3 text-left transition-colors duration-150 hover:bg-fill-1 focus-visible:-outline-offset-2">
      <LiveDot live={live} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span className="truncate font-medium">{name}</span>
          {tags}
        </span>
        <span className="mt-0.5 block truncate text-secondary text-fg-3">{detail}</span>
      </span>
      {aside && <span className="hidden shrink-0 text-secondary text-fg-3 tabular-nums sm:block">{aside}</span>}
    </button>
  );
}

function PlayingNow({ onPick }: { onPick: (picked: Picked) => void }) {
  const { id } = usePanel();
  const answer = useAnswer<{ players: Playing[] }>(id, 'players.list', {}, { every: PLAYING_REFRESH_MS });
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const { players } = answer.data;
  if (!players.length) {
    return (
      <Card>
        <Empty icon={Users} title="Nobody plays now" />
      </Card>
    );
  }
  return (
    <Card className="divide-y divide-line overflow-hidden">
      {players.map((player) => {
        const name = player.name ?? `Player ${player.id}`;
        return (
          <PlayerRow
            key={player.id}
            live={!player.reconnecting}
            name={name}
            tags={
              <>
                {player.admin && <Badge tone="accent">Admin</Badge>}
                {player.loading && <Badge>Loading</Badge>}
                {player.reconnecting && <Badge tone="warn">Reconnecting</Badge>}
              </>
            }
            detail={`Player ${player.id}${player.account ? '' : ' · no account'}`}
            aside={lasted(player.seconds)}
            onOpen={() => onPick({ player: player.reconnecting ? null : player.id, profile: player.profile, name })}
          />
        );
      })}
    </Card>
  );
}

function Everyone({ onPick }: { onPick: (picked: Picked) => void }) {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const [skip, setSkip] = useState(0);
  const answer = useAnswer<{ players: Known[]; total: number }>(id, 'players.known', { text: useDebounced(text.trim(), SEARCH_WAIT_MS), skip });
  return (
    <>
      <label className="relative mb-4 block max-w-sm">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
        <Input
          type="search"
          aria-label="Search players"
          placeholder="A name, or a number of this server"
          className="pl-9"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setSkip(0);
          }}
        />
      </label>
      {answer.isPending && <SkeletonRows />}
      {answer.isError && <Failed error={answer.error} />}
      {answer.data && !answer.data.players.length && (
        <Card>
          <Empty icon={Users} title={text ? 'Nobody by that name' : 'Nobody has played here yet'} />
        </Card>
      )}
      {!!answer.data?.players.length && (
        <>
          <Card className="divide-y divide-line overflow-hidden">
            {answer.data.players.map((player) => (
              <PlayerRow
                key={player.profile}
                live={player.playing}
                name={player.name}
                tags={player.banned && <Badge tone="danger">Banned</Badge>}
                detail={`First seen ${ago(iso(player.first_seen))}`}
                aside={player.playing ? 'Playing' : ago(iso(player.last_seen))}
                onOpen={() => onPick({ player: null, profile: player.profile, name: player.name })}
              />
            ))}
          </Card>
          <div className="mt-4 flex items-center justify-between gap-4 text-secondary text-fg-3">
            <span className="tabular-nums">{plural(answer.data.total, 'player')}</span>
            {answer.data.total > PAGE && (
              <div className="flex gap-2">
                <Button size="sm" disabled={skip === 0} onClick={() => setSkip(skip - PAGE)}>
                  Newer
                </Button>
                <Button size="sm" disabled={skip + PAGE >= answer.data.total} onClick={() => setSkip(skip + PAGE)}>
                  Older
                </Button>
              </div>
            )}
          </div>
        </>
      )}
    </>
  );
}
