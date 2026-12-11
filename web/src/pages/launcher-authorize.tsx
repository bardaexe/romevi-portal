import { useMutation } from '@tanstack/react-query';
import { CircleCheck, CircleX, MonitorDown } from 'lucide-react';
import { useEffect } from 'react';
import { Navigate, useSearchParams } from 'react-router';
import { Button } from '@/components/ui/button';
import { Spinner } from '@/components/ui/spinner';
import { AuthCard } from '@/layouts/auth-layout';
import { api } from '@/lib/api';
import { PENDING_LAUNCHER } from '@/lib/launcher';
import { useMe } from '@/lib/queries';
import { useTitle } from '@/lib/use-title';


/** Only a loopback address on this computer may receive a launcher's code. */
function loopback(redirect: string | null): boolean {
  if (!redirect) return false;
  try {
    const url = new URL(redirect);
    return url.protocol === 'http:' && (url.hostname === '127.0.0.1' || url.hostname === '[::1]') && url.pathname === '/callback' && !!url.port;
  } catch {
    return false;
  }
}

/**
 * The launcher's sign-in (RFC 8252): the launcher opens this page with a PKCE challenge, its
 * loopback address and a state. The player approves; the browser goes back to the launcher with a
 * one-time code that only that launcher can use.
 */
export function LauncherAuthorizePage() {
  useTitle('Sign in the launcher');
  const [params] = useSearchParams();
  const { data: user, isPending } = useMe();
  const challenge = params.get('challenge');
  const redirect = params.get('redirect');
  const state = params.get('state');
  const valid = !!challenge && !!state && loopback(redirect);

  useEffect(() => {
    if (valid) sessionStorage.removeItem(PENDING_LAUNCHER);
  }, [valid]);

  const approve = useMutation({
    mutationFn: () => api.post<{ redirect: string }>('/launcher/authorize', { challenge, redirect, state }),
    onSuccess: (r) => window.location.assign(r.redirect),
    onError: () => {},
  });

  if (isPending) {
    return (
      <AuthCard title="Sign in the launcher">
        <Spinner className="text-fg-3" />
      </AuthCard>
    );
  }
  if (!valid) {
    return (
      <AuthCard title="This link did not work">
        <p className="flex gap-3 text-body text-fg-3">
          <CircleX className="size-5 shrink-0 text-bad" /> Start the sign-in again from the ROME VI launcher.
        </p>
      </AuthCard>
    );
  }
  if (!user) {
    // Kept for a provider sign-in, which comes back to the front page instead of here.
    sessionStorage.setItem(PENDING_LAUNCHER, params.toString());
    return <Navigate to={`/login?next=${encodeURIComponent(`/launcher/authorize?${params.toString()}`)}`} replace />;
  }
  if (approve.isSuccess) {
    return (
      <AuthCard title="Launcher signed in">
        <p className="flex gap-3 text-body text-fg-3">
          <CircleCheck className="size-5 shrink-0 text-ok" /> You can close this tab and go back to the launcher.
        </p>
      </AuthCard>
    );
  }
  return (
    <AuthCard title="Sign in the launcher" subtitle={`As ${user.nickname} (${user.username})`}>
      <p className="flex gap-3 text-body text-fg-3">
        <MonitorDown className="size-5 shrink-0 text-accent" />
        The ROME VI launcher on this computer asked to sign in to your account. It will be able to share your benchmark sessions and,
        later, join servers as you. It cannot change your password, email or account.
      </p>
      {approve.isError && <p className="mt-4 text-body text-bad">{approve.error.message}</p>}
      <div className="mt-6 flex flex-col gap-2">
        <Button variant="primary" size="lg" className="w-full" loading={approve.isPending} onClick={() => approve.mutate()}>
          Sign in the launcher
        </Button>
        <Button variant="ghost" size="lg" className="w-full" onClick={() => window.close()}>
          Cancel
        </Button>
      </div>
      <p className="mt-4 text-caption text-fg-4">Only continue if you just pressed Sign in in the launcher yourself.</p>
    </AuthCard>
  );
}
