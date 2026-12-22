// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState, type FormEvent } from 'react';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Input } from '@/ui/input';
import { date } from '@/lib/format';
import { addToList, adminKeys, removeFromList, type ServiceList as List } from '../api';

/** A list the service gives, with the titles and texts it gives: this page knows nothing of what is on it. */
export function ServiceList({ list }: { list: List }) {
  const queryClient = useQueryClient();
  const [entry, setEntry] = useState<Record<string, string>>({});
  const refresh = () => queryClient.invalidateQueries({ queryKey: adminKeys.lists });
  const add = useMutation({
    mutationFn: () => addToList(list.name, entry),
    onSuccess: () => {
      setEntry({});
      return refresh();
    },
  });
  const remove = useMutation({ mutationFn: (key: string) => removeFromList(list.name, key), onSuccess: refresh });
  const complete = list.fields.every((field) => entry[field.name]?.trim());
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (complete) add.mutate();
  };
  return (
    <section className="mt-8">
      <h2 className="font-semibold">{list.title}</h2>
      <p className="mt-1 mb-3 text-secondary text-fg-3">{list.text}</p>
      <Card className="divide-y divide-line">
        {list.entries.map((one) => (
          <div key={one.key} className="flex items-center gap-4 px-5 py-3">
            <div className="min-w-0 flex-1">
              <div className="font-medium">{one.title}</div>
              <div className="text-secondary break-words text-fg-3">
                {one.text}, {date(one.added_at)}
              </div>
            </div>
            <Button variant="ghost" size="sm" disabled={remove.isPending} onClick={() => remove.mutate(one.key)}>
              Remove
            </Button>
          </div>
        ))}
        {!list.entries.length && <p className="px-5 py-4 text-secondary text-fg-3">Nothing yet.</p>}
        <form onSubmit={submit} className="flex flex-col gap-3 px-5 py-4 lg:flex-row">
          {list.fields.map((field) => (
            <Input
              key={field.name}
              value={entry[field.name] ?? ''}
              onChange={(event) => setEntry({ ...entry, [field.name]: event.target.value })}
              placeholder={field.label}
              aria-label={field.label}
            />
          ))}
          <Button type="submit" disabled={!complete} loading={add.isPending}>
            Add
          </Button>
        </form>
      </Card>
    </section>
  );
}
