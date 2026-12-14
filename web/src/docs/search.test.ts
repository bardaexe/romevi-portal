import { describe, expect, it, vi } from 'vitest';
import { unpackNatives } from './data';
import { search } from './search';
import type { SearchDoc } from './types';
import { NATIVE_DOCUMENTED } from './types';

vi.mock('virtual:docs', () => ({ default: { home: {}, audiences: [], extra: [], classes: [], files: {} } }));

const docs: SearchDoc[] = [
  { t: 'Vehicles', u: '/docs/developers/vehicles', k: 'guide', s: 'Shared vehicles', x: 'Vehicle.Create makes one', a: 'developers' },
  { t: 'Open your ports', u: '/docs/owners/install#open-your-ports', k: 'section', s: 'Install and run a server', x: 'UDP 30120', a: 'owners' },
  { t: 'Player', u: '/docs/reference/class/Player', k: 'class', s: 'A player connected to the server.', x: '' },
  { t: 'Player:GetHealth', n: 'GetHealth', u: '/docs/reference/class/Player#method-GetHealth', k: 'method', s: 'Their health.', x: '' },
  { t: 'Ped:GetHealth', n: 'GetHealth', u: '/docs/reference/class/Ped#method-GetHealth', k: 'method', s: 'Its health.', x: '' },
  { t: 'Player:GetHealthy', n: 'GetHealthy', u: '/docs/reference/class/Player#method-GetHealthy', k: 'method', s: 'Not a real one: a longer name.', x: '' },
  { t: 'Player.OnDied', n: 'OnDied', u: '/docs/reference/class/Player#hook-OnDied', k: 'hook', s: 'They died.', x: '' },
  { t: 'Vehicle.Create', n: 'Create', u: '/docs/reference/class/Vehicle#function-Create', k: 'function', s: 'A new vehicle.', x: '' },
  { t: 'vehicle_weapon_tank', u: '/docs/catalog/weapons/vehicle_weapon_tank', k: 'weapon', s: 'Unarmed', x: '0x1' },
];
const natives = unpackNatives({
  domains: ['Entity'],
  confidences: ['traced'],
  rows: [
    ['GET_ENTITY_HEALTH', 0, '8E3222B7E1EC7AB9', 0, NATIVE_DOCUMENTED, ''],
    ['SET_ENTITY_HEALTH', 0, '742054EA53D89812', 0, 0, '_SET_ENTITY_HEALTH_OLD'],
  ],
}).rows;

describe('search', () => {
  it('finds a method by its full name and by its own name', () => {
    expect(search('Player:GetHealth', docs, natives)[0]!.url).toBe('/docs/reference/class/Player#method-GetHealth');
    // A dot finds it as well as a colon.
    expect(search('player.gethealth', docs, natives)[0]!.url).toBe('/docs/reference/class/Player#method-GetHealth');
    // The bare name: both classes' methods first, above a longer name that starts the same.
    const bare = search('GetHealth', docs, natives).map((r) => r.title);
    expect(bare.slice(0, 2).sort()).toEqual(['Ped:GetHealth', 'Player:GetHealth']);
    expect(bare.indexOf('Player:GetHealthy')).toBeGreaterThan(1);
    expect(search('OnDied', docs, natives)[0]!.url).toBe('/docs/reference/class/Player#hook-OnDied');
  });

  it('finds a class, and ranks the docs above the catalog', () => {
    expect(search('player', docs, natives)[0]!.url).toBe('/docs/reference/class/Player');
    expect(search('vehicle.create', docs, natives)[0]!.url).toBe('/docs/reference/class/Vehicle#function-Create');
    const v = search('vehicle', docs, natives).map((x) => x.kind);
    expect(v.indexOf('weapon')).toBeGreaterThan(v.indexOf('guide'));
  });

  it('finds natives by name, words, older names, a call and a hash', () => {
    expect(search('entity health', docs, natives).map((x) => x.title)).toEqual(['GET_ENTITY_HEALTH', 'SET_ENTITY_HEALTH']);
    expect(search('_SET_ENTITY_HEALTH_OLD', docs, natives)[0]!.title).toBe('SET_ENTITY_HEALTH');
    expect(search('player.Native.Await.Entity.GET_ENTITY_HEALTH', docs, natives)[0]!.title).toBe('GET_ENTITY_HEALTH');
    expect(search('0x742054EA53D89812', docs, natives)[0]!.title).toBe('SET_ENTITY_HEALTH');
    expect(search('GET_ENTITY_HEALTH', docs, natives)[0]!.detail).toBe('Native.Entity · 0x8E3222B7E1EC7AB9');
  });

  it('keeps to an audience', () => {
    expect(search('ports', docs, natives, { audience: 'players' })).toEqual([]);
    expect(search('ports', docs, natives, { audience: 'owners' })[0]!.kind).toBe('section');
  });
});
