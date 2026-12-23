// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Friends, messages and support, for every ROME VI app that shows them: the portal, the launcher
// and the overlay in the game. The host brings its calls, its language and where things lead
// (`SocialHost`); see README.md.
export type { ChatToken, ConversationView, Friend, Friends, Person, Profile, ProfileAsset, ProfileServer, Relation, ReportKind, SocialApi, Ticket, TicketDetail, TicketMessage } from './api';
export { useChat, useUnreadMessages } from './chat/context';
export type { ChatClient } from './chat/stream';
export { isClientError, isRequestFailure, sentence, type RequestFailure } from './errors';
export { FriendsButton, FriendsRail, loadFriendsPanel } from './friends/rail';
export { PlaceLink, SocialProvider, useSocial, type Me, type Place, type SocialHost } from './host';
export { english } from './messages';
export { ProfileButtons, useProfileActions } from './people/profile-actions';
export { UserName } from './people/user-name';
export { createQueryClient, socialKeys, ticketsChanged, useFriends, useIncomingCount, useProfile, useTicket, useTickets } from './queries';
export { REASONS, reasonLabel } from './reports/reasons';
export { ReportDialog } from './reports/report-dialog';
export { englishText, translator, useText, type Messages, type Plural, type SocialKey, type Text, type TextValues } from './text';
