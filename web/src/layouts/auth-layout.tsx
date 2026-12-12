import { Link, Navigate, Outlet, useLocation } from 'react-router';
import { Wordmark } from '@/components/brand';
import { useMe } from '@/lib/queries';

/**
 * Sign-in pages, dressed as the launcher's update screen: the ground colour, the Vice City
 * pattern faint and drifting, clear in the middle, and one centred column.
 * Signed-in people are sent on, except to pages that work either way.
 */
export function AuthLayout() {
  const { data: user, isPending } = useMe();
  const { pathname, search } = useLocation();
  const either = pathname === '/verify-email' || pathname === '/reset-password' || pathname === '/oauth/authorize';
  if (!isPending && user && !either) {
    const next = new URLSearchParams(search).get('next');
    return <Navigate to={next?.startsWith('/') && !next.startsWith('//') ? next : '/'} replace />;
  }
  return (
    <div className="relative flex min-h-dvh flex-col items-center overflow-hidden bg-ground px-4 py-12 sm:justify-center">
      <div
        aria-hidden
        className="pointer-events-none fixed inset-0 [mask-image:radial-gradient(ellipse_at_center,transparent_28%,black_75%)]"
      >
        <div className="absolute -inset-[240px] animate-[vice-drift_120s_linear_infinite] bg-[url(/patterns/vice.svg)] bg-[length:240px_240px] opacity-[0.075] motion-reduce:animate-none" />
      </div>
      <div className="relative w-full max-w-[400px]">
        <div className="mb-8 flex justify-center">
          <Wordmark size="lg" />
        </div>
        <div className="page-enter">
          <Outlet />
        </div>
        <div className="mt-6 text-center">
          <Link to="/privacy" className="text-caption text-fg-4 hover:text-fg-3">
            Privacy
          </Link>
        </div>
      </div>
    </div>
  );
}

export function AuthCard({ title, subtitle, children }: { title: string; subtitle?: string; children: React.ReactNode }) {
  return (
    <div className="glass rounded-xl bg-glass-solid px-6 pt-6 pb-6 sm:px-7">
      <h1 className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</h1>
      {subtitle && <p className="mt-1.5 text-body text-fg-2">{subtitle}</p>}
      <div className="mt-6">{children}</div>
    </div>
  );
}
