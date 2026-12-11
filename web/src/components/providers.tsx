import { navigateToApi } from '@/lib/api';
import { useProviders } from '@/lib/queries';
import { Button } from './ui/button';

const names: Record<string, string> = { google: 'Google', discord: 'Discord', steam: 'Steam' };

function Mark({ provider }: { provider: string }) {
  if (provider === 'google')
    return (
      <svg viewBox="0 0 24 24" className="size-4" aria-hidden>
        <path fill="#EA4335" d="M12 10.2v3.9h5.5c-.2 1.3-1.6 3.8-5.5 3.8-3.3 0-6-2.7-6-6.1s2.7-6.1 6-6.1c1.9 0 3.1.8 3.8 1.5l2.6-2.5C16.8 3.2 14.6 2.2 12 2.2 6.6 2.2 2.2 6.6 2.2 12s4.4 9.8 9.8 9.8c5.7 0 9.4-4 9.4-9.6 0-.6-.1-1.1-.2-1.6H12z" />
      </svg>
    );
  if (provider === 'discord')
    return (
      <svg viewBox="0 0 24 24" className="size-4" aria-hidden>
        <path fill="#5865F2" d="M20.3 4.4A19.8 19.8 0 0 0 15.4 3l-.6 1.3a18.3 18.3 0 0 0-5.5 0L8.6 3a19.7 19.7 0 0 0-4.9 1.5C.6 9.1-.3 13.6.1 18.1a19.9 19.9 0 0 0 6 3l1.3-2.1c-.7-.3-1.4-.6-2-1l.5-.4a14.2 14.2 0 0 0 12.2 0l.5.4c-.6.4-1.3.7-2 1l1.3 2.1a19.8 19.8 0 0 0 6-3c.5-5.2-.9-9.7-3.6-13.7zM8 15.4c-1.2 0-2.2-1.1-2.2-2.4S6.8 10.6 8 10.6s2.2 1.1 2.2 2.4-1 2.4-2.2 2.4zm8 0c-1.2 0-2.2-1.1-2.2-2.4s1-2.4 2.2-2.4 2.2 1.1 2.2 2.4-1 2.4-2.2 2.4z" />
      </svg>
    );
  return (
    <svg viewBox="0 0 24 24" className="size-4" aria-hidden>
      <path fill="#c7d5e0" d="M12 2a10 10 0 0 0-10 9.2l5.4 2.2a2.8 2.8 0 0 1 1.6-.5h.2l2.4-3.5v-.1a3.8 3.8 0 1 1 3.8 3.8h-.1l-3.4 2.4v.1a2.8 2.8 0 0 1-5.6.3L2.4 14.4A10 10 0 1 0 12 2zM8.3 17.2l-1.2-.5a2.1 2.1 0 1 0 1.2-2.6l1.3.5a1.5 1.5 0 1 1-1.3 2.6zm9.3-7.5a2.5 2.5 0 1 0-2.5 2.5 2.5 2.5 0 0 0 2.5-2.5zm-4.4 0a1.9 1.9 0 1 1 1.9 1.9 1.9 1.9 0 0 1-1.9-1.9z" />
    </svg>
  );
}

export function ProviderButtons({ intent = 'login' }: { intent?: 'login' | 'link' }) {
  const { data: providers } = useProviders();
  if (!providers?.length) return null;
  return (
    <div className="flex flex-col gap-2">
      {providers.map((p) => (
        <Button key={p} size="lg" className="w-full" onClick={() => navigateToApi(`/auth/oauth/${p}/start${intent === 'link' ? '?intent=link' : ''}`)}>
          <Mark provider={p} />
          Continue with {names[p] ?? p}
        </Button>
      ))}
    </div>
  );
}

export function ProviderMark({ provider }: { provider: string }) {
  return <Mark provider={provider} />;
}

export const providerName = (p: string) => names[p] ?? p;
