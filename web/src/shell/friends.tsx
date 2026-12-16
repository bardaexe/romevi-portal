// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Dialog } from '@base-ui/react/dialog';
import { Users } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useLocation } from 'react-router';
import { cn } from '@/lib/cn';
import { useChat, useUnreadMessages } from '@/features/chat';
import { FriendsPanel, useIncomingCount } from '@/features/friends';

/** Wide screens: the friends list down the right edge, the sidebar's mirror. */
export function FriendsRail() {
  return (
    <aside aria-label="Friends" className="fixed top-16 right-0 bottom-0 hidden w-[clamp(248px,20vw,288px)] flex-col border-l border-line xl:flex">
      <FriendsPanel className="h-full" />
    </aside>
  );
}

/** Narrower screens: a button that opens the friends list from the right, with a dot for requests. */
export function FriendsButton({ className, touch }: { className?: string; touch?: boolean }) {
  const [open, setOpen] = useState(false);
  const incoming = useIncomingCount();
  const unread = useUnreadMessages();
  const { shown } = useChat();
  const location = useLocation();
  useEffect(() => setOpen(false), [location.pathname]);
  // A conversation opened from elsewhere (a profile's Message button) shows here when there is no rail.
  useEffect(() => {
    if (shown && !window.matchMedia('(min-width: 1280px)').matches) setOpen(true);
  }, [shown]);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger
        className={cn('pressable relative grid cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg', touch ? 'size-11' : 'size-9', className)}
        aria-label={incoming ? `Friends, ${incoming} ${incoming === 1 ? 'request' : 'requests'}` : unread ? `Friends, ${unread} unread ${unread === 1 ? 'message' : 'messages'}` : 'Friends'}
      >
        <Users className="size-5" strokeWidth={1.75} />
        {incoming + unread > 0 && <span aria-hidden className={cn('absolute size-2 rounded-full bg-accent ring-2 ring-page', touch ? 'top-2.5 right-2.5' : 'top-1.5 right-1.5')} />}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
        <Dialog.Popup className="sheet-motion-right fixed inset-y-0 right-0 z-50 flex w-[min(300px,88vw)] flex-col border-l border-line bg-ground pt-[env(safe-area-inset-top)] pr-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] focus:outline-none">
          <Dialog.Title className="sr-only">Friends</Dialog.Title>
          <FriendsPanel className="h-full" onClose={() => setOpen(false)} />
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
