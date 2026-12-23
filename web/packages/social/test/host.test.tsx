// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The package in a host that is not the portal: no addresses, another language, calls and live
// messages from memory (example/memory.ts), as the launcher and the in-game overlay bring them.
import { createQueryClient, FriendsButton, FriendsRail, SocialProvider, translator, useChat, type Place, type SocialHost } from '@romevi/social';
import { ProfileView } from '@romevi/social/profile';
import { Support, Ticket } from '@romevi/social/support';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeAll, expect, it, vi } from 'vitest';
import { bracketed } from '../example/languages';
import { mara, MemoryFailure, memoryPortal, you } from '../example/memory';

/** The panel's code loads on first use; a busy machine takes a while. */
const LOADING = { timeout: 20_000 };
const TEST_TIMEOUT_MS = 30_000;

/** A window wide enough for the rail. */
function stubWideWindow() {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: true, media: query, addEventListener() {}, removeEventListener() {} }));
}
beforeAll(stubWideWindow);
afterEach(cleanup);

function start(content: ReactNode, more: Partial<SocialHost> = {}) {
  const portal = memoryPortal();
  const opened: Place[] = [];
  const queryClient = createQueryClient();
  const made = () => ({ me: { id: you.id, username: you.username, staff: false }, api: portal.api, chatClient: portal.chatClient, open: (place: Place) => void opened.push(place), ...more });
  const tree = () => (
    <SocialProvider host={made()} queryClient={queryClient}>
      {content}
    </SocialProvider>
  );
  const view = render(tree());
  return { portal, opened, again: () => view.rerender(tree()) };
}

const rail = <FriendsRail media="(min-width: 1px)" />;
const button = (name: string | RegExp) => screen.findByRole('button', { name }, LOADING);

it(
  'a conversation opens in the list, sends, and hears new messages at once',
  async () => {
    const { portal, again } = start(rail);
    fireEvent.click(await button('Message Mara'));
    expect(await screen.findByText('After eight')).toBeTruthy();
    act(() => void portal.say('with-mara', mara, 'Live!'));
    expect(await screen.findByText('Live!')).toBeTruthy();

    const box = screen.getByRole('textbox', { name: 'Message Mara' });
    fireEvent.change(box, { target: { value: '  On my way ' } });
    fireEvent.keyDown(box, { key: 'Enter' });
    expect(await screen.findByText('On my way')).toBeTruthy();
    await waitFor(() => expect((box as HTMLTextAreaElement).value).toBe(''));

    // A host object made anew (a new language, a new page) keeps the connection.
    again();
    act(() => void portal.say('with-mara', mara, 'Still here'));
    expect(await screen.findByText('Still here')).toBeTruthy();
    expect(portal.calls.filter((call) => call === 'chatToken')).toHaveLength(1);
  },
  TEST_TIMEOUT_MS,
);

it(
  'a conversation opened from elsewhere opens one list, of the button that is on screen',
  async () => {
    // As the portal's two bars: both are on the page, one of them hidden by its width.
    const onScreen = vi.spyOn(Element.prototype, 'getClientRects').mockImplementation(function (this: Element) {
      return (this.closest('[data-hidden]') ? [] : [{}]) as unknown as DOMRectList;
    });
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }));
    const Open = () => {
      const chat = useChat();
      return <button onClick={() => chat.show('with-mara')}>Write</button>;
    };
    const bar = <FriendsButton railMedia="(min-width: 1280px)" page="/" />;
    start(
      <>
        <div data-hidden>{bar}</div>
        <div>{bar}</div>
        <Open />
      </>,
    );
    fireEvent.click(await button('Write'));
    expect(await screen.findByText('After eight', undefined, LOADING)).toBeTruthy();
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    onScreen.mockRestore();
    stubWideWindow();
  },
  TEST_TIMEOUT_MS,
);

