// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { toast } from 'sonner';
import { ago } from '@/lib/format';
import { Button } from '@/ui/button';
import { Confirm } from '@/ui/dialog';
import { Group, Row } from '@/ui/group';
import { accountKeys, removeBenchSessions, useBenchSessions } from '../api';

/** The play sessions the launcher shared for the community benchmark, and removing them. */
export function BenchSessions() {
  const queryClient = useQueryClient();
  const sessions = useBenchSessions();
  const [open, setOpen] = useState(false);
  const remove = useMutation({
    mutationFn: removeBenchSessions,
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: accountKeys.bench });
      setOpen(false);
      toast.success(`Removed ${result.removed} shared ${result.removed === 1 ? 'session' : 'sessions'}.`);
    },
  });
  const count = sessions.data?.length ?? 0;
  const latest = sessions.data?.[0];
  return (
    <Group title="Benchmark" description="Play sessions the launcher sent when you finished playing (Settings › Privacy › Share play sessions turns it off). They count, without your name, in the published numbers.">
      <Row label={`${count} shared ${count === 1 ? 'session' : 'sessions'}`} hint={latest ? `Latest ${ago(latest.created_at)}` : undefined}>
        {count > 0 && (
          <Button size="sm" variant="ghost" onClick={() => setOpen(true)}>
            Remove all
          </Button>
        )}
      </Row>
      <Confirm
        open={open}
        onOpenChange={setOpen}
        title="Remove your shared sessions?"
        description="They leave the published numbers at the next update. You can share new sessions later."
        confirmLabel="Remove"
        loading={remove.isPending}
        onConfirm={() => remove.mutate()}
      />
    </Group>
  );
}
