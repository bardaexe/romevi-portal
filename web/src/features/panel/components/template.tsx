// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { FileCode2, FileText, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Field, Input } from '@/ui/input';
import { Skeleton } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import type { Template } from '../types';
import { Failed } from './gate';

const NAME_MAX = 64;
const DEFAULT_SLOTS = 32;
/** The most slots a server has. */
const SLOTS_MAX = 2048;

/** A template before it is used: every file it brings, and what the server is to be called. */
export function TemplateView({ template }: { template: Template }) {
  const code = template.files.filter((file) => file.code).length;
  return (
    <div className="grid grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1fr)_20rem]">
      <Card className="min-w-0 overflow-hidden">
        <CardHeader title={template.name} description={`${template.description} By ${template.author}.`} action={!template.built_in && <Badge tone="warn">Not from ROME VI</Badge>} />
        {!template.built_in && !!code && (
          <p className="flex gap-2.5 border-b border-line bg-warn/8 px-5 py-3 text-secondary text-warn">
            <TriangleAlert className="mt-0.5 size-4 shrink-0" />
            Its scripts will run on your server and can do there whatever the server can. Read them, or use it only from someone you trust.
          </p>
        )}
        <TemplateFiles template={template} />
      </Card>
      <UseTemplate template={template} />
    </div>
  );
}

function TemplateFiles({ template }: { template: Template }) {
  const { id } = usePanel();
  const [path, setPath] = useState(() => (template.files.find((file) => file.code) ?? template.files[0])?.path ?? '');
  const file = useAnswer<{ text: string | null }>(id, 'setup.file', { template: template.id, path }, { enabled: path !== '' });
  return (
    <div className="grid grid-cols-1 md:grid-cols-[14rem_minmax(0,1fr)]">
      <ul className="max-h-48 overflow-y-auto border-line p-2 max-md:border-b md:max-h-[60dvh] md:border-r">
        {template.files.map((one) => {
          const Icon = one.code ? FileCode2 : FileText;
          return (
            <li key={one.path}>
              <button
                type="button"
                title={one.path}
                aria-current={one.path === path ? 'true' : undefined}
                onClick={() => setPath(one.path)}
                className={classNames(
                  'flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left text-secondary focus-visible:-outline-offset-2 pointer-coarse:h-11',
                  one.path === path ? 'bg-fill-3 text-fg' : 'text-fg-2 hover:bg-fill-2',
                )}
              >
                <Icon className={classNames('size-3.5 shrink-0', one.code ? 'text-warn' : 'text-fg-4')} />
                <span className="sr-only">{one.code ? 'Code:' : ''}</span>
                <span className="truncate" dir="rtl">
                  <bdi>{one.path}</bdi>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
      <div className="min-w-0 bg-sidebar">
        {file.isPending && <Skeleton className="h-60" />}
        {file.isError && <Failed error={file.error} />}
        {file.data && <pre className="max-h-[60dvh] overflow-auto px-4 py-3 font-mono text-secondary leading-5 text-fg-2">{file.data.text ?? 'This file is no text, or too long to show.'}</pre>}
      </div>
    </div>
  );
}

function UseTemplate({ template }: { template: Template }) {
  const { id, name: portalName, server } = usePanel();
  const [name, setName] = useState(server?.state?.name ?? portalName);
  const [slots, setSlots] = useState(String(server?.state?.max_players ?? DEFAULT_SLOTS));
  const apply = useOrder<{ stay: string[] }>(id, 'setup.apply', { changes: ['files.list', 'files.read', 'resources.list'] });
  const restart = useOrder(id, server ? 'power.restart' : 'power.start', { done: 'The server is starting anew.' });
  const count = Number(slots);
  const isSound = !!name.trim() && Number.isInteger(count) && count >= 1 && count <= SLOTS_MAX;
  if (apply.data) {
    return (
      <Card className="self-start">
        <CardHeader title="In place" description="It counts from the next start." />
        <CardBody className="flex flex-col gap-4 text-secondary text-fg-3">
          {!!apply.data.stay.length && <p>You had these resources already; yours stayed: {apply.data.stay.join(', ')}.</p>}
          <p>What your files held before is under Settings, in each file’s versions before.</p>
          <Button variant="primary" loading={restart.isPending} disabled={restart.isSuccess} onClick={() => restart.mutate({ seconds: 0 })}>
            {server ? 'Restart now' : 'Start the server'}
          </Button>
        </CardBody>
      </Card>
    );
  }
  return (
    <Card className="self-start">
      <CardHeader title="Use it" />
      <CardBody>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            apply.mutate({ template: template.id, checksum: template.checksum, name: name.trim(), max_players: count });
          }}
        >
          <Field label="Server name">{(props) => <Input {...props} value={name} maxLength={NAME_MAX} onChange={(e) => setName(e.target.value)} />}</Field>
          <Field label="Slots">{(props) => <Input {...props} type="number" min={1} max={SLOTS_MAX} value={slots} onChange={(e) => setSlots(e.target.value)} />}</Field>
          {!!template.missing.length && <p className="text-secondary text-warn">It needs resources you do not have: {template.missing.join(', ')}. Add them, or those parts will not start.</p>}
          {!!template.here.length && <p className="text-secondary text-fg-3">You have these already, and yours stay: {template.here.join(', ')}.</p>}
          <Button type="submit" variant="primary" disabled={!isSound} loading={apply.isPending}>
            Use this template
          </Button>
        </form>
      </CardBody>
    </Card>
  );
}
