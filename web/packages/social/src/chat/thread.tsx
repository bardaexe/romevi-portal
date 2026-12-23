// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { ArrowLeft, MessageSquare, Settings2, Users } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Avatar } from '../ui/avatar';
import { Button } from '../ui/button';
import { Empty } from '../ui/empty';
import { Spinner } from '../ui/spinner';
import type { ConversationView, Person } from '../api';
import { toastFailure } from '../errors';
import { useSocial } from '../host';
import { UserName } from '../people/user-name';
import { useConversation } from '../queries';
import { useText } from '../text';
import { useChat } from './context';
import { title, type ChatUser } from './stream';
import { Composer } from './composer';
import { GroupSettings } from './group-settings';
import { Messages } from './messages';
import { useMessages } from './use-messages';

/** Scrolled this close to the bottom, the thread stays at the bottom as messages come in. */
const PINNED_WITHIN_PX = 80;

/*
 * A conversation, inside the friends list: opened from a friend's message button or a group in
 * the list, closed with the back arrow. Direct messages are with friends; a group's owner adds
 * friends to it.
 */

export function Thread({ id, onBack }: { id: string; onBack: () => void }) {
  const text = useText();
  const { api } = useSocial();
  const chat = useChat();
  const view = useConversation(id);
  const { messages, more, loadingOlder, older, add, scroller, pinned } = useMessages(id);
  const [settings, setSettings] = useState(false);
  const conversation = chat.conversations.find((candidate) => candidate.id === id);

  // The people in it, as the portal knows them: their names and pictures win over Stream's.
  const people = useMemo(() => {
    const map = new Map<string, Person>();
    for (const person of view.data?.members ?? []) map.set(person.id, person);
    return map;
  }, [view.data]);
  const nameOf = (user: ChatUser) => people.get(user.id)?.nickname ?? (user.name || text('person.someone'));
  const pictureOf = (user: ChatUser) => (people.has(user.id) ? people.get(user.id)!.avatar_url : user.image);

  const send = useMutation({
    mutationFn: (written: string) => api.sendMessage(id, written),
    onSuccess: (sent, written) => {
      if (!chat.me) return;
      const mine = people.get(chat.me);
      add({ id: sent.id, text: written.trim(), user: { id: chat.me, name: mine?.nickname ?? text('person.you'), image: mine?.avatar_url ?? null }, created_at: new Date().toISOString(), type: 'regular' });
    },
    onError: (error) => {
      toastFailure(text)(error);
      void view.refetch();
    },
  });

  if (view.isError) return <NotFound onBack={onBack} />;

  const loaded = view.data;
  const heading = loaded ? (loaded.kind === 'group' ? loaded.name ?? text('chat.group') : loaded.members.find((member) => member.id !== chat.me)?.nickname ?? text('chat.conversation')) : conversation ? title(conversation, chat.me, text) : '';

  return (
    <>
      <ThreadHeader view={loaded} me={chat.me} heading={heading} onBack={onBack} onSettings={() => setSettings(true)} />

      <div
        ref={scroller}
        onScroll={(e) => {
          const element = e.currentTarget;
          pinned.current = element.scrollHeight - element.scrollTop - element.clientHeight < PINNED_WITHIN_PX;
        }}
        className="min-h-0 flex-1 overflow-y-auto px-1.5 py-3"
        aria-live="polite"
      >
        {messages === null ? (
          <div className="grid h-full place-items-center text-accent">
            <Spinner className="size-4" />
          </div>
        ) : (
          <Messages messages={messages} more={more} loadingOlder={loadingOlder} onOlder={() => void older()} nameOf={nameOf} pictureOf={pictureOf} />
        )}
      </div>

      {loaded && !loaded.can_send ? (
        <p className="shrink-0 border-t border-line px-4 py-3 text-secondary text-fg-3">
          {text(loaded.reason === 'not_friends' ? 'chat.notFriends' : 'chat.cannotMessage', { name: heading })}
        </p>
      ) : (
        <Composer disabled={!loaded} sending={send.isPending} onSend={(written) => send.mutateAsync(written).then(() => true, () => false)} placeholder={text('chat.messagePlaceholder', { name: heading })} />
      )}

      {loaded?.kind === 'group' && <GroupSettings view={loaded} open={settings} onClose={() => setSettings(false)} />}
    </>
  );
}

/** The thread's top: back, who it is with (or the group), and the group's settings. */
function ThreadHeader({ view, me, heading, onBack, onSettings }: { view: ConversationView | undefined; me: string | null; heading: string; onBack: () => void; onSettings: () => void }) {
  const text = useText();
  const other = view?.kind === 'direct' ? view.members.find((member) => member.id !== me) : undefined;
  return (
    <header className="flex h-[56px] shrink-0 items-center gap-2 border-b border-line pe-2 ps-1.5">
      <Button size="icon-sm" variant="ghost" aria-label={text('chat.back')} onClick={onBack}>
        <ArrowLeft className="rtl:rotate-180" />
      </Button>
      {other ? (
        <Avatar name={other.nickname} url={other.avatar_url} className="size-8" />
      ) : (
        <span className="grid size-8 shrink-0 place-items-center rounded-md bg-accent-soft text-accent-fg">
          <Users className="size-4" />
        </span>
      )}
      <div className="min-w-0 flex-1">
        <div className="truncate text-body font-semibold text-fg">{other ? <UserName user={other.id}>{other.nickname}</UserName> : heading}</div>
        <div className="truncate text-caption text-fg-3">{other ? <bdi>@{other.username}</bdi> : view ? text('chat.people', { count: view.members.length }) : ''}</div>
      </div>
      {view?.kind === 'group' && (
        <Button size="icon-sm" variant="ghost" aria-label={text('chat.settings')} onClick={onSettings}>
          <Settings2 />
        </Button>
      )}
    </header>
  );
}

/** A conversation that is gone, or that you are no longer in. */
function NotFound({ onBack }: { onBack: () => void }) {
  const text = useText();
  return (
    <div className="flex flex-1 flex-col">
      <header className="flex h-[52px] shrink-0 items-center px-2">
        <Button size="icon-sm" variant="ghost" aria-label={text('chat.back')} onClick={onBack}>
          <ArrowLeft className="rtl:rotate-180" />
        </Button>
      </header>
      <div className="grid flex-1 place-items-center p-6">
        <Empty icon={MessageSquare} title={text('chat.notFound')}>
          {text('chat.notFoundText')}
        </Empty>
      </div>
    </div>
  );
}
