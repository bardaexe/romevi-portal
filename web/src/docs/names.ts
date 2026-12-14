/* Addresses of the docs, shared by the build (web/docs-build) and the pages. */

/** Keeps the characters names are made of readable in the address. */
export function encodeName(name: string) {
  return encodeURIComponent(name).replace(/%3A/gi, ':').replace(/%40/g, '@');
}

/** The kinds of id that are members of a class, and live on the class's page. */
export const MEMBER_KINDS = ['property', 'function', 'method', 'hook'] as const;
export type MemberKind = (typeof MEMBER_KINDS)[number];

export function isMemberKind(kind: string): kind is MemberKind {
  return (MEMBER_KINDS as readonly string[]).includes(kind);
}

/** The page's `Nui` object is described on the `Nui` group's page. */
export const PAGE_OBJECT_CLASS = 'Nui';

/**
 * A member's id split up: `ref:method/Player:GetHealth` → Player, GetHealth;
 * `ref:function/Nui.Send@ingame` → Nui, Send, ingame. Undefined for anything else.
 */
export function memberOf(id: string): { kind: MemberKind; className: string; name: string; side: string | null } | undefined {
  const [kind, ...rest] = id.slice(4).split('/');
  if (!kind || !isMemberKind(kind)) return undefined;
  const full = rest.join('/');
  const at = full.indexOf('@');
  const path = at < 0 ? full : full.slice(0, at);
  const side = at < 0 ? null : full.slice(at + 1);
  const split = path.search(/[.:]/);
  if (split < 0) return undefined;
  return { kind, className: path.slice(0, split), name: path.slice(split + 1), side };
}

/** The anchor of a member on its class's page: `method-GetHealth`, `function-Send-ingame`, `page-call`. */
export function memberAnchor(kind: string, name: string, side?: string | null) {
  return `${kind}-${name}${side ? `-${side}` : ''}`;
}

/**
 * An id's address:
 * - a class: `/docs/reference/class/Player`;
 * - a member: its class's page and its anchor, `/docs/reference/class/Player#method-GetHealth`;
 * - a member of the page's object: `/docs/reference/class/Nui#page-call`;
 * - a native: `/docs/natives/<NAME>`;
 * - anything else: `/docs/reference/<kind>/<name>`.
 */
export function refUrl(id: string): string {
  const [kind, ...rest] = id.slice(4).split('/');
  const name = rest.join('/');
  if (kind === 'native') return `/docs/natives/${encodeName(name)}`;
  if (kind === 'page') return `/docs/reference/class/${PAGE_OBJECT_CLASS}#${memberAnchor('page', name)}`;
  const member = memberOf(id);
  if (member) return `/docs/reference/class/${encodeName(member.className)}#${memberAnchor(member.kind, member.name, member.side)}`;
  return `/docs/reference/${kind}/${encodeName(name)}`;
}

/** How an id is written in text: `Player:GetHealth`, `Nui.Send` (in a game), `GET_ENTITY_HEALTH`. */
export function refLabel(id: string): string {
  if (id.startsWith('ref:page/')) return `${PAGE_OBJECT_CLASS}.${id.slice(9)}`;
  return id.split('/').slice(1).join('/').replace(/@.*$/, '');
}

/**
 * The native's name in a query that may be written as a call, `Native.Entity.GET_ENTITY_HEALTH`
 * or `player.Native.Await.Entity.GET_ENTITY_HEALTH(player)`: the part after the last dot.
 */
export function nativeName(query: string) {
  const q = query.trim().replace(/\(.*$/, '');
  return q.includes('.') ? q.slice(q.lastIndexOf('.') + 1) : q;
}

/** A catalog entry's address part: its name, or its key when it has no name. */
export function catalogSlug(e: { name: string | null; hash: string }) {
  return encodeName(e.name ?? e.hash);
}
