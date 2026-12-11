import { useState } from 'react';
import { Field, Input, Textarea } from './ui/input';
import { Switch } from './ui/switch';

export interface ServerFields {
  name: string;
  description: string;
  tags: string;
  listed: boolean;
}

export function parseTags(text: string): string[] {
  return [...new Set(text.split(/[,\s]+/).map((t) => t.trim().toLowerCase()).filter(Boolean))];
}

export function useServerFields(initial?: Partial<ServerFields>) {
  return useState<ServerFields>({ name: '', description: '', tags: '', listed: true, ...initial });
}

export function ServerForm({ value, onChange }: { value: ServerFields; onChange: (v: ServerFields) => void }) {
  const tags = parseTags(value.tags);
  const tagError = tags.length > 8 ? 'At most 8 tags.' : tags.some((t) => !/^[a-z0-9-]{1,24}$/.test(t)) ? 'Tags use letters, digits and dashes.' : null;
  return (
    <div className="flex flex-col gap-4">
      <Field label="Name" hint="Shown in the server list.">
        {(p) => <Input {...p} value={value.name} maxLength={64} required onChange={(e) => onChange({ ...value, name: e.target.value })} />}
      </Field>
      <Field label="Description" aside={<span className="tabular-nums text-caption text-fg-4">{value.description.length}/500</span>}>
        {(p) => <Textarea {...p} value={value.description} maxLength={500} onChange={(e) => onChange({ ...value, description: e.target.value })} />}
      </Field>
      <Field label="Tags" hint="Separated by commas, up to 8: roleplay, racing, economy." error={tagError}>
        {(p) => <Input {...p} value={value.tags} onChange={(e) => onChange({ ...value, tags: e.target.value })} spellCheck={false} />}
      </Field>
      <label className="flex items-center justify-between gap-4 rounded-lg border border-line bg-page/40 px-3 py-2.5">
        <span>
          <span className="block text-body font-medium">Show in the server list</span>
          <span className="block text-caption text-fg-3">Players find it in the launcher while it is online.</span>
        </span>
        <Switch checked={value.listed} onCheckedChange={(listed) => onChange({ ...value, listed })} label="Show in the server list" />
      </label>
    </div>
  );
}
