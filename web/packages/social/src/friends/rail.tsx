// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Dialog } from '@base-ui/react/dialog';
import { Users } from 'lucide-react';
import { lazy, Suspense, useEffect, useRef, useState, type ComponentProps } from 'react';
import { Spinner } from '../ui/spinner';
import { classNames } from '../lib/class-names';
import { useMedia } from '../lib/use-media';
import { useChat, useUnreadMessages } from '../chat/context';
import { useIncomingCount } from '../queries';
import { useText } from '../text';

/** Without requestIdleCallback (Safari): how long after the page settles the friends panel loads. */
const PRELOAD_DELAY_MS = 2000;

/** Loads the friends list and messages: the first time they are shown, or earlier when the page is idle. */
export const loadFriendsPanel = () => import('./friends-panel');

/** The friends list, with messages in its place when a conversation is open. */
const FriendsPanel = lazy(() => loadFriendsPanel().then((loaded) => ({ default: loaded.FriendsPanel })));

/** The friends list once its code is in; a spinner until then. */
function Panel(props: ComponentProps<typeof FriendsPanel>) {
  return (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center text-accent">
          <Spinner className="size-4" />
        </div>
      }
    >
      <FriendsPanel {...props} />
    </Suspense>
  );
}

/**
 * The friends list beside the page, on the trailing edge. `className` places it and says from which
 * width it is there; `media` is that width as a media query: narrower, the list is not made at
 * all. Its code loads when the page is idle, so the friends button opens it at once.
 */
export function FriendsRail({ className, media }: { className?: string; media: string }) {
  const text = useText();
  const wide = useMedia(media);
  useEffect(() => {
    // Safari has no requestIdleCallback: a moment after the page settles does as well.
    const idle = window.requestIdleCallback as typeof window.requestIdleCallback | undefined;
    if (idle) {
      const id = idle(() => void loadFriendsPanel());
      return () => window.cancelIdleCallback(id);
    }
    const id = window.setTimeout(() => void loadFriendsPanel(), PRELOAD_DELAY_MS);
    return () => window.clearTimeout(id);
  }, []);
  return (
    <aside aria-label={text('friends.title')} className={classNames('flex-col border-s border-line', className)}>
      {wide && <Panel className="h-full" />}
    </aside>
  );
}

/** The button's name for screen readers: what waits, requests first. */
function useButtonLabel(incoming: number, unread: number) {
  const text = useText();
  if (incoming) return text('friends.buttonRequests', { count: incoming });
  return unread ? text('friends.buttonUnread', { count: unread }) : text('friends.title');
}

/**
 * Where there is no rail: a button that opens the friends list from the trailing edge, with a
 * dot for requests and unread messages. `railMedia` is the rail's media query (`FriendsRail`), and
 * the list closes when `page`, where the person is, changes.
 */
export function FriendsButton({ className, touch, railMedia, page }: { className?: string; touch?: boolean; railMedia: string; page: string }) {
  const text = useText();
  const [open, setOpen] = useState(false);
  const incoming = useIncomingCount();
  const unread = useUnreadMessages();
  const { shown } = useChat();
  const trigger = useRef<HTMLButtonElement>(null);
  useEffect(() => setOpen(false), [page]);
  // A conversation opened from elsewhere (a profile's Message button) shows here when there is no rail.
  // A page may hold several of these buttons, one per width (the portal's two bars): only the one
  // that is on screen opens its list.
  useEffect(() => {
    if (shown && !window.matchMedia(railMedia).matches && trigger.current?.getClientRects().length) setOpen(true);
  }, [shown, railMedia]);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger
        ref={trigger}
        className={classNames('pressable relative grid cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg', touch ? 'size-11' : 'size-9', className)}
        aria-label={useButtonLabel(incoming, unread)}
      >
        <Users className="size-5" strokeWidth={1.75} />
        {incoming + unread > 0 && <span aria-hidden className={classNames('absolute size-2 rounded-full bg-accent ring-2 ring-page', touch ? 'top-2.5 end-2.5' : 'top-1.5 end-1.5')} />}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
        <Dialog.Popup className="sheet-motion-right fixed inset-y-0 end-0 z-50 flex w-[min(300px,88vw)] flex-col border-s border-line bg-ground pt-[env(safe-area-inset-top)] pe-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] focus:outline-none">
          <Dialog.Title className="sr-only">{text('friends.title')}</Dialog.Title>
          <Panel className="h-full" onClose={() => setOpen(false)} />
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
