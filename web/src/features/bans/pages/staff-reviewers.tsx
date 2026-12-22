// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Search } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Input } from '@/ui/input';
import { useDebounced } from '@/lib/use-debounced';
import { useAccounts, useSetReviewer, useStaff, type Reviewer } from '../api';
import { Loaded, StaffPage } from '../components/staff-page';

/** How long typing must pause before the search runs. */
const SEARCH_DEBOUNCE_MS = 250;
/** The most accounts a search shows: enough to find a name, few enough to read. */
const FOUND_MAX = 8;

/** Who may look at cases: admins, and the reviewers they choose here. */
export function StaffReviewersPage() {
  return (
    <StaffPage title="Reviewers">
      <Reviewers />
    </StaffPage>
  );
}

function Reviewers() {
  const people = useStaff<Reviewer[]>('/reviewers');
  const [choosing, setChoosing] = useState<{ id: string; username: string } | null>(null);
  const set = useSetReviewer();
  const change = (id: string, username: string, reviewer: boolean) =>
    set.mutate(
      { id, reviewer },
      {
        onSuccess: () => {
          setChoosing(null);
          toast.success(reviewer ? `@${username} is a reviewer now.` : `@${username} is no longer a reviewer.`);
        },
      },
    );
  return (
    <div className="space-y-6">
      <Card>
        <CardHeader title="Who sees cases" description="A reviewer reads cases, closes them without a ban, and turns appeals down. Only an admin approves or lifts a ban from every server; a reviewer can prepare the lift." />
        <Loaded query={people} empty={(list) => (list.length ? null : 'Nobody yet.')}>
          {(list) => (
            <div className="divide-y divide-line">
              {list.map((person) => (
                <div key={person.id} className="flex flex-wrap items-center gap-3 px-5 py-3">
                  <span className="font-medium text-fg">@{person.username}</span>
                  {person.admin && <Badge tone="accent">Admin</Badge>}
                  {person.reviewer && <Badge>Reviewer</Badge>}
                  {person.reviewer && (
                    <Button size="sm" variant="ghost" className="ml-auto" disabled={set.isPending} onClick={() => change(person.id, person.username, false)}>
                      Remove as reviewer
                    </Button>
                  )}
                </div>
              ))}
            </div>
          )}
        </Loaded>
      </Card>
      <Choose taken={people.data?.map((person) => person.id) ?? []} onChoose={setChoosing} />
      {choosing && (
        <Confirm
          open
          onOpenChange={(open) => !open && setChoosing(null)}
          title={`Make @${choosing.username} a reviewer?`}
          description="They will see cases with everything found about other players, and answer appeals. Every look and decision is recorded with their name."
          confirmLabel="Make reviewer"
          destructive={false}
          loading={set.isPending}
          onConfirm={() => change(choosing.id, choosing.username, true)}
        />
      )}
    </div>
  );
}

/** Finding the account of a new reviewer. `taken`: those who see cases already. */
function Choose({ taken, onChoose }: { taken: string[]; onChoose: (account: { id: string; username: string }) => void }) {
  const [query, setQuery] = useState('');
  const accounts = useAccounts(useDebounced(query.trim(), SEARCH_DEBOUNCE_MS));
  const found = accounts.data?.filter((account) => !account.disabled && !taken.includes(account.id)).slice(0, FOUND_MAX) ?? [];
  return (
    <Card>
      <CardHeader title="Choose a reviewer" description="Find their account by username or nickname." />
      <CardBody>
        <div className="relative max-w-sm">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input className="pl-9" placeholder="Username or nickname" aria-label="Search accounts" autoComplete="off" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        {query.trim() && accounts.isSuccess && (
          <div className="mt-3 divide-y divide-line">
            {found.map((account) => (
              <div key={account.id} className="flex items-center gap-3 py-2.5">
                <span className="font-medium text-fg">{account.nickname}</span>
                <span className="text-secondary text-fg-3">@{account.username}</span>
                <Button size="sm" className="ml-auto" onClick={() => onChoose(account)}>
                  Make reviewer
                </Button>
              </div>
            ))}
            {!found.length && <p className="py-2 text-body text-fg-3">Nobody else matches.</p>}
          </div>
        )}
      </CardBody>
    </Card>
  );
}
