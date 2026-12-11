import { Navigate, Outlet, useLocation } from 'react-router';
import { Wordmark } from '@/components/brand';
import { useMe } from '@/lib/queries';

/** Sign-in pages: centred, quiet. Signed-in people are sent on, except to pages that work either way. */
export function AuthLayout() {
  const { data: user, isPending } = useMe();
  const { pathname, search } = useLocation();
  const either = pathname === '/verify-email' || pathname === '/reset-password';
  if (!isPending && user && !either) {
    const next = new URLSearchParams(search).get('next');
    return <Navigate to={next?.startsWith('/') && !next.startsWith('//') ? next : '/'} replace />;
  }
  return (
    <div className="relative flex min-h-dvh flex-col items-center px-4 py-10 sm:justify-center">
      <div aria-hidden className="pointer-events-none fixed inset-0 bg-[radial-gradient(60rem_30rem_at_50%_-10%,rgb(255_106_92/0.12),transparent_70%)]" />
      <div className="relative w-full max-w-[400px]">
        <div className="mb-8 flex justify-center">
          <Wordmark />
        </div>
        <div className="page-enter">
          <Outlet />
        </div>
      </div>
    </div>
  );
}

export function AuthCard({ title, subtitle, children }: { title: string; subtitle?: string; children: React.ReactNode }) {
  return (
    <div className="rounded-2xl border border-line bg-surface p-6 shadow-2xl shadow-black/30 sm:p-7">
      <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
      {subtitle && <p className="mt-1.5 text-sm text-muted">{subtitle}</p>}
      <div className="mt-6">{children}</div>
    </div>
  );
}
