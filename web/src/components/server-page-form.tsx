// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ImagePlus, Plus, Trash2, X } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import { toast } from 'sonner';
import { Button } from './ui/button';
import { Field, Input, Textarea } from './ui/input';
import { ServerIcon } from './ui/picture';
import { ApiError, api, upload } from '@/lib/api';
import { keys } from '@/lib/queries';
import { countriesByName, flagUrl } from '@/lib/regions';
import type { Detail, Server } from '@/lib/types';

/** What players see on the server's page, besides its name and pictures. */
export interface PageFields {
  description: string;
  /** As typed: comma-separated. */
  tags: string;
  region: string;
  details: Detail[];
}

export const MAX_DETAILS = 12;

export function pageFields(s: Server): PageFields {
  return { description: s.description, tags: s.tags.join(', '), region: s.region, details: s.details };
}

export function parseTags(text: string): string[] {
  return [...new Set(text.split(/[,\s]+/).map((t) => t.trim().toLowerCase()).filter(Boolean))];
}

/** The fields as the API takes them. */
export function pagePatch(f: PageFields) {
  return {
    description: f.description.trim(),
    tags: parseTags(f.tags),
    region: f.region,
    details: f.details.map((d) => ({ label: d.label.trim(), value: d.value.trim() })).filter((d) => d.label || d.value),
  };
}

export function samePage(a: PageFields, b: PageFields) {
  return JSON.stringify(pagePatch(a)) === JSON.stringify(pagePatch(b));
}

export function pageError(f: PageFields): string | null {
  const tags = parseTags(f.tags);
  if (tags.length > 8) return 'At most 8 tags.';
  if (tags.some((t) => !/^[a-z0-9-]{1,24}$/.test(t))) return 'Tags use letters, digits and dashes.';
  if (pagePatch(f).details.some((d) => !d.label || !d.value)) return 'Each detail needs a label and a value.';
  return null;
}

export function PageForm({ value, onChange }: { value: PageFields; onChange: (v: PageFields) => void }) {
  const countries = useMemo(countriesByName, []);
  const tags = parseTags(value.tags);
  const tagError = tags.length > 8 ? 'At most 8 tags.' : tags.some((t) => !/^[a-z0-9-]{1,24}$/.test(t)) ? 'Tags use letters, digits and dashes.' : null;
  const flag = value.region ? flagUrl(value.region) : null;
  const setDetail = (i: number, d: Partial<Detail>) => onChange({ ...value, details: value.details.map((x, j) => (j === i ? { ...x, ...d } : x)) });
  return (
    <div className="flex flex-col gap-4">
      <Field label="Description" aside={<span className="tabular-nums text-caption text-fg-4">{value.description.length}/500</span>}>
        {(p) => <Textarea {...p} value={value.description} maxLength={500} placeholder="What players do on your server." onChange={(e) => onChange({ ...value, description: e.target.value })} />}
      </Field>
      <Field label="Tags" hint="Separated by commas, up to 8: freeroam, racing, roleplay." error={tagError}>
        {(p) => <Input {...p} value={value.tags} onChange={(e) => onChange({ ...value, tags: e.target.value })} spellCheck={false} />}
      </Field>
      <Field label="Country" hint="Where the server runs. Players see its name and flag.">
        {(p) => (
          <div className="relative">
            {flag && (
              <img src={flag} alt="" width={16} height={11} className="pointer-events-none absolute top-1/2 left-3 h-[11px] w-4 -translate-y-1/2 rounded-[2px] object-cover outline -outline-offset-1 outline-white/12" />
            )}
            <select
              {...p}
              value={value.region}
              onChange={(e) => onChange({ ...value, region: e.target.value })}
              className={`h-9 w-full appearance-none rounded-md pointer-coarse:h-11 border border-line bg-fill-1 pr-3 text-body text-fg transition-colors duration-150 hover:border-line-2 focus-visible:border-accent/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/25 ${flag ? 'pl-9' : 'pl-3'}`}
            >
              <option value="">Not shown</option>
              {countries.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.name}
                </option>
              ))}
            </select>
          </div>
        )}
      </Field>
      <div className="flex flex-col gap-1.5">
        <div className="flex items-baseline justify-between gap-2">
          <span className="text-secondary font-medium text-fg-2">Details</span>
          <span className="tabular-nums text-caption text-fg-4">
            {value.details.length}/{MAX_DETAILS}
          </span>
        </div>
        <p className="text-caption text-fg-3">Shown on the page as label and value, such as Discord and its invite. A web address shows as a link.</p>
        {value.details.map((d, i) => (
          <div key={i} className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)_auto] items-center gap-2 sm:grid-cols-[9rem_minmax(0,1fr)_auto]">
            <Input aria-label={`Detail ${i + 1} label`} placeholder="Discord" value={d.label} maxLength={32} onChange={(e) => setDetail(i, { label: e.target.value })} />
            <Input aria-label={`Detail ${i + 1} value`} placeholder="https://discord.gg/…" value={d.value} maxLength={200} onChange={(e) => setDetail(i, { value: e.target.value })} />
            <Button variant="ghost" size="icon" aria-label={`Remove detail ${i + 1}`} onClick={() => onChange({ ...value, details: value.details.filter((_, j) => j !== i) })}>
              <X />
            </Button>
          </div>
        ))}
        {value.details.length < MAX_DETAILS && (
          <Button variant="ghost" size="sm" className="self-start" onClick={() => onChange({ ...value, details: [...value.details, { label: '', value: '' }] })}>
            <Plus /> Add a detail
          </Button>
        )}
      </div>
    </div>
  );
}

