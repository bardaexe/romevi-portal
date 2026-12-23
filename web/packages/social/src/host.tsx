// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { QueryClientProvider, type QueryClient } from '@tanstack/react-query';
import { createContext, useContext, type ComponentProps, type ReactNode } from 'react';
import type { Friend, SocialApi } from './api';
import { ChatProvider } from './chat/context';
import type { ChatClient } from './chat/stream';
import { classNames } from './lib/class-names';
import { englishText, TextContext, type Text } from './text';

/** Somewhere a name, a server or a ticket leads. */
export type Place =
  | { kind: 'profile'; /** Their id or username. */ user: string }
  | { kind: 'server'; id: string }
  | { kind: 'ticket'; id: string }
  /** The list of tickets: yours, or the queue staff answer. */
  | { kind: 'tickets'; queue: boolean };

/** Who is signed in. */
export interface Me {
  id: string;
  username: string;
  /** Answers other people's tickets here (the portal's staff; never in the launcher). */
  staff: boolean;
}

/** What differs between the apps that show friends, messages and support. */
export interface SocialHost {
  /** Null while signed out: messages are then not connected. */
  me: Me | null;
  api: SocialApi;
  /** Goes to a place (the portal's page, the launcher's view). */
  open: (place: Place) => void;
  /** The place's address, where places have one: names are then true links. */
  address?: (place: Place) => string;
  /** Joins the server a friend plays on. Without it their row has no Join button. */
  joinFriend?: (friend: Friend) => Promise<void> | void;
  /** The package's words in the player's language; English without it. */
  text?: Text;
  /** The language dates and times are written in; without it, English and the browser's own. */
  locale?: string;
  /** Makes the connection messages come over, in the shapes of Stream's client. Without it, messages are off. */
  chatClient?: (apiKey: string) => Promise<ChatClient>;
}

const SocialContext = createContext<SocialHost | null>(null);

export function useSocial(): SocialHost {
  const host = useContext(SocialContext);
  if (!host) throw new Error('useSocial outside SocialProvider');
  return host;
}

/**
 * Around everything that shows friends, messages or support. `queryClient` is for a host that
 * has no TanStack Query of its own (made once, with `createQueryClient`).
 */
export function SocialProvider({ host, queryClient, children }: { host: SocialHost; queryClient?: QueryClient; children: ReactNode }) {
  const content = (
    <SocialContext.Provider value={host}>
      <TextContext.Provider value={host.text ?? englishText}>{host.me ? <ChatProvider userId={host.me.id}>{children}</ChatProvider> : children}</TextContext.Provider>
    </SocialContext.Provider>
  );
  return queryClient ? <QueryClientProvider client={queryClient}>{content}</QueryClientProvider> : content;
}

/** The main mouse button without a modifier: anything else is the browser's (a new tab, a menu). */
const MAIN_BUTTON = 0;

/** A link to a place: with an address where the host has them, else a control that opens it. */
export function PlaceLink({ place, className, onClick, ...props }: { place: Place } & Omit<ComponentProps<'a'>, 'href'>) {
  const { open, address } = useSocial();
  const href = address?.(place);
  const reachable = href === undefined ? { role: 'link', tabIndex: 0 } : { href };
  return (
    <a
      {...reachable}
      {...props}
      className={classNames(href === undefined && 'cursor-pointer', className)}
      onClick={(e) => {
        onClick?.(e);
        if (e.defaultPrevented || e.button !== MAIN_BUTTON || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        open(place);
      }}
      onKeyDown={(e) => {
        props.onKeyDown?.(e);
        if (href === undefined && e.key === 'Enter' && !e.defaultPrevented) open(place);
      }}
    />
  );
}
