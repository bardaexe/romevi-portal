// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useText } from '@romevi/social';
import { Support } from '@romevi/social/support';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';

export function SupportPage() {
  const text = useText();
  useTitle(text('support.title'));
  return <Support header={(newTicket) => <PageHeader title={text('support.title')} description={text('support.text')} action={newTicket} />} />;
}
