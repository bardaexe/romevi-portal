// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronRight, Search } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { useSearchParams } from 'react-router';
import { Button } from '@/ui/button';
import { Input } from '@/ui/input';
import { classNames } from '@/lib/class-names';
import { order, useAnswer } from '../api';
import { usePanel } from '../context';
import type { Line } from '../types';
import { useConsole, type Shown } from '../use-console';
import { Choose, Segments } from './controls';
import { Failed, Gate } from './gate';

/** This close to the end, in pixels, the page follows new lines. */
const AT_THE_END = 24;
/** The commands kept to go back through. */
const MOST_COMMANDS = 50;
/** `14:02:40`, the end of a line's day and time. */
const TIME_LENGTH = 8;

export function ConsolePart() {
  const [query] = useSearchParams();
  const [view, setView] = useState<'live' | 'search'>(query.get('view') === 'search' ? 'search' : 'live');
  return (
    <Gate right="console">
      <div className="mb-4">
        <Segments
          label="The log"
          value={view}
          options={[
            ['live', 'Live'],
            ['search', 'Search'],
          ]}
          onChange={setView}
        />
      </div>
      {view === 'live' ? <Live /> : <SearchLog />}
    </Gate>
  );
}

const LEVEL: Record<string, string> = { error: 'text-bad', warn: 'text-warn', debug: 'text-fg-4', trace: 'text-fg-4' };

/** One line, with its time, or with its day too (`dated`). */
function LogLine({ line, dated }: { line: Line; dated?: boolean }) {
  return (
    <div className="flex gap-3 px-4 py-px hover:bg-fill-1">
      <time className="shrink-0 text-fg-4 tabular-nums" title={line.at}>
        {dated ? line.at.slice(5) : line.at.slice(-TIME_LENGTH)}
      </time>
      <span className="hidden w-20 shrink-0 truncate text-fg-3 sm:block">{line.topic}</span>
      <span className={classNames('min-w-0 break-words whitespace-pre-wrap', LEVEL[line.level] ?? 'text-fg-2')}>{line.message}</span>
    </div>
  );
}

function Live() {
  const { id, server, keeper } = usePanel();
  const { lines, add } = useConsole(id, !!(server ?? keeper));
  const canRun = !!server?.state?.has.includes('console');
  return (
    <div className="overflow-hidden rounded-lg border border-line bg-sidebar">
      <Lines lines={lines} />
      {canRun ? (
        <Prompt onAnswer={add} />
      ) : (
        <p className="border-t border-line px-4 py-3 text-secondary text-fg-3">
          {server ? 'Commands from here come with a newer server build.' : 'The server is down: this is what it wrote last.'}
        </p>
      )}
    </div>
  );
}

function Lines({ lines }: { lines: Shown[] }) {
  const box = useRef<HTMLDivElement>(null);
  const [isFollowing, setFollowing] = useState(true);
  useLayoutEffect(() => {
    if (isFollowing && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [lines, isFollowing]);
  return (
    <div className="relative">
      <div
        ref={box}
        role="log"
        aria-label="The server's log"
        tabIndex={0}
        onScroll={(e) => {
          const { scrollHeight, scrollTop, clientHeight } = e.currentTarget;
          setFollowing(scrollHeight - scrollTop - clientHeight < AT_THE_END);
        }}
        className="h-[min(60dvh,560px)] overflow-y-auto overscroll-contain py-3 font-mono text-secondary leading-5 focus-visible:-outline-offset-2"
      >
        {lines.map((line) => (
          <LogLine key={line.key} line={line} />
        ))}
        {!lines.length && <p className="px-4 text-fg-4">Waiting for the first line…</p>}
      </div>
      {!isFollowing && (
        <Button size="sm" className="absolute right-4 bottom-3 bg-raised" onClick={() => setFollowing(true)}>
          Newest lines
        </Button>
      )}
    </div>
  );
}

const now = () => new Date().toTimeString().slice(0, TIME_LENGTH);

function Prompt({ onAnswer }: { onAnswer: (lines: Line[]) => void }) {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const [isRunning, setRunning] = useState(false);
  const before = useRef<string[]>([]);
  const at = useRef(0);

  const run = async () => {
    const line = text.trim();
    if (!line) return;
    before.current = [...before.current.filter((one) => one !== line), line].slice(-MOST_COMMANDS);
    at.current = before.current.length;
    setText('');
    setRunning(true);
    const said = (level: string, message: string): Line => ({ at: now(), level, topic: 'you', message });
    onAnswer([said('info', `› ${line}`)]);
    try {
      const answer = await order<{ ok: boolean; lines: string[] }>(id, 'console.run', { line });
      onAnswer(answer.lines.map((message) => said(answer.ok ? 'info' : 'error', message)));
    } catch (error) {
      onAnswer([said('error', error instanceof Error ? error.message : 'That did not work.')]);
    }
    setRunning(false);
  };
  /** Up and down go through the commands before, as on the server's own console. */
  const go = (step: number) => {
    const place = Math.min(Math.max(at.current + step, 0), before.current.length);
    at.current = place;
    setText(before.current[place] ?? '');
  };
  return (
    <form
      className="flex items-center gap-2 border-t border-line px-4 focus-within:bg-fill-1"
      onSubmit={(e) => {
        e.preventDefault();
        void run();
      }}
    >
      <ChevronRight className="size-4 shrink-0 text-accent-fg" />
      <input
        aria-label="A command"
        placeholder="A command, such as status"
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        value={text}
        readOnly={isRunning}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
          e.preventDefault();
          go(e.key === 'ArrowUp' ? -1 : 1);
        }}
        className="h-11 min-w-0 flex-1 bg-transparent font-mono text-secondary text-fg placeholder:text-fg-4 focus:outline-none"
      />
    </form>
  );
}

const LEVELS: [string, string][] = [
  ['', 'Every line'],
  ['warn', 'Warnings and errors'],
  ['error', 'Errors'],
];

function SearchLog() {
  const { id } = usePanel();
  const [text, setText] = useState('');
  const [level, setLevel] = useState('warn');
  const [day, setDay] = useState('');
  const [asked, setAsked] = useState({ text: '', level: 'warn', day: '' });
  const answer = useAnswer<{ lines: Line[]; more: boolean; days: string[] }>(id, 'console.search', asked);
  return (
    <>
      <form
        className="mb-4 flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          setAsked({ text: text.trim(), level, day });
        }}
      >
        <Input type="search" aria-label="Text to look for" placeholder="Text to look for" className="flex-1 basis-52" value={text} onChange={(e) => setText(e.target.value)} />
        <Choose label="Which lines" value={level} options={LEVELS} onChange={setLevel} />
        <Choose label="Which day" value={day} options={[['', 'Every day'], ...(answer.data?.days ?? []).map((one): [string, string] => [one, one])]} onChange={setDay} />
        <Button type="submit" loading={answer.isFetching}>
          <Search /> Search
        </Button>
      </form>
      {answer.isError && <Failed error={answer.error} />}
      {answer.data && (
        <div className="overflow-hidden rounded-lg border border-line bg-sidebar py-3 font-mono text-secondary leading-5">
          {answer.data.lines.map((line, i) => (
            <LogLine key={i} line={line} dated />
          ))}
          {!answer.data.lines.length && <p className="px-4 text-fg-3">Nothing found.</p>}
          {answer.data.more && <p className="px-4 pt-2 text-fg-4">There are more. Look for something narrower, or for one day.</p>}
        </div>
      )}
    </>
  );
}
