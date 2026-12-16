// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Compass } from 'lucide-react';
import { Link } from 'react-router';
import { buttonClass } from '@/ui/button';
import { Empty } from '@/ui/empty';
import { useTitle } from '@/lib/use-title';

export function NotFoundPage() {
  useTitle('Not found');
  return (
    <Empty icon={Compass} title="Nothing here" action={<Link to="/" className={buttonClass()}>Back to the overview</Link>}>
      That page does not exist.
    </Empty>
  );
}
