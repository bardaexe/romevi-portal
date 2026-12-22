// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useTitle } from '@/lib/use-title';
import { PageHeader } from '@/shell/page-header';
import { FlatGroups } from '@/ui/group';
import { useMe } from '@/features/session';
import { Bans } from '../components/bans';
import { BenchSessions } from '../components/bench-sessions';
import { DeleteAccount } from '../components/delete-account';
import { Email } from '../components/email';
import { Launchers } from '../components/launchers';
import { Password } from '../components/password';
import { Sessions } from '../components/sessions';
import { SignOut } from '../components/sign-out';

/** Your account: email, password, where you are signed in, and deleting it. */
export function AccountPage() {
  useTitle('Account');
  const { data: user } = useMe();

  if (!user) return null;
  return (
    <>
      <PageHeader title="Account" description={`Signed in as @${user.username}.`} action={<SignOut />} />
      <FlatGroups>
        <Bans />
        <Email user={user} />
        <Password user={user} />
        <Sessions />
        <Launchers />
        <BenchSessions />
        <DeleteAccount user={user} />
      </FlatGroups>
    </>
  );
}
