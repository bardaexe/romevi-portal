// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { ago, device } from '@/lib/format';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { accountKeys, endOtherSessions, endSession, useSessions } from '../api';

/** The browsers signed in to the account, each with a sign-out. */
export function Sessions() {
  const queryClient = useQueryClient();
  const sessions = useSessions();
  const end = useMutation({
    mutationFn: endSession,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: accountKeys.sessions }),
  });
  const others = useMutation({
    mutationFn: endOtherSessions,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: accountKeys.sessions });
      toast.success('Signed out everywhere else.');
    },
  });
  const list = sessions.data ?? [];
  return (
    <Group
      title="Sessions"
      description="Where your account is signed in."
      action={list.length > 1 && <Button size="sm" variant="ghost" loading={others.isPending} onClick={() => others.mutate()}>Sign out others</Button>}
    >
      {list.map((s) => (
        <Row
          key={s.id}
          label={
            <span className="flex items-center gap-2">
              {device(s.user_agent)} {s.current && <Badge tone="ok">This device</Badge>}
            </span>
          }
          hint={<span className="tabular-nums">{s.ip ? `${s.ip} · ` : ''}active {ago(s.last_seen_at)}</span>}
        >
          {!s.current && (
            <Button size="sm" variant="ghost" loading={end.isPending && end.variables === s.id} onClick={() => end.mutate(s.id)}>
              Sign out
            </Button>
          )}
        </Row>
      ))}
    </Group>
  );
}
