// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * Flag pictures of every country a server can name (its region, ISO 3166-1 two-letter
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
  const upper = code.trim().toUpperCase();
  if (!/^[A-Z]{2}$/.test(upper)) return null;
  if (names === undefined) {
    try {
      names = new Intl.DisplayNames(['en'], { type: 'region', fallback: 'none' });
    } catch {
      names = null;
    }
  }
  return names?.of(upper) ?? (upper === 'XK' ? 'Kosovo' : upper);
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

/**
 * The countries a server's owner can choose: ISO 3166-1 alpha-2 and XK (Kosovo), the same list as
 * the API's `server_page::COUNTRIES`.
 */
export const COUNTRIES: readonly string[] = `
  AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE
  BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD
  CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM
  DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF
  GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU
  ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN
  KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME
  MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA
  NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM
  PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI
  SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK
  TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI
  VN VU WF WS XK YE YT ZA ZM ZW
`.trim().split(/\s+/);

/** The countries sorted by their English names, for a picker. */
export function countriesByName(): { code: string; name: string }[] {
  return COUNTRIES.map((code) => ({ code, name: countryName(code) ?? code })).sort((a, b) => a.name.localeCompare(b.name, 'en'));
}
