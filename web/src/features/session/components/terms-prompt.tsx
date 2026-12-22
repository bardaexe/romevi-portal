// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { Button } from '@/ui/button';
import { Dialog } from '@/ui/dialog';
import { TERMS_VERSION } from '@/lib/terms';
import { acceptTerms, sessionKeys, type User } from '../api';
import { TermsCheckbox } from './terms-checkbox';

/** Where a browser keeps that an account was asked about a version of the terms, and said not now. */
const askedKey = (user: string) => `romevi.terms-asked.${user}`;

/**
 * An account that has not agreed to the terms in force (made before them, or before their last
 * change) is asked once after signing in. Where servers are created and managed the answer is
 * needed: there it is asked every time, and "Not now" leads back to the overview.
 */
export function TermsPrompt({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const needed = pathname === '/servers' || pathname.startsWith('/servers/');
  const [asked, setAsked] = useState(() => localStorage.getItem(askedKey(user.id)) === String(TERMS_VERSION));
  const [agreed, setAgreed] = useState(false);
  const accept = useMutation({
    mutationFn: () => acceptTerms(TERMS_VERSION),
    onSuccess: () => queryClient.setQueryData<User | null>(sessionKeys.me, (me) => me && { ...me, terms_due: false }),
  });

  const later = () => {
    localStorage.setItem(askedKey(user.id), String(TERMS_VERSION));
    setAsked(true);
    if (needed) navigate('/');
  };

  return (
    <Dialog
      open={user.terms_due && (needed || !asked)}
      onOpenChange={(open) => !open && later()}
      title="The terms of ROME VI"
      description={
        needed
          ? 'Agree to the current terms to create and manage servers. Servers that already run are not stopped.'
          : 'The portal has terms of use, new or changed since you last agreed to them. Please read them.'
      }
      footer={
        <>
          <Button variant="ghost" onClick={later}>
            Not now
          </Button>
          <Button variant="primary" onClick={() => accept.mutate()} disabled={!agreed} loading={accept.isPending}>
            Continue
          </Button>
        </>
      }
    >
      <TermsCheckbox checked={agreed} onChange={setAgreed} error={null} />
    </Dialog>
  );
}
