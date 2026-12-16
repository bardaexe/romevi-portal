// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Field, Input } from '@/ui/input';
import { Switch } from '@/ui/switch';

/** The server's name in the list and whether it is listed; the rest of its page is in
 * server-page-form.tsx. */
export interface ServerFields {
  name: string;
  listed: boolean;
}

export function useServerFields(initial?: Partial<ServerFields>) {
  return useState<ServerFields>({ name: '', listed: true, ...initial });
}

export function ServerForm({ value, onChange }: { value: ServerFields; onChange: (fields: ServerFields) => void }) {
  return (
    <div className="flex flex-col gap-4">
      <Field label="Name" hint="Shown in the server list and on its page.">
        {(props) => <Input {...props} value={value.name} maxLength={64} required onChange={(e) => onChange({ ...value, name: e.target.value })} />}
      </Field>
      <label className="flex items-center justify-between gap-4 rounded-lg border border-line bg-page/40 px-3 py-2.5">
        <span>
          <span className="block text-body font-medium">Show in the server list</span>
          <span className="block text-caption text-fg-3">Players find it in the launcher and on the portal while it is online.</span>
        </span>
        <Switch checked={value.listed} onCheckedChange={(listed) => onChange({ ...value, listed })} label="Show in the server list" />
      </label>
    </div>
  );
}
