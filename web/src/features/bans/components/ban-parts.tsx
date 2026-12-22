// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Button } from '@/ui/button';
import { Checkbox } from '@/ui/switch';
import type { BanDetail } from '../api';
import { words } from '../words';
import { Facts } from './facts';

/**
 * What a ban recognises a PC by, as the service names it, to choose what is taken out: someone
 * else's PC, or a part that moved to one. `fixed`: only to look at.
 */
export function BanParts({ ban, fixed = false, chosen, onChange, onUndo }: { ban: BanDetail; fixed?: boolean; chosen: string[]; onChange: (chosen: string[]) => void; onUndo?: (link: string) => void }) {
  const held = ban.identifiers.filter((part) => !part.removed_at).map((part) => part.id);
  const toggle = (id: string) => onChange(chosen.includes(id) ? chosen.filter((one) => one !== id) : [...chosen, id]);
  if (!ban.identifiers.length) return <p className="px-5 py-4 text-body text-fg-3">This ban holds for the account only.</p>;
  if (fixed) return <Facts rows={ban.identifiers} />;
  return (
    <Facts
      rows={ban.identifiers}
      lead={{
        title: 'Take out',
        cell: (row) => {
          const id = String(row.id);
          if (!held.includes(id)) return <span className="text-fg-4">Taken out</span>;
          return (
            <span className="flex items-center gap-3">
              <Checkbox label={`Take out ${words(String(row.kind ?? id))}`} checked={chosen.includes(id)} onCheckedChange={() => toggle(id)} />
              {onUndo && (
                <Button size="sm" variant="ghost" onClick={() => onUndo(String(row.link))}>
                  Undo its addition
                </Button>
              )}
            </span>
          );
        },
      }}
    />
  );
}
