import { describe, expect, it, vi } from 'vitest';
import { unpackNatives } from './data';
import { search } from './search';
import type { SearchDoc } from './types';
import { NATIVE_DOCUMENTED } from './types';

vi.mock('virtual:docs', () => ({ default: { home: {}, audiences: [], extra: [], files: {} } }));

const docs: SearchDoc[] = [
  { t: 'Vehicles', u: '/docs/developers/vehicles', k: 'guide', s: 'Shared vehicles', x: 'CreateVehicle spawns one', a: 'developers' },
  { t: 'Open your ports', u: '/docs/owners/install#open-your-ports', k: 'section', s: 'Install and run a server', x: 'UDP 30120', a: 'owners' },
  { t: 'CreateVehicle', u: '/docs/reference/function/CreateVehicle', k: 'function', s: 'Creates a shared vehicle', x: '' },
  { t: 'vehicle_weapon_tank', u: '/docs/catalog/weapons/vehicle_weapon_tank', k: 'weapon', s: 'Unarmed', x: '0x1' },
];
const natives = unpackNatives({
  namespaces: ['ENTITY'],
  confidences: ['traced'],
  rows: [
    ['GET_ENTITY_HEALTH', 0, '8E3222B7E1EC7AB9', 0, NATIVE_DOCUMENTED, '', ''],
    ['SET_ENTITY_HEALTH', 0, '742054EA53D89812', 0, 0, '', ''],
  ],
}).rows;

describe('search', () => {
  it('ranks the whole name first, the docs above the catalog', () => {
    const r = search('createvehicle', docs, natives);
    expect(r[0]!.url).toBe('/docs/reference/function/CreateVehicle');
    const v = search('vehicle', docs, natives).map((x) => x.kind);
    expect(v.indexOf('weapon')).toBeGreaterThan(v.indexOf('guide'));
  });
  it('finds natives by words, FiveM spelling and hash', () => {
    expect(search('entity health', docs, natives).map((x) => x.title)).toEqual(['GET_ENTITY_HEALTH', 'SET_ENTITY_HEALTH']);
    expect(search('SetEntityHealth', docs, natives)[0]!.title).toBe('SET_ENTITY_HEALTH');
    expect(search('0x742054EA53D89812', docs, natives)[0]!.title).toBe('SET_ENTITY_HEALTH');
  });
  it('keeps to an audience', () => {
    expect(search('ports', docs, natives, { audience: 'players' })).toEqual([]);
    expect(search('ports', docs, natives, { audience: 'owners' })[0]!.kind).toBe('section');
  });
});
