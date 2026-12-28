// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Compass } from 'lucide-react';
import { Link } from 'react-router';
import { buttonClass } from '@/ui/button';
import { Empty } from '@/ui/empty';
import { useHead } from '@/lib/use-title';
import { useMe } from '@/features/session';

export function NotFoundPage() {
  useHead({ title: 'Not found · ROME VI', hidden: true });
  const { data: user } = useMe();
  const [to, label] = user ? ['/', 'Back to the overview'] : ['/browse', 'To the server list'];
  return (
    <Empty icon={Compass} title="Nothing here" action={<Link to={to} className={buttonClass()}>{label}</Link>}>
      That page does not exist.
    </Empty>
  );
}
