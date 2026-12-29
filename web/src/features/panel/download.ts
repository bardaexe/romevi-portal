// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { order } from './api';

interface Piece {
  /** Base64. */
  data: string;
  bytes: number;
  size: number;
}

/** How each kind of file is saved. */
const SAVED = {
  'backups.read': { type: 'application/zip', ending: '.zip' },
  'profiler.read': { type: 'application/json', ending: '.json' },
};

/** The file `name`, piece by piece from the server, saved by the browser. */
export async function download(id: string, kind: keyof typeof SAVED, name: string, onProgress: (fraction: number) => void, signal: AbortSignal): Promise<void> {
  const pieces: BlobPart[] = [];
  let at = 0;
  let size = 1;
  while (at < size) {
    const piece = await order<Piece>(id, kind, { name, at }, signal);
    if (!piece.bytes) break;
    pieces.push(Uint8Array.from(atob(piece.data), (character) => character.charCodeAt(0)));
    at += piece.bytes;
    size = piece.size;
    onProgress(at / size);
  }
  if (at !== size) throw new Error('The file changed while it was read. Try again.');
  const { type, ending } = SAVED[kind];
  const address = URL.createObjectURL(new Blob(pieces, { type }));
  const link = document.createElement('a');
  link.href = address;
  link.download = name.endsWith(ending) ? name : `${name}${ending}`;
  link.click();
  URL.revokeObjectURL(address);
}

/** The bytes of one piece of a template's zip: with base64 well under what an order may carry. */
const PIECE = 512 * 1024;
/** The bytes turned to text at once: a call takes only so many arguments. */
const CHUNK = 0x8000;

function base64(bytes: Uint8Array): string {
  let text = '';
  for (let i = 0; i < bytes.length; i += CHUNK) text += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  return btoa(text);
}

/** Sends a template's zip to the server, where it waits; the server's answer to the last piece. */
export async function uploadTemplate<T>(id: string, file: File, onProgress: (fraction: number) => void): Promise<T> {
  const template = crypto.randomUUID().replaceAll('-', '');
  const bytes = new Uint8Array(await file.arrayBuffer());
  for (let at = 0; ; at += PIECE) {
    const last = at + PIECE >= bytes.length;
    const answer = await order<T>(id, 'setup.upload', { template, at, data: base64(bytes.subarray(at, at + PIECE)), last });
    onProgress(Math.min(1, (at + PIECE) / bytes.length));
    if (last) return answer;
  }
}
