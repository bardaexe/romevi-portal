// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { useParams } from 'react-router';
import { Card } from '@/ui/card';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { date, dateTime } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { useStored, type Held, type Stored } from '../api';

/** `secure_boot` as `secure boot`. */
const words = (name: string) => name.replaceAll('_', ' ');

function Kind({ title, kept, children }: { title: string; kept?: string; children: ReactNode }) {
  return (
    <section className="px-5 py-4">
      <h2 className="font-medium">{title}</h2>
      <div className="mt-1 space-y-1 text-secondary text-fg-3">{children}</div>
      {kept && <p className="mt-1 text-secondary text-fg-4">Kept {kept}.</p>}
    </section>
  );
}

function Counted({ title, held, after }: { title: string; held: Held; after: string }) {
  return (
    <Kind title={title} kept={`${held.kept_days} days ${after}`}>
      <p>{held.first && held.last ? `${held.count}, from ${date(held.first)} to ${date(held.last)}` : 'None'}</p>
    </Kind>
  );
}

function check(play: Stored['plays'][number]): string {
  if (!play.pc_check) return 'PC not checked';
  const { reason, windows, tpm_maker } = play.pc_check;
  const said = Object.entries(windows)
    .filter(([, value]) => value !== null)
    .map(([name, value]) => `${words(name)}: ${typeof value === 'boolean' ? (value ? 'yes' : 'no') : value}`);
  return [reason ? `PC check: ${words(reason)}` : 'PC check: passed', ...said, ...(tpm_maker ? [`TPM maker: ${tpm_maker}`] : [])].join(', ');
}

function banEnd(ban: Stored['bans'][number]): string {
  if (ban.lifted_at) return `lifted ${date(ban.lifted_at)}`;
  return ban.until ? `until ${date(ban.until)}` : 'without an end';
}

function Kinds({ stored }: { stored: Stored }) {
  const none = <p>None</p>;
  return (
    <Card className="divide-y divide-line">
      <Kind title="Play sessions" kept={`${stored.plays_kept_days} days`}>
        {stored.plays.length
          ? stored.plays.map((play) => (
              <p key={play.from}>
                {dateTime(play.from)} to {dateTime(play.to)}, {play.platform}, {play.level}. {check(play)}
              </p>
            ))
          : none}
      </Kind>
      <Counted title="Joins of servers" held={stored.join_tickets} after="after the join" />
      <Counted title="Internet addresses, only as scrambled values" held={stored.addresses} after="after they were last seen" />
      <Counted title="PCs the account was seen on" held={stored.pcs} after="after the account was last seen there" />
      <Kind title="Scrambled values these PCs are recognised by">
        <p>{stored.identifiers}</p>
      </Kind>
      <Kind title="Time-limited passes" kept={`${stored.passes_kept_days} days after they were given`}>
        {stored.passes.length ? stored.passes.map((pass) => <p key={pass.given_at}>{`Given ${date(pass.given_at)}, until ${date(pass.until)}`}</p>) : none}
      </Kind>
      <Kind title="Bans" kept="while they hold and 365 days after">
        {stored.bans.length
          ? stored.bans.map((ban) => (
              <p key={ban.number}>
                Number {ban.number}, {ban.kind === 'global' ? 'every server' : `server ${ban.server_id ?? 'group of one owner'}`}, since {date(ban.since)}, {banEnd(ban)}: {ban.reason}
              </p>
            ))
          : none}
      </Kind>
      <Kind title="Appeals" kept="with their ban">
        {stored.appeals.length
          ? stored.appeals.map((appeal) => (
              <p key={appeal.number}>
                {date(appeal.created_at)}, about ban {appeal.ban_number}: “{appeal.body}” {appeal.decided_at ? `Answered ${date(appeal.decided_at)}: “${appeal.reply ?? ''}”` : 'Not answered yet.'}
              </p>
            ))
          : none}
      </Kind>
      <section className="px-5 py-4 text-secondary text-fg-3">
        <h2 className="font-medium text-fg">Say this in every answer, whoever asks</h2>
        <p className="mt-1">
          “Reports of the anti-cheat's checks, our staff's own records and the names servers have for a PC are not part of this answer. We don't say whether a review is
          running.”
        </p>
        <p className="mt-1">This page doesn't show whether there is any of it. Never add it from somewhere else.</p>
      </section>
    </Card>
  );
}

/** What the anti-cheat stores about one account, for support's answer to its owner (admins only). */
export function AdminStoredPage() {
  useTitle('What is stored');
  const { id = '' } = useParams();
  const stored = useStored(id);
  return (
    <>
      <PageHeader title="What is stored" description={`What the anti-cheat stores about account ${id}, for an answer to its owner. Each look is recorded in the audit log.`} />
      {stored.isPending && <SkeletonRows />}
      {stored.isError && (
        <Card>
          <p className="px-5 py-8 text-center text-body text-fg-3">{stored.error.message}</p>
        </Card>
      )}
      {stored.data && <Kinds stored={stored.data} />}
    </>
  );
}
