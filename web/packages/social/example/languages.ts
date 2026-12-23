// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { english, type Messages } from '@romevi/social';

/**
 * Some of the package's messages in Hebrew, as a language pack holds them: the rest is said in
 * English until it is translated. A right-to-left language, so the example also shows the mirrored panel.
 */
export const hebrew: Messages = {
  actions: { cancel: 'ביטול', close: 'סגירה' },
  times: { justNow: 'עכשיו', today: 'היום', yesterday: 'אתמול' },
  friends: { title: 'חברים', playing: 'משחקים', notPlaying: 'לא משחקים', requests: 'בקשות', groups: 'קבוצות', wantsToBeFriends: 'רוצה להיות חבר', search: 'חיפוש חברים', online: 'מחובר', messagePerson: 'הודעה אל {name}', join: 'הצטרפות אל {server}' },
  chat: { messagePlaceholder: 'הודעה אל {name}', back: 'חזרה לחברים', send: 'שליחה', people: { one: 'אדם אחד', two: 'שני אנשים', other: '{count} אנשים' } },
  support: { title: 'תמיכה', newTicket: 'פנייה חדשה', updated: 'עודכן {ago}', status: { open: 'פתוחה', answered: 'נענתה', closed: 'סגורה' } },
};

/** A pseudo-language for the tests: every English message in brackets, so a word left in the code shows. */
export function bracketed(messages: Messages = english): Messages {
  return Object.fromEntries(Object.entries(messages).map(([name, message]) => [name, typeof message === 'string' ? `[${message}]` : bracketed(message as Messages)]));
}
