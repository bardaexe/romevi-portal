# @romevi/social

Friends, messages and support, as the ROME VI portal shows them. The portal, the launcher and the
overlay in the game build from this one source, so a conversation looks and behaves the same in all
three. It is TypeScript source without a build step: the app that uses it compiles it.

License: `LicenseRef-ROMEVI-1.0` (the repository's `LICENSE`). No GPL code goes in here.

## What it shows

| From | |
| --- | --- |
| `@romevi/social` | `SocialProvider`, `FriendsRail` and `FriendsButton` (the friends list, with a conversation in its place when one is open), `UserName`, `ProfileButtons`, `ReportDialog`, and the hooks (`useChat`, `useUnreadMessages`, `useIncomingCount`, `useFriends`, `useTickets`, ...) |
| `@romevi/social/support` | `Support` (your tickets and the form for a new one), `Ticket`, `TicketList` |
| `@romevi/social/profile` | `ProfileView`: someone's whole profile, with what you can do about them |
| `@romevi/social/ui/*` | The building blocks (button, dialog, avatar, ...) |

`useChat().show(id)` opens a conversation in the list from anywhere.

## What the host brings

`SocialProvider` takes a `SocialHost` (`src/host.tsx`):

| Field | |
| --- | --- |
| `me` | Who is signed in, or null. Messages connect once there is someone |
| `api` | The calls (`SocialApi`, `src/api.ts`), each with the answer of the portal's API (`docs/api.md`). A refused call throws an `Error` with the API's `status`, `code` and message; `status` 503 from `chatToken` means messages are off. Picture addresses in the answers must load in the host's page: a launcher puts the portal's origin in front of a path |
| `open(place)` | Shows a profile, a server, a ticket or the list of tickets |
| `address(place)` | Optional: the place's address. Names are then true links |
| `joinFriend(friend)` | Optional: joins the server a friend plays on. Their row then has a Join button |
| `text(key, values)` | Optional: the package's words in the player's language |
| `locale` | Optional: the language of dates and times |
| `chatClient(apiKey)` | The connection messages come over, in the shapes of Stream's client (`ChatClient`, `src/chat/stream.ts`). Without it, messages are off |

The host object may be made anew at any time; the connection stays.

The package holds no client of Stream's: its licence is Stream's own, and the launcher and the overlay
hold GPL code. The portal's website passes Stream's in; the launcher passes one over the portal's API.

A host without TanStack Query of its own gives `SocialProvider` a `queryClient` made once with
`createQueryClient(text)`. A host that has one makes it with the same function, so that lists are refetched and
failures shown the same way. It also mounts sonner's `Toaster`.

### Styles

The package has no CSS. It is written with Tailwind 4 classes over the names in `styles.json`: the
tokens (`--color-*`, `--text-*`, ...), the utilities (`glass`, `pressable`, ...) and two
pictures at the host's root. The host's stylesheet defines them (the portal's `web/src/index.css`)
and makes Tailwind read the package:

```css
@source '../node_modules/@romevi/social/src';
```

A name the package uses and a host lacks is added to that host, never renamed here.

### Languages

`src/messages.ts` is the English (`@romevi/social/messages`, for a host that wants the words alone). Messages are strings with `{name}` places, or plural forms by
`count`. A host with language packs puts `english` in its own English messages under a name of its
choice and passes a `text` that looks there:

```ts
text: (key, values) => t(`social.${key}`, values)
```

`translator(locale, messages)` does it for a host without a translator. The layout follows the page's
direction (`dir`).

## Installing it from another repository

```json
"@romevi/social": "github:<owner>/romevi-portal#<commit>&path:/web/packages/social"
```

## The example

`npm run social:example` in `web/` runs `example/`: a small host that is not the portal, with made-up
people in memory (`example/memory.ts`), no addresses, and a switch to a right-to-left language. Its stylesheet
holds only what `styles.json` names. `test/` runs the package in such a host.
