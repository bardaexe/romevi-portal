// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Fragment } from 'react';
import { Avatar } from '../ui/avatar';
import { Button } from '../ui/button';
import { classNames } from '../lib/class-names';
import { useSocial } from '../host';
import { UserName } from '../people/user-name';
import { useText, type Text } from '../text';
import type { ChatMessage, ChatUser } from './stream';

const DAY_MS = 86_400_000;
/** A message from the last days shows its weekday; an older one, its date. */
const WEEKDAY_DAYS = 6;
/** Messages from one person this close together share one header. */
const JOIN_WITHIN_MS = 5 * 60_000;

function clock(iso: string, locale?: string) {
  const date = new Date(iso);
  const now = new Date();
  if (date.toDateString() === now.toDateString()) return date.toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' });
  if (now.getTime() - date.getTime() < WEEKDAY_DAYS * DAY_MS) return date.toLocaleDateString(locale, { weekday: 'short' });
  return date.toLocaleDateString(locale, { day: 'numeric', month: 'short' });
}

function dayLabel(iso: string, text: Text, locale?: string) {
  const date = new Date(iso);
  const today = new Date();
  const yesterday = new Date(today.getTime() - DAY_MS);
  if (date.toDateString() === today.toDateString()) return text('times.today');
  if (date.toDateString() === yesterday.toDateString()) return text('times.yesterday');
  return date.toLocaleDateString(locale, { weekday: 'long', day: 'numeric', month: 'long', year: date.getFullYear() === today.getFullYear() ? undefined : 'numeric' });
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
  nameOf: (user: ChatUser) => string;
  pictureOf: (user: ChatUser) => string | null;
}) {
  const text = useText();
  const { locale } = useSocial();
  return (
    <>
      {more && (
        <div className="flex justify-center pb-4">
          <Button size="sm" variant="ghost" loading={loadingOlder} onClick={onOlder}>
            {text('chat.earlier')}
          </Button>
        </div>
      )}
      {messages.length === 0 && <p className="pt-10 text-center text-secondary text-fg-3">{text('chat.empty')}</p>}
      {messages.map((message, i) => {
        const previous = messages[i - 1];
        const newDay = !previous || new Date(previous.created_at).toDateString() !== new Date(message.created_at).toDateString();
        const joined = !newDay && previous && previous.user.id === message.user.id && new Date(message.created_at).getTime() - new Date(previous.created_at).getTime() < JOIN_WITHIN_MS;
        return (
          <Fragment key={message.id}>
            {newDay && (
              <div className="flex items-center gap-3 py-3 text-caption text-fg-4">
                <span className="h-px flex-1 bg-line" />
                {dayLabel(message.created_at, text, locale)}
                <span className="h-px flex-1 bg-line" />
              </div>
            )}
            <div className={classNames('group flex gap-2.5 rounded-md px-1.5 hover:bg-fill-1', joined ? 'py-0.5' : 'mt-2 pt-1.5 pb-0.5')}>
              {joined ? (
                <span className="w-8 shrink-0 pt-0.5 text-end text-[10px] leading-5 text-fg-4 opacity-0 group-hover:opacity-100">
                  {new Date(message.created_at).toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' })}
                </span>
              ) : (
                <Avatar name={nameOf(message.user)} url={pictureOf(message.user)} className="size-8" />
              )}
              <div className="min-w-0 flex-1">
                {!joined && (
                  <div className="flex items-baseline gap-2">
                    <UserName user={message.user.id} className="text-body font-semibold text-fg">
                      {nameOf(message.user)}
                    </UserName>
                    <span className="text-caption text-fg-4">{clock(message.created_at, locale)}</span>
                  </div>
                )}
                <p className="text-body whitespace-pre-wrap break-words text-fg-2 select-text rtl:[unicode-bidi:plaintext]">{message.text}</p>
              </div>
            </div>
          </Fragment>
        );
      })}
    </>
  );
}
