// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowLeft, Upload } from 'lucide-react';
import { useRef, useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { SkeletonRows } from '@/ui/skeleton';
import { toastError } from '@/lib/feedback';
import { useAnswer } from '../api';
import { usePanel } from '../context';
import { isGivenUp } from '../confirmation';
import { uploadTemplate } from '../download';
import { plural } from '../format';
import type { Template } from '../types';
import { Failed, Gate } from './gate';
import { TemplateView } from './template';

export function SetupPart() {
  return (
    <Gate right="setup">
      <Setup />
    </Gate>
  );
}

function Setup() {
  const [picked, setPicked] = useState<Template | null>(null);
  if (!picked) return <Pick onPick={setPicked} />;
  return (
    <>
      <Button variant="ghost" className="mb-4 -ml-3" onClick={() => setPicked(null)}>
        <ArrowLeft /> All templates
      </Button>
      <TemplateView template={picked} />
    </>
  );
}

function Pick({ onPick }: { onPick: (template: Template) => void }) {
  const { id } = usePanel();
  const answer = useAnswer<{ templates: Template[] }>(id, 'setup.look');
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  return (
    <>
      <p className="mb-5 max-w-[680px] text-body text-fg-3">
        A template writes your settings and permissions anew and adds its resources. Your license key, passwords, address and the resources you have stay as they are.
      </p>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {answer.data.templates.map((template) => (
          <button
            key={template.id}
            type="button"
            onClick={() => onPick(template)}
            className="pressable flex cursor-pointer flex-col items-start rounded-lg border border-line bg-fill-1 p-5 text-left hover:border-line-2 hover:bg-fill-2"
          >
            <span className="font-display text-lead font-semibold">{template.name}</span>
            <span className="mt-1 mb-4 text-secondary text-fg-3">{template.description}</span>
            <Badge className="mt-auto">{plural(template.files.length, 'file')}</Badge>
          </button>
        ))}
        <UploadCard onPick={onPick} />
      </div>
    </>
  );
}

/** Somebody else's template: it waits on the server until its files were looked at. */
function UploadCard({ onPick }: { onPick: (template: Template) => void }) {
  const { id } = usePanel();
  const input = useRef<HTMLInputElement>(null);
  const [done, setDone] = useState<number | null>(null);
  const send = async (file: File) => {
    setDone(0);
    try {
      onPick((await uploadTemplate<{ template: Template }>(id, file, setDone)).template);
    } catch (error) {
      if (!isGivenUp(error)) toastError(error, 'The template could not be sent. Try again.');
      setDone(null);
    }
  };
  return (
    <button
      type="button"
      disabled={done !== null}
      onClick={() => input.current?.click()}
      className="pressable flex cursor-pointer flex-col items-start rounded-lg border border-dashed border-line-2 p-5 text-left hover:bg-fill-1 disabled:cursor-default"
    >
      <span className="flex items-center gap-2 font-display text-lead font-semibold">
        <Upload className="size-4 text-fg-3" /> Your own
      </span>
      <span className="mt-1 text-secondary text-fg-3 tabular-nums">{done === null ? 'A .zip. You see every file before it is used.' : `Sending, ${Math.round(done * 100)} %`}</span>
      <input
        ref={input}
        type="file"
        accept=".zip"
        className="hidden"
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) void send(file);
        }}
      />
    </button>
  );
}
