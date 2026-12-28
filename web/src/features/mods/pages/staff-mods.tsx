// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { hasRole, useMe } from '@/features/session';
import { useBlocks, useModReports, useSignIn, useViceMods, type ModReport, type NewBlock } from '../api';
import { BlockForm, EMPTY } from '../components/block-form';
import { BlockList } from '../components/block-list';
import { ReportList } from '../components/report-list';
import { SignInForm } from '../components/sign-in-form';
import { ViceModsSwitch } from '../components/vice-mods-switch';

/** The form as a report fills it. */
const draftOf = (report: ModReport): NewBlock => ({ ...EMPTY, name: report.name, ...(report.sha256 ? { value: report.sha256 } : { kind: 'page', value: report.page ?? '' }) });

/** Reported mods, and the mods no server may use (the router lets only support staff in). */
export function StaffModsPage() {
  useTitle('Server mods');
  const blocks = useBlocks();
  const reports = useModReports();
  const admin = hasRole(useMe().data ?? null, 'admin');
  const signIn = useSignIn(admin);
  const viceMods = useViceMods(admin);
  const [draft, setDraft] = useState<{ from: string; values: NewBlock }>({ from: '', values: EMPTY });
  return (
    <>
      <PageHeader title="Server mods" description="A blocked mod stops on every server within minutes: servers stop offering it, and launchers refuse it. Every change is recorded with your name." />
      <h2 className="mb-3 font-semibold">Reports</h2>
      {reports.isPending ? <SkeletonRows /> : <ReportList reports={reports.data ?? []} onBlock={(report) => setDraft({ from: report.id, values: draftOf(report) })} />}
      <h2 className="mt-8 mb-3 font-semibold">Block a mod</h2>
      <BlockForm key={draft.from} draft={draft.values} />
      <h2 className="mt-8 mb-3 font-semibold">Blocked mods</h2>
      {blocks.isPending ? <SkeletonRows /> : <BlockList blocks={blocks.data ?? []} />}
      {admin && signIn.data !== undefined && viceMods.data && (
        <>
          <h2 className="mt-8 mb-3 font-semibold">Vice Mods</h2>
          <ViceModsSwitch on={viceMods.data.on} />
          <h3 className="mt-6 mb-3 font-semibold">Client id of ROME VI</h3>
          <SignInForm now={signIn.data} />
        </>
      )}
    </>
  );
}
