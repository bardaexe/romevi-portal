// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Fragment } from 'react';
import { Avatar } from '@/ui/avatar';
import { Button } from '@/ui/button';
import { cn } from '@/lib/cn';
import { UserName } from '@/features/profiles';
import type { ChatMessage, ChatUser } from '../stream';

function clock(iso: string) {
  const d = new Date(iso);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  if (now.getTime() - d.getTime() < 6 * 86_400_000) return d.toLocaleDateString(undefined, { weekday: 'short' });
  return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

function dayLabel(iso: string) {
  const d = new Date(iso);
  const today = new Date();
  const yesterday = new Date(today.getTime() - 86_400_000);
  if (d.toDateString() === today.toDateString()) return 'Today';
  if (d.toDateString() === yesterday.toDateString()) return 'Yesterday';
  return d.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: d.getFullYear() === today.getFullYear() ? undefined : 'numeric' });
}

/** A conversation's messages, by day, with a button for earlier ones. */
export function Messages({
  messages,
  more,
  loadingOlder,
  onOlder,
  nameOf,
  pictureOf,
}: {
  messages: ChatMessage[];
  more: boolean;
  loadingOlder: boolean;
  onOlder: () => void;
  nameOf: (u: ChatUser) => string;
  pictureOf: (u: ChatUser) => string | null;
}) {
  return (
    <>
      {more && (
        <div className="flex justify-center pb-4">
          <Button size="sm" variant="ghost" loading={loadingOlder} onClick={onOlder}>
            Load earlier messages
          </Button>
        </div>
      )}
      {messages.length === 0 && <p className="pt-10 text-center text-secondary text-fg-3">No messages yet. Say hello.</p>}
      {messages.map((m, i) => {
        const prev = messages[i - 1];
        const newDay = !prev || new Date(prev.created_at).toDateString() !== new Date(m.created_at).toDateString();
        const joined = !newDay && prev && prev.user.id === m.user.id && new Date(m.created_at).getTime() - new Date(prev.created_at).getTime() < 5 * 60_000;
        return (
          <Fragment key={m.id}>
            {newDay && (
              <div className="flex items-center gap-3 py-3 text-caption text-fg-4">
                <span className="h-px flex-1 bg-line" />
                {dayLabel(m.created_at)}
                <span className="h-px flex-1 bg-line" />
              </div>
            )}
            <div className={cn('group flex gap-2.5 rounded-md px-1.5 hover:bg-fill-1', joined ? 'py-0.5' : 'mt-2 pt-1.5 pb-0.5')}>
              {joined ? (
                <span className="w-8 shrink-0 pt-0.5 text-right text-[10px] leading-5 text-fg-4 opacity-0 group-hover:opacity-100">
                  {new Date(m.created_at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}
                </span>
              ) : (
                <Avatar name={nameOf(m.user)} url={pictureOf(m.user)} className="size-8" />
              )}
              <div className="min-w-0 flex-1">
                {!joined && (
                  <div className="flex items-baseline gap-2">
                    <UserName user={m.user.id} className="text-body font-semibold text-fg">
                      {nameOf(m.user)}
                    </UserName>
                    <span className="text-caption text-fg-4">{clock(m.created_at)}</span>
                  </div>
                )}
                <p className="text-body whitespace-pre-wrap break-words text-fg-2">{m.text}</p>
              </div>
            </div>
          </Fragment>
        );
      })}
    </>
  );
}
