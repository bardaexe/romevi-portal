// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState, type FormEvent } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Field, Input } from '@/ui/input';
import { clearSignIn, modKeys, setSignIn, type SignIn } from '../api';

const EMPTY: SignIn = { client_id: '', authorize_url: '', token_url: '' };
const FIELDS = [
  ['client_id', 'Client id'],
  ['authorize_url', 'Address of the sign-in'],
  ['token_url', 'Address for tokens'],
] as const;

/** Sets the client id Vice Mods gave ROME VI, which switches it on too, or forgets it and switches it off. */
export function SignInForm({ now }: { now: SignIn | null }) {
  const queryClient = useQueryClient();
  const [signIn, setValue] = useState(now ?? EMPTY);
  const refresh = () => Promise.all([modKeys.signIn, modKeys.viceMods].map((queryKey) => queryClient.invalidateQueries({ queryKey })));
  const save = useMutation({
    mutationFn: () => setSignIn(signIn),
    onSuccess: () => {
      toast.success('Vice Mods is on.');
      return refresh();
    },
  });
  const clear = useMutation({
    mutationFn: clearSignIn,
    onSuccess: () => {
      setValue(EMPTY);
      toast.success('Vice Mods is off.');
      return refresh();
    },
  });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    save.mutate();
  };
  return (
    <Card>
      <form onSubmit={submit} className="flex flex-col gap-4 px-5 py-4">
        <p className="text-secondary text-fg-3">
          {now ? 'Players sign in at Vice Mods in their browser and need no token of their own.' : 'Without a client id, each player enters a token of their own. Use only a client id that Vice Mods gave to ROME VI.'}
        </p>
        {FIELDS.map(([field, label]) => (
          <Field key={field} label={label}>
            {(props) => <Input {...props} value={signIn[field]} onChange={(event) => setValue({ ...signIn, [field]: event.target.value })} />}
          </Field>
        ))}
        <div className="flex gap-2">
          <Button type="submit" disabled={!FIELDS.every(([field]) => signIn[field].trim())} loading={save.isPending}>
            Save and switch on
          </Button>
          {now && (
            <Button variant="ghost" loading={clear.isPending} onClick={() => clear.mutate()}>
              Forget and switch off
            </Button>
          )}
        </div>
      </form>
    </Card>
  );
}
