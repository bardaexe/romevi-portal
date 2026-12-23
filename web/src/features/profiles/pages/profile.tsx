// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Profile } from '@romevi/social';
import { ProfileView } from '@romevi/social/profile';
import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Country } from '@/ui/country';
import { useTitle } from '@/lib/use-title';
import { useMe, usesAssets } from '@/features/session';

const edit = (
  <Link to="/account" className="pressable inline-flex h-9 pointer-coarse:h-11 items-center rounded-md px-4 text-body font-medium text-fg-2 glass-thin hover:text-fg">
    Edit profile and privacy
  </Link>
);

export function ProfilePage() {
  const { key = '' } = useParams();
  const { data: me } = useMe();
  const [profile, setProfile] = useState<Profile>();
  useTitle(profile ? `${profile.nickname} (@${profile.username})` : 'Profile');
  return <ProfileView user={key} onLoaded={setProfile} edit={edit} flag={(region) => <Country code={region} nameless className="shrink-0" />} assets={usesAssets(me)} />;
}
