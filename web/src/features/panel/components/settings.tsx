// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { FileCode2, FileCog, KeyRound, Search } from 'lucide-react';
import { useState } from 'react';
import { Card } from '@/ui/card';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { useAnswer } from '../api';
import { usePanel } from '../context';
import type { ListedFile } from '../types';
import { FileEditor } from './file-editor';
import { Failed, Gate } from './gate';
import { Secrets } from './secrets';

/** The list's entry that is no file. */
const SECRETS = 'secrets.toml';
const FIRST = 'server.toml';
/** The most of the resources' files listed at once: a search finds the others. */
const MOST_SHOWN = 100;

export function SettingsPart() {
  return (
    <Gate right="settings">
      <Files />
    </Gate>
  );
}

function Files() {
  const { id } = usePanel();
  const answer = useAnswer<{ files: ListedFile[] }>(id, 'files.list');
  const [open, setOpen] = useState(FIRST);
  const [text, setText] = useState('');
  const [isDirty, setDirty] = useState(false);
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const own = answer.data.files.filter((file) => !file.path.includes('/'));
  const wanted = text.trim().toLowerCase();
  const found = answer.data.files.filter((file) => file.path.includes('/') && file.path.toLowerCase().includes(wanted));
  const choose = (path: string) => {
    if (path === open) return;
    if (isDirty && !window.confirm('Leave this file without saving your changes?')) return;
    setDirty(false);
    setOpen(path);
  };
  const item = (path: string, shown: string, icon: typeof FileCog) => <FileItem key={path} label={shown} title={path} icon={icon} isOpen={path === open} onOpen={() => choose(path)} />;
  return (
    <div className="grid grid-cols-1 gap-6 md:grid-cols-[15rem_minmax(0,1fr)]">
      <nav aria-label="Files" className="flex min-w-0 flex-col gap-4">
        <div className="flex flex-col gap-0.5">
          {own.map((file) => item(file.path, file.path, FileCog))}
          {item(SECRETS, 'Passwords and keys', KeyRound)}
        </div>
        <div>
          <label className="relative mb-2 block">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-3.5 -translate-y-1/2 text-fg-4" />
            <Input type="search" aria-label="Search the resources' files" placeholder="Resources’ files" className="pl-8" value={text} onChange={(e) => setText(e.target.value)} />
          </label>
          <div className="flex max-h-48 flex-col gap-0.5 overflow-y-auto md:max-h-[50dvh]">
            {found.slice(0, MOST_SHOWN).map((file) => item(file.path, file.path.replace(/^resources\//, ''), FileCode2))}
            {!found.length && <p className="px-2 text-secondary text-fg-3">None found.</p>}
            {found.length > MOST_SHOWN && <p className="px-2 pt-1 text-caption text-fg-4">{found.length - MOST_SHOWN} more: search for one.</p>}
          </div>
        </div>
      </nav>
      <Card className="min-w-0 overflow-hidden">{open === SECRETS ? <Secrets /> : <FileEditor key={open} path={open} onDirty={setDirty} />}</Card>
    </div>
  );
}

function FileItem({ label, title, icon: Icon, isOpen, onOpen }: { label: string; title: string; icon: typeof FileCog; isOpen: boolean; onOpen: () => void }) {
  return (
    <button
      type="button"
      title={title}
      aria-current={isOpen ? 'true' : undefined}
      onClick={onOpen}
      className={classNames(
        'flex h-8 w-full shrink-0 cursor-pointer items-center gap-2 rounded-md px-2 text-left text-secondary transition-colors duration-150 focus-visible:-outline-offset-2 pointer-coarse:h-11',
        isOpen ? 'bg-fill-3 text-fg' : 'text-fg-2 hover:bg-fill-2',
      )}
    >
      <Icon className="size-3.5 shrink-0 text-fg-3" />
      {/* A long path keeps its end, which tells files apart. */}
      <span className="truncate" dir="rtl">
        <bdi>{label}</bdi>
      </span>
    </button>
  );
}