const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
const PICTURE_MAX = 4 * 1024 * 1024;

/** The server's logo and banner, each uploaded or removed on its own. */
export function PagePictures({ server }: { server: Server }) {
  return (
    <div className="flex flex-col gap-5">
      <PictureRow server={server} kind="icon" label="Logo" hint="Square, beside the name in the server list. Shown at 192 × 192." />
      <PictureRow server={server} kind="banner" label="Banner" hint="5:1, across the top of the page. Shown at 1500 × 300." />
      <p className="text-caption text-fg-3">PNG, JPEG, WebP or GIF, up to 4 MB. Each is cropped from its centre and drawn again; nothing else of the file is kept.</p>
    </div>
  );
}

function PictureRow({ server, kind, label, hint }: { server: Server; kind: 'icon' | 'banner'; label: string; hint: string }) {
  const queryClient = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const url = kind === 'icon' ? server.icon_url : server.banner_url;
  const saved = (s: Server, message: string) => {
    queryClient.setQueryData(keys.server(s.id), s);
    queryClient.invalidateQueries({ queryKey: keys.servers });
    toast.success(message);
  };
  const change = useMutation({
    mutationFn: (file: File) => upload<Server>(`/servers/${server.id}/pictures/${kind}`, file, setProgress),
    onSuccess: (s) => saved(s, `${label} saved.`),
    onError: (e) => toast.error(e instanceof ApiError ? e.message : `The ${label.toLowerCase()} could not be saved.`),
    onSettled: () => setProgress(null),
  });
  const remove = useMutation({
    mutationFn: () => api.delete<Server>(`/servers/${server.id}/pictures/${kind}`),
    onSuccess: (s) => saved(s, `${label} removed.`),
  });
  const choose = (file: File | undefined) => {
    if (!file) return;
    if (!PICTURE_TYPES.includes(file.type)) return toast.error('Choose a PNG, JPEG, WebP or GIF picture.');
    if (file.size > PICTURE_MAX) return toast.error('That picture is over 4 MB. Choose a smaller one.');
    change.mutate(file);
  };
  return (
    <div className="flex flex-col gap-2">
      <div>
        <p className="text-secondary font-medium text-fg-2">{label}</p>
        <p className="text-caption text-fg-3">{hint}</p>
      </div>
      {kind === 'icon' ? (
        <ServerIcon name={server.name} url={url} size="xl" />
      ) : (
        <div className="aspect-[5/1] w-full overflow-hidden rounded-lg bg-fill-2 outline -outline-offset-1 outline-white/8">
          {url ? <img src={url} alt="" className="size-full object-cover" draggable={false} /> : <div className="grid size-full place-items-center text-caption text-fg-4">No banner</div>}
        </div>
      )}
      <input
        ref={input}
        type="file"
        accept={PICTURE_TYPES.join(',')}
        className="hidden"
        onChange={(e) => {
          choose(e.target.files?.[0]);
          e.target.value = '';
        }}
      />
      <div className="flex gap-2">
        <Button size="sm" loading={change.isPending} disabled={remove.isPending} onClick={() => input.current?.click()}>
          <ImagePlus />
          {change.isPending && progress !== null && progress < 1 ? `Uploading ${Math.round(progress * 100)}%` : url ? 'Change' : 'Upload'}
        </Button>
        {url && (
          <Button size="sm" variant="ghost" loading={remove.isPending} disabled={change.isPending} onClick={() => remove.mutate()}>
            <Trash2 /> Remove
          </Button>
        )}
      </div>
    </div>
  );
}
