import { describe, expect, it } from 'vitest';
import { ago, bytes, device, limit, price } from './format';
import { overUdp, reach } from './reachable';
import { emailError, passwordError, usernameError } from './validate';

describe('format', () => {
  it('sizes', () => {
    expect(bytes(0)).toBe('0 B');
    expect(bytes(1536)).toBe('1.50 KB');
    expect(bytes(26_214_400)).toBe('25.0 MB');
  });
  it('relative times', () => {
    const now = Date.parse('2026-01-01T12:00:00Z');
    expect(ago('2026-01-01T11:59:58Z', now)).toBe('just now');
    expect(ago('2026-01-01T11:55:00Z', now)).toBe('5 minutes ago');
    expect(ago(null, now)).toBe('—');
  });
  it('plan copy', () => {
    expect(limit(1, 'servers')).toBe('1 server');
    expect(limit(3, 'servers')).toBe('3 servers');
    expect(limit(null, 'servers')).toBe('Unlimited servers');
    expect(price(0)).toBe('Free');
    expect(price(999)).toBe('$9.99');
  });
  it('devices', () => {
    expect(device('Mozilla/5.0 (Windows NT 10.0) AppleWebKit Chrome/140 Safari/537')).toBe('Chrome on Windows');
    expect(device(null)).toBe('Unknown device');
  });
});

describe('validation matches the API', () => {
  it('usernames', () => {
    expect(usernameError('dorb1201')).toBeNull();
    expect(usernameError('ab')).not.toBeNull();
    expect(usernameError('has space')).not.toBeNull();
  });
  it('emails', () => {
    expect(emailError('someone@example.com')).toBeNull();
    expect(emailError('plain')).not.toBeNull();
  });
  it('passwords', () => {
    expect(passwordError('correct horse battery', 'dorb')).toBeNull();
    expect(passwordError('short', 'x')).toMatch(/more characters/);
    expect(passwordError('dorb1201-is-me', 'dorb1201')).toMatch(/username/);
  });
});

describe('server pages', () => {
  it('only web addresses become links', async () => {
    const { webLink } = await import('./regions');
    expect(webLink('https://discord.gg/abc')).toBe('https://discord.gg/abc');
    expect(webLink('http://example.com/rules')).toBe('http://example.com/rules');
    for (const unsafe of ['javascript:alert(1)', 'JaVaScRiPt:alert(1)', 'data:text/html,<script>alert(1)</script>', '//evil.example', 'discord.gg/abc', ' https:alert(1)', 'vbscript:x']) {
      expect(webLink(unsafe), unsafe).toBeNull();
    }
  });

  it('a region is a country, named in English with its flag', async () => {
    const { countryName, flagUrl } = await import('./regions');
    expect(countryName('DE')).toBe('Germany');
    expect(countryName('br')).toBe('Brazil');
    expect(countryName('XK')).toBe('Kosovo');
    for (const none of ['', 'eu-west', 'D', '<b>']) expect(countryName(none), none).toBeNull();
    expect(flagUrl('de')).toMatch(/DE\.svg/);
    expect(flagUrl('ZZ')).toBeNull();
  });
});

describe('reachability', () => {
  it('online servers the portal could not reach say so', () => {
    expect(reach({ online: false, reachable: false, probe_error: null })).toBe('offline');
    expect(reach({ online: false, reachable: false, probe_error: 'refused' })).toBe('offline');
    expect(reach({ online: true, reachable: false, probe_error: null })).toBe('checking');
    expect(reach({ online: true, reachable: false, probe_error: 'timed out' })).toBe('unreachable');
    expect(reach({ online: true, reachable: true, probe_error: null })).toBe('reachable');
    expect(reach({ online: true, reachable: true, probe_error: 'timed out' })).toBe('reachable');
  });
  it('protocol 17 and later are reached over UDP', () => {
    expect(overUdp('17')).toBe(true);
    expect(overUdp('18')).toBe(true);
    expect(overUdp('16')).toBe(false);
    expect(overUdp('1.0.0')).toBe(false);
    expect(overUdp('')).toBe(false);
    expect(overUdp(null)).toBe(false);
  });
});

describe('profile sharing', () => {
  it('says what a server gets and may not ask for again', async () => {
    const { PROFILE_FIELDS, shareSummary } = await import('./sharing');
    expect(PROFILE_FIELDS.map(([f]) => f)).toEqual(['avatar', 'username', 'nickname', 'email', 'about']);
    expect(shareSummary({})).toBe('Gets nothing from your profile.');
    expect(shareSummary({ nickname: 'shared' })).toBe('Gets your nickname.');
    expect(shareSummary({ email: 'shared', avatar: 'shared', about: 'refused' })).toBe('Gets your picture and email address.');
    expect(shareSummary({ nickname: 'shared', avatar: 'never', email: 'never', about: 'never' })).toBe(
      "Gets your nickname. Won't ask again for your picture, email address and about text.",
    );
    expect(shareSummary({ username: 'refused', about: 'never' })).toBe("Gets nothing from your profile. Won't ask again for your about text.");
  });
});
