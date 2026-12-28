// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { Card } from '@/ui/card';
import { Switch } from '@/ui/switch';
import { modKeys, switchViceMods } from '../api';

/** Whether servers and launchers may use Vice Mods as a source. */
export function ViceModsSwitch({ on }: { on: boolean }) {
  const queryClient = useQueryClient();
  const change = useMutation({
    mutationFn: switchViceMods,
    onSuccess: (_, now) => {
      toast.success(now ? 'Vice Mods is on.' : 'Vice Mods is off.');
      return queryClient.invalidateQueries({ queryKey: modKeys.viceMods });
    },
  });
  return (
    <Card>
      <div className="flex items-center justify-between gap-4 px-5 py-4">
        <p className="text-secondary text-fg-3">
          {on ? 'On: players download the mods of servers from Vice Mods with their own account there.' : 'Off: ROME VI downloads nothing from Vice Mods.'}
        </p>
        <Switch checked={on} disabled={change.isPending} onCheckedChange={(next) => change.mutate(next)} label="Vice Mods as a source" />
      </div>
    </Card>
  );
}
