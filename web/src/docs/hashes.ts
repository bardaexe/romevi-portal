/*
 * The game's two name hashes, of the lowercase name:
 * - the 64-bit model key model natives take (MurmurHash3_x64_128, seed 0, the first half);
 * - the 32-bit JOAAT name hash (Hash.Of in a script), which weapon natives take.
 * Objects are published as names only; their keys are worked out here.
 */

const M = (1n << 64n) - 1n;
const C1 = 0x87c37b91114253d5n;
const C2 = 0x4cf5ad432745937fn;

const rotl = (x: bigint, r: bigint) => ((x << r) | (x >> (64n - r))) & M;

function fmix(k: bigint) {
  k ^= k >> 33n;
  k = (k * 0xff51afd7ed558ccdn) & M;
  k ^= k >> 33n;
  k = (k * 0xc4ceb9fe1a85ec53n) & M;
  return k ^ (k >> 33n);
}

function bytes(name: string) {
  const lower = name.toLowerCase();
  const out = new Uint8Array(lower.length);
  for (let i = 0; i < lower.length; i++) out[i] = lower.charCodeAt(i) & 0xff;
  return out;
}

function word(data: Uint8Array, at: number, length: number) {
  let v = 0n;
  for (let i = length - 1; i >= 0; i--) v = (v << 8n) | BigInt(data[at + i]!);
  return v;
}

/** The 64-bit model key, as `0x` and 16 upper-case hex digits. */
export function modelKey(name: string): string {
  const data = bytes(name);
  let h1 = 0n;
  let h2 = 0n;
  const blocks = Math.floor(data.length / 16);
  for (let i = 0; i < blocks; i++) {
    const k1 = word(data, i * 16, 8);
    const k2 = word(data, i * 16 + 8, 8);
    h1 ^= (rotl((k1 * C1) & M, 31n) * C2) & M;
    h1 = ((rotl(h1, 27n) + h2) * 5n + 0x52dce729n) & M;
    h2 ^= (rotl((k2 * C2) & M, 33n) * C1) & M;
    h2 = ((rotl(h2, 31n) + h1) * 5n + 0x38495ab5n) & M;
  }
  const tail = data.length - blocks * 16;
  if (tail > 8) h2 ^= (rotl((word(data, blocks * 16 + 8, tail - 8) * C2) & M, 33n) * C1) & M;
  if (tail > 0) h1 ^= (rotl((word(data, blocks * 16, Math.min(tail, 8)) * C1) & M, 31n) * C2) & M;
  const length = BigInt(data.length);
  h1 ^= length;
  h2 ^= length;
  h1 = (h1 + h2) & M;
  h2 = (h2 + h1) & M;
  h1 = fmix(h1);
  h2 = fmix(h2);
  return `0x${((h1 + h2) & M).toString(16).toUpperCase().padStart(16, '0')}`;
}

/** The 32-bit JOAAT name hash, as `0x` and 8 upper-case hex digits. */
export function joaat(name: string): string {
  let h = 0;
  for (const b of bytes(name)) {
    h = (h + b) >>> 0;
    h = (h + (h << 10)) >>> 0;
    h = (h ^ (h >>> 6)) >>> 0;
  }
  h = (h + (h << 3)) >>> 0;
  h = (h ^ (h >>> 11)) >>> 0;
  h = (h + (h << 15)) >>> 0;
  return `0x${h.toString(16).toUpperCase().padStart(8, '0')}`;
}
