// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createContext, useContext } from 'react';
import { english } from './messages';

/** A message's forms by number (`Intl.PluralRules`); a language gives the ones it has. */
export type Plural = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };

/** Messages by name, in groups. */
export interface Messages {
  readonly [name: string]: string | Plural | Messages;
}

/** Every dotted name in `Tree` that leads to a message. */
type Names<Tree> = {
  [Name in keyof Tree & string]: Tree[Name] extends string | { other: string } ? Name : `${Name}.${Names<Tree[Name]>}`;
}[keyof Tree & string];

/** Every message the package shows, such as `friends.title`. */
export type SocialKey = Names<typeof english>;

export type TextValues = Record<string, string | number>;

/** A message in the host's language, its `{name}` places filled in. */
export type Text = (key: SocialKey, values?: TextValues) => string;

function find(messages: Messages, key: string): string | Plural | undefined {
  let found: Messages[string] | undefined = messages;
  for (const name of key.split('.')) found = typeof found === 'object' ? (found as Messages)[name] : undefined;
  return typeof found === 'string' || typeof found?.other === 'string' ? (found as string | Plural) : undefined;
}

/**
 * A `Text` over a language's messages. What the language leaves out is said in English. For hosts
 * without a translator of their own, and for tests.
 */
export function translator(locale: string, messages: Messages): Text {
  const plurals = new Intl.PluralRules(locale);
  return (key, values = {}) => {
    const message = find(messages, key) ?? find(english, key) ?? key;
    const text = typeof message === 'string' ? message : (message[plurals.select(Number(values.count ?? 0))] ?? message.other);
    return text.replace(/\{(\w+)\}/g, (place, name: string) => (name in values ? String(values[name]) : place));
  };
}

export const englishText: Text = translator('en', english);

/** The words of the building blocks: they are used outside a SocialProvider too, in English. */
export const TextContext = createContext<Text>(englishText);

export function useText(): Text {
  return useContext(TextContext);
}
