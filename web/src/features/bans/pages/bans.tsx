// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ShieldCheck, ShieldOff } from 'lucide-react';
import { useRef, useState } from 'react';
import { useSearchParams } from 'react-router';
import { Card, CardHeader } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { useStanding } from '../api';
import { AppealForm } from '../components/appeal-form';
import { AppealRow } from '../components/appeal-row';
import { BanRow } from '../components/ban-row';

/**
 * A player's bans and appeals, also while they are banned. The message that refuses them links here
 * with the case number (`?case=`), which fills the form in.
 */
export function BansPage() {
  useTitle('Bans and appeals');
  const [params] = useSearchParams();
  const standing = useStanding();
  const [number, setNumber] = useState(params.get('case') ?? '');
  const form = useRef<HTMLDivElement>(null);

  if (standing.isPending) return <SkeletonRows />;
  if (!standing.data) {
    return (
      <>
        <PageHeader title="Bans and appeals" />
        <Card>
          <Empty icon={ShieldOff} title="Not available now">
            Bans and appeals cannot be looked up at the moment. Try again later.
          </Empty>
        </Card>
      </>
    );
  }
  const { bans, appeals } = standing.data;
  const fill = (ban: number) => {
    setNumber(String(ban));
    form.current?.scrollIntoView({ block: 'center' });
    form.current?.querySelector('textarea')?.focus({ preventScroll: true });
  };
  return (
    <>
      <PageHeader title="Bans and appeals" description="Every appeal is read by a person." />
      <div className="space-y-6">
        <Card className="divide-y divide-line">
          {bans.length ? (
            bans.map((ban) => <BanRow key={ban.number} ban={ban} appeals={appeals} onAppeal={() => fill(ban.number)} />)
          ) : (
            <Empty icon={ShieldCheck} title="Your account is not banned">
              Were you refused all the same? Then the ban is on the PC you play on. Appeal below with the case number from the message.
            </Empty>
          )}
        </Card>
        <div ref={form}>
          <Card>
            <CardHeader title="Appeal a ban from every server" description="Once for each ban, and once more if there are new facts." />
            <AppealForm appeals={appeals} number={number} onNumber={setNumber} />
          </Card>
        </div>
        {appeals.length > 0 && (
          <Card>
            <CardHeader title="Your appeals" />
            <div className="divide-y divide-line">
              {appeals.map((appeal) => (
                <AppealRow key={appeal.id} appeal={appeal} />
              ))}
            </div>
          </Card>
        )}
      </div>
    </>
  );
}
