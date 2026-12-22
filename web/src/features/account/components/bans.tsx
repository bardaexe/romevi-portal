// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import { buttonClass } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { useStanding } from '@/features/bans';

/** A way to the bans page, only while the account has a ban or has appealed one. */
export function Bans() {
  const { data } = useStanding();
  const banned = !!data?.bans.length;
  if (!banned && !data?.appeals.length) return null;
  return (
    <Group title="Bans">
      <Row label={banned ? 'You are banned' : 'You appealed a ban'} hint={banned ? 'See why, and appeal if you think it is wrong.' : 'See your appeals and their answers.'}>
        <Link to="/bans" className={buttonClass()}>
          Bans and appeals
        </Link>
      </Row>
    </Group>
  );
}
