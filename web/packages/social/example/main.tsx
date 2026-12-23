// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The smallest app around `@romevi/social`: what a host has to bring, and nothing of the portal's.
// It stands for the launcher and the in-game overlay: no addresses (names open views), friends
// are joined, and the language changes while it runs.
import { createQueryClient, english, FriendsButton, FriendsRail, SocialProvider, translator, useText, type Place, type SocialHost } from '@romevi/social';
import { Support, Ticket } from '@romevi/social/support';
import { StrictMode, useMemo, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { toast, Toaster } from 'sonner';
import { hebrew } from './languages';
import { mara, memoryPortal, you } from './memory';
import './styles.css';

const RAIL = '(min-width: 1000px)';
const portal = memoryPortal();
const queryClient = createQueryClient();
const button = 'pressable h-8 cursor-pointer rounded-md bg-fill-2 px-3 text-secondary';

function App() {
  const [locale, setLocale] = useState('en');
  const [place, setPlace] = useState<Place>({ kind: 'tickets', queue: false });
  const host = useMemo<SocialHost>(
    () => ({
      me: { id: you.id, username: you.username, staff: false },
      api: portal.api,
      chatClient: portal.chatClient,
      locale,
      text: translator(locale, locale === 'he' ? hebrew : english),
      open: (wanted) => (wanted.kind === 'profile' || wanted.kind === 'server' ? void toast(`Opens ${JSON.stringify(wanted)}`) : setPlace(wanted)),
      joinFriend: (friend) => void toast(`Joins ${friend.server?.name}`),
    }),
    [locale],
  );
  const choose = (next: string) => {
    document.documentElement.lang = next;
    document.documentElement.dir = next === 'he' ? 'rtl' : 'ltr';
    setLocale(next);
  };
  return (
    <SocialProvider host={host} queryClient={queryClient}>
      <nav className="flex h-16 items-center gap-2 border-b border-line px-6">
        <button className={button} onClick={() => choose(locale === 'en' ? 'he' : 'en')}>
          {locale === 'en' ? 'עברית' : 'English'}
        </button>
        <button className={button} onClick={() => portal.say('with-mara', mara, 'Live!')}>
          A message comes in
        </button>
        <span className="flex-1" />
        <FriendsButton railMedia={RAIL} page={JSON.stringify(place)} />
      </nav>
      <FriendsRail media={RAIL} className="fixed end-0 top-16 bottom-0 flex w-[288px] max-[999px]:hidden" />
      <main className="px-6 pt-8 min-[1000px]:me-[288px]">{place.kind === 'ticket' ? <Ticket id={place.id} /> : <Support header={(newTicket) => <Header action={newTicket} />} />}</main>
    </SocialProvider>
  );
}

function Header({ action }: { action: React.ReactNode }) {
  const text = useText();
  return (
    <div className="mb-6 flex items-end justify-between">
      <h1 className="font-display text-section font-semibold">{text('support.title')}</h1>
      {action}
    </div>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
    <Toaster theme="dark" />
  </StrictMode>,
);