it(
  'a connection that failed is made again when the PC is back online',
  async () => {
    const memory = memoryPortal();
    let reachable = false;
    const api = { ...memory.api, chatToken: () => (reachable ? memory.api.chatToken() : Promise.reject(new MemoryFailure(0, 'offline', 'offline'))) };
    start(rail, { api, chatClient: memory.chatClient });
    await button('Actions for Mara');
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Message Mara' })).toBeNull());
    reachable = true;
    act(() => void window.dispatchEvent(new Event('online')));
    expect(await button('Message Mara')).toBeTruthy();
  },
  TEST_TIMEOUT_MS,
);

it(
  'a friend is joined where the host can, and names open its own views',
  async () => {
    const joined: string[] = [];
    const { opened } = start(rail, { joinFriend: (friend) => void joined.push(friend.server!.id) });
    fireEvent.click(await button('Join Vice Nights'));
    await waitFor(() => expect(joined).toEqual(['vice']));
    fireEvent.keyDown(screen.getByRole('link', { name: 'Mara' }), { key: 'Enter' });
    fireEvent.click(screen.getByRole('link', { name: /Vice Nights/ }));
    expect(opened).toEqual([
      { kind: 'profile', user: 'mara' },
      { kind: 'server', id: 'vice' },
    ]);
  },
  TEST_TIMEOUT_MS,
);

it(
  'without a way to join there is no such button, and with addresses names are links',
  async () => {
    start(rail, { address: (place) => `/${place.kind}` });
    await button('Message Mara');
    expect(screen.queryByRole('button', { name: /^Join/ })).toBeNull();
    expect(screen.getByRole('link', { name: 'Mara' }).getAttribute('href')).toBe('/profile');
  },
  TEST_TIMEOUT_MS,
);

it(
  'tickets are listed, opened and answered',
  async () => {
    const { opened } = start(<Support header={(newTicket) => newTicket} />);
    fireEvent.click(await screen.findByRole('link', { name: /Server will not start/ }));
    expect(opened).toEqual([{ kind: 'ticket', id: 't7' }]);
    cleanup();

    start(<Ticket id="t7" />);
    fireEvent.change(await screen.findByRole('textbox', { name: 'Reply' }), { target: { value: 'The newest' } });
    fireEvent.click(await button('Send reply'));
    expect(await screen.findByText('The newest')).toBeTruthy();
    fireEvent.click(await button('Close ticket'));
    expect(await screen.findByText('Closed')).toBeTruthy();
  },
  TEST_TIMEOUT_MS,
);

it(
  'a profile shows in the host, its servers open the host\'s own view',
  async () => {
    const { portal, opened } = start(<ProfileView user="mara" flag={(region) => <i>{region}</i>} />);
    expect(await screen.findByText('Racing most nights.')).toBeTruthy();
    fireEvent.click(await button('More for Mara'));
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Block' }));
    fireEvent.click(await button('Block'));
    await waitFor(() => expect(portal.calls).toContain('blockPerson'));
    fireEvent.click(await screen.findByRole('link', { name: /Vice Nights/ }));
    expect(opened).toEqual([{ kind: 'server', id: 'vice' }]);
    expect(screen.getByText('US')).toBeTruthy();
  },
  TEST_TIMEOUT_MS,
);

it(
  'every word comes from the host',
  async () => {
    // In the pseudo-language each message is in brackets: a word left in the code has none.
    const text = translator('en', bracketed());
    start(rail, { text });
    const list = await screen.findByRole('region', { name: '[Playing now]' }, LOADING);
    expect(within(list).getByText('[Playing]')).toBeTruthy();
    fireEvent.click(await button('[New group]'));
    const dialog = await screen.findByRole('dialog');
    const names = ['Mara', 'Lena', 'Omar', '@mara', '@lena', '@omar'];
    const written = [...dialog.querySelectorAll('*')].flatMap((element) => [...element.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE).map((node) => node.textContent!.trim()));
    const labels = [...dialog.querySelectorAll('[aria-label], [placeholder]')].flatMap((element) => [element.getAttribute('aria-label'), element.getAttribute('placeholder')]);
    const said = [...written, ...labels].filter((words): words is string => !!words && words !== '@' && !names.includes(words) && !names.includes(`@${words}`));
    expect(said.length).toBeGreaterThan(5);
    expect(said.filter((words) => !words.startsWith('['))).toEqual([]);
  },
  TEST_TIMEOUT_MS,
);
