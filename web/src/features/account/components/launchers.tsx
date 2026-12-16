// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ago, date } from '@/lib/format';
import { Button } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { accountKeys, endLauncher, useLaunchers } from '../api';

/** The launchers signed in to the account, each with a sign-out. */
export function Launchers() {
  const queryClient = useQueryClient();
  const launchers = useLaunchers();
  const end = useMutation({
    mutationFn: endLauncher,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: accountKeys.launchers }),
  });
  const list = launchers.data ?? [];
  return (
    <Group title="Launchers" description="ROME VI launchers signed in to your account. Changing your password signs them all out.">
      {list.length === 0 && <Row label="None" hint="Sign in from the launcher's Account settings." />}
      {list.map((l) => (
        <Row key={l.id} label={l.device ?? 'Launcher'} hint={<span className="tabular-nums">signed in {date(l.created_at)} · active {ago(l.last_seen_at)}</span>}>
          <Button size="sm" variant="ghost" loading={end.isPending && end.variables === l.id} onClick={() => end.mutate(l.id)}>
            Sign out
          </Button>
        </Row>
      ))}
    </Group>
  );
}
