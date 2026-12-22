// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Card } from '@/ui/card';
import { SkeletonRows } from '@/ui/skeleton';
import { Switch } from '@/ui/switch';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { ServiceList } from '../components/service-list';
import { adminKeys, setCollecting, useCollecting, useServiceLists, type Switches } from '../api';

const SWITCHES: { name: keyof Switches; label: string; text: string }[] = [
  { name: 'pc_check', label: 'PC check', text: 'Players see whether their PC is ready for protected servers.' },
  { name: 'identifiers', label: 'PC identifiers', text: 'A PC is recognised again, so a ban can hold for it.' },
];

/** What the anti-cheat may read about players' PCs (the router lets only admins in). */
export function AdminAntiCheatPage() {
  useTitle('Anti-cheat');
  const queryClient = useQueryClient();
  const collecting = useCollecting();
  const now = collecting.data;
  const lists = useServiceLists();
  const update = useMutation({
    mutationFn: setCollecting,
    onSettled: () => queryClient.invalidateQueries({ queryKey: adminKeys.collecting }),
  });
  return (
    <>
      <PageHeader title="Anti-cheat" description="What may be read about players' PCs. Off by default. Each change is recorded in the audit log." />
      {collecting.isPending ? (
        <SkeletonRows />
      ) : (
        <Card className="divide-y divide-line">
          {!now && <p className="px-5 py-8 text-center text-body text-fg-3">{collecting.error?.message ?? 'The anti-cheat service did not answer.'}</p>}
          {now &&
            SWITCHES.map(({ name, label, text }) => (
              <div key={name} className="flex items-center gap-6 px-5 py-4">
                <div className="min-w-0 flex-1">
                  <div className="font-medium">{label}</div>
                  <p className="mt-0.5 text-secondary text-fg-3">{text}</p>
                </div>
                <Switch
                  label={label}
                  checked={now[name]}
                  disabled={update.isPending}
                  onCheckedChange={(on) => update.mutate({ pc_check: now.pc_check, identifiers: now.identifiers, [name]: on })}
                />
              </div>
            ))}
          {now && (
            <p className="px-5 py-4 text-secondary text-fg-3">
              A switch goes on only when the live privacy page tells players about it.
              {now.privacy_text && ` Last switched on under version ${now.privacy_text} of the page.`}
            </p>
          )}
        </Card>
      )}
      {lists.data?.map((list) => <ServiceList key={list.name} list={list} />)}
    </>
  );
}
