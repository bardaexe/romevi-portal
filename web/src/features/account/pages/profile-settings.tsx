// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import { useTitle } from '@/lib/use-title';
import { PageHeader } from '@/shell/page-header';
import { FlatGroups } from '@/ui/group';
import { useMe } from '@/features/session';
import { PrivacySettings } from '../components/privacy-settings';
import { ServerShares } from '../components/server-shares';
import { YouGroup } from '../components/you';

/** Your profile: what people see of you, and who sees what. */
export function ProfileSettingsPage() {
  useTitle('Profile');
  const { data: user } = useMe();

  if (!user) return null;
  return (
    <>
      <PageHeader
        title="Profile"
        description="What other players see of you, and who sees what."
        action={
          <Link to={`/u/${user.username}`} className="pressable inline-flex h-9 pointer-coarse:h-11 items-center rounded-md px-4 text-body font-medium text-fg-2 glass-thin hover:text-fg">
            View your profile
          </Link>
        }
      />
      <FlatGroups>
        <YouGroup user={user} />
        <PrivacySettings user={user} />
        <ServerShares user={user} />
      </FlatGroups>
    </>
  );
}
