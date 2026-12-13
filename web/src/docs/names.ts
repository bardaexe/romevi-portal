/* Addresses of the docs, shared by the build (web/docs-build) and the pages. */

/** Keeps the characters names are made of readable in the address. */
export function encodeName(name: string) {
  return encodeURIComponent(name).replace(/%3A/gi, ':').replace(/%40/g, '@');
}

/** `ref:function/Citizen.Wait` → `/docs/reference/function/Citizen.Wait`; natives → `/docs/natives/<NAME>`. */
export function refUrl(id: string): string {
  const [kind, ...rest] = id.slice(4).split('/');
  const name = encodeName(rest.join('/'));
  return kind === 'native' ? `/docs/natives/${name}` : `/docs/reference/${kind}/${name}`;
}

/** FiveM's spelling of a native's name, as scripts may write it. */
export function pascalOf(name: string) {
  return name
    .replace(/^_+/, '')
    .split('_')
    .filter(Boolean)
    .map((p) => p[0]!.toUpperCase() + p.slice(1).toLowerCase())
    .join('');
}

/** A catalog entry's address part: its name, or its key when it has no name. */
export function catalogSlug(e: { name: string | null; hash: string }) {
  return encodeName(e.name ?? e.hash);
}
