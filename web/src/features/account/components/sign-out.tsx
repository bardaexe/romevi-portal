// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LogOut } from 'lucide-react';
import { useNavigate } from 'react-router';
import { Button } from '@/ui/button';
import { signOut } from '@/features/session';

/** Signs this browser out and goes to the sign-in page. */
export function SignOut() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const logout = useMutation({
    mutationFn: signOut,
    onSuccess: () => {
      queryClient.clear();
      navigate('/login');
    },
  });
  return (
    <Button variant="secondary" loading={logout.isPending} onClick={() => logout.mutate()}>
      <LogOut /> Sign out
    </Button>
  );
}
