// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { History, RotateCcw } from 'lucide-react';
import { useEffect, useState, type KeyboardEvent } from 'react';
import { Button } from '@/ui/button';
import { Menu, MenuItem, MenuLabel } from '@/ui/menu';
import { Skeleton } from '@/ui/skeleton';
import { bytes, dateTime } from '@/lib/format';
import { useDebounced } from '@/lib/use-debounced';
import { order, useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import { iso } from '../format';
import { Failed } from './gate';

/** The wait after the last key before the server is asked what is wrong with the text. */
const CHECK_WAIT_MS = 600;

interface Read {
  text: string;
  /** Tells the file as it was read from one changed since. */
  seen: string;
}

/** One file of the server, as text. It is saved only when the server takes it. */
export function FileEditor({ path, onDirty }: { path: string; onDirty: (isDirty: boolean) => void }) {
  const { id } = usePanel();
  const file = useAnswer<Read>(id, 'files.read', { path }, { once: true });
  const [reads, setReads] = useState(0);
  if (file.isPending) return <Skeleton className="h-96 w-full" />;
  if (file.isError) {
    return (
      <div className="p-4">
        <Failed error={file.error} />
      </div>
    );
  }
  const reload = async () => {
    await file.refetch();
    // The editor begins anew with what was read.
    setReads((count) => count + 1);
  };
  return <Editor key={reads} path={path} read={file.data} onDirty={onDirty} onReload={() => void reload()} />;
}

function Editor({ path, read, onDirty, onReload }: { path: string; read: Read; onDirty: (isDirty: boolean) => void; onReload: () => void }) {
  const { id } = usePanel();
  const [text, setText] = useState(read.text);
  // What the server has: what was read, then what was saved here.
  const [kept, setKept] = useState(read);
  const isDirty = text !== kept.text;
  const isToml = path.endsWith('.toml');
  const checkedText = useDebounced(text, CHECK_WAIT_MS);
  const check = useAnswer<{ problems: string[] }>(id, 'files.check', { path, text: checkedText }, { enabled: isToml && isDirty && checkedText !== kept.text });
  const problems = isDirty ? (check.data?.problems ?? []) : [];
  const save = useOrder<{ seen: string }>(id, 'files.write', { done: isToml ? 'Saved. Most settings count from the next restart.' : 'Saved.', changes: ['files.history', 'files.list'] });
  const submit = () => {
    if (isDirty && !save.isPending) save.mutate({ path, text, seen: kept.seen }, { onSuccess: ({ seen }) => setKept({ text, seen }) });
  };

  useEffect(() => {
    onDirty(isDirty);
    if (!isDirty) return;
    const warn = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [isDirty, onDirty]);

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key.toLowerCase() !== 's' || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    submit();
  };
  return (
    <div onKeyDown={onKeyDown}>
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-3">
        <h2 className="min-w-0 truncate font-mono text-secondary text-fg">{path}</h2>
        <div className="flex gap-2">
          <Before path={path} onPick={setText} />
          {isDirty && (
            <Button size="sm" variant="ghost" onClick={() => setText(kept.text)}>
              <RotateCcw /> Undo all
            </Button>
          )}
          <Button size="sm" variant="primary" disabled={!isDirty} loading={save.isPending} onClick={submit}>
            Save
          </Button>
        </div>
      </div>
      <textarea
        aria-label={path}
        spellCheck={false}
        autoCapitalize="off"
        wrap="off"
        value={text}
        onChange={(e) => setText(e.target.value)}
        className="block h-[min(60dvh,620px)] w-full resize-none bg-sidebar px-4 py-3 font-mono text-secondary leading-5 text-fg focus-visible:-outline-offset-2"
      />
      {!!problems.length && (
        <ul role="status" className="max-h-40 overflow-y-auto border-t border-line bg-bad/8 px-4 py-3 font-mono text-secondary text-bad">
          {problems.map((problem) => (
            <li key={problem} className="break-words">
              {problem}
            </li>
          ))}
        </ul>
      )}
      {save.isError && 'code' in save.error && save.error.code === 'changed' && (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line bg-warn/8 px-4 py-3 text-secondary text-warn">
          Someone changed this file meanwhile. Copy what you need of yours, then read it again.
          <Button size="sm" onClick={onReload}>
            Read it again
          </Button>
        </div>
      )}
    </div>
  );
}

/** The versions kept of the file; one picked is put in the editor, and counts once it is saved. */
function Before({ path, onPick }: { path: string; onPick: (text: string) => void }) {
  const { id } = usePanel();
  const { data } = useAnswer<{ versions: { at: number; bytes: number }[] }>(id, 'files.history', { path });
  if (!data?.versions.length) return null;
  const pick = async (at: number) => onPick((await order<{ text: string }>(id, 'files.old', { path, at })).text);
  return (
    <Menu
      trigger={
        <Button size="sm" variant="ghost">
          <History /> Before
        </Button>
      }
    >
      <MenuLabel>Put a version before in the editor</MenuLabel>
      {data.versions.map((version) => (
        <MenuItem key={version.at} onClick={() => void pick(version.at)}>
          <span className="flex-1">{dateTime(iso(version.at))}</span>
          <span className="text-caption text-fg-3">{bytes(version.bytes)}</span>
        </MenuItem>
      ))}
    </Menu>
  );
}
