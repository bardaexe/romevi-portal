/**
 * Flag pictures of every country a server can name (`set sv_region`, ISO 3166-1 two-letter
 * codes), from country-flag-icons. Each is its own small file that the browser fetches only when
 * a flag is on screen: nothing of them is in the page's script but their addresses. Pictures, not
 * emoji, since Windows draws flag emoji as two letters.
 */
const FLAGS = import.meta.glob<string>('/node_modules/country-flag-icons/3x2/??.svg', { query: '?no-inline', import: 'default', eager: true });

const flags = new Map<string, string>();
for (const [path, url] of Object.entries(FLAGS)) {
  const code = /\/([A-Z]{2})\.svg$/.exec(path)?.[1];
  if (code) flags.set(code, url);
}

let names: Intl.DisplayNames | null | undefined;

/** The country's English name (Germany for DE), or null when there is none to show. */
export function countryName(code: string): string | null {
  const c = code.trim().toUpperCase();
  if (!/^[A-Z]{2}$/.test(c)) return null;
  if (names === undefined) {
    try {
      names = new Intl.DisplayNames(['en'], { type: 'region', fallback: 'none' });
    } catch {
      names = null;
    }
  }
  return names?.of(c) ?? (c === 'XK' ? 'Kosovo' : c);
}

/** The address of the country's flag (3:2), or null when there is no flag for it. */
export function flagUrl(code: string): string | null {
  return flags.get(code.trim().toUpperCase()) ?? null;
}

/**
 * A detail's value as a link, only when it is a web address. Anything else (javascript:, data:,
 * a protocol-relative path) stays plain text: what a server owner writes can never run here.
 */
export function webLink(value: string): string | null {
  if (!/^https?:\/\//i.test(value.trim())) return null;
  try {
    const url = new URL(value.trim());
    return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
  } catch {
    return null;
  }
}
