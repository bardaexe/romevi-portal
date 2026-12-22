// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ShieldOff } from 'lucide-react';
import type { ReactNode } from 'react';
import { Link, useLocation } from 'react-router';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { classNames } from '@/lib/class-names';
import { useTitle } from '@/lib/use-title';
import { hasRole, useMe } from '@/features/session';
import { useGuardStatus } from '../api';

/** The tabs; reviewers see those that are not for admins only. */
const TABS = [
  { to: '/staff/bans', label: 'Cases' },
  { to: '/staff/bans/appeals', label: 'Appeals' },
  { to: '/staff/bans/waves', label: 'Waves', admin: true },
  { to: '/staff/bans/reviewers', label: 'Reviewers', admin: true },
  { to: '/staff/bans/record', label: 'Record', admin: true },
];

/** The staff's pages about bans, one tab each; without the anti-cheat service they only say so. */
export function StaffPage({ title, children }: { title: string; children: ReactNode }) {
  useTitle(title);
  const status = useGuardStatus();
  const { pathname } = useLocation();
  // One case and one ban belong to the cases.
  const tab = TABS.find((one) => one.to === pathname)?.to ?? '/staff/bans';
  const admin = hasRole(useMe().data, 'admin');
  return (
    <>
      <PageHeader title="Bans" description="A person decides every ban from every server. Each look at a case and each decision is recorded." />
      {status.isPending ? (
        <SkeletonRows />
      ) : status.data?.connected ? (
        <>
          <nav aria-label="Bans" className="mb-4 flex flex-wrap gap-1.5">
            {TABS.filter((one) => admin || !one.admin).map(({ to, label }) => (
              <Link
                key={to}
                to={to}
                aria-current={to === tab ? 'page' : undefined}
                className={classNames('pressable inline-flex h-8 items-center rounded-md px-3 text-secondary pointer-coarse:h-10', to === tab ? 'bg-fill-4 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
              >
                {label}
              </Link>
            ))}
          </nav>
          {children}
        </>
      ) : (
        <Card>
          <Empty icon={ShieldOff} title={status.data?.configured ? 'The anti-cheat service does not answer' : 'No anti-cheat service'}>
            {status.data?.configured ? 'Bans stay in force meanwhile. Try again later.' : 'This portal is not connected to one, so there are no bans to decide.'}
          </Empty>
        </Card>
      )}
    </>
  );
}

/** What a list shows while it loads, when it failed, and when it is empty. */
export function Loaded<T>({ query, empty, children }: { query: { isPending: boolean; data: T | undefined }; empty?: (data: T) => string | null; children: (data: T) => ReactNode }) {
  if (query.isPending) return <SkeletonRows />;
  const note = query.data === undefined ? 'This could not be loaded. Try again.' : empty?.(query.data);
  if (query.data === undefined || note) {
    return (
      <Card>
        <p className="px-5 py-8 text-center text-body text-fg-3">{note}</p>
      </Card>
    );
  }
  return children(query.data);
}
