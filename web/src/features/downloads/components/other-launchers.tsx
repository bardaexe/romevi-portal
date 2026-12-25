// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Download, Puzzle } from 'lucide-react';
import { buttonClass } from '@/ui/button';
import { Card } from '@/ui/card';
import { FIRST_DLL, MOD_GUIDE } from '../api';

/** Where each game runtime looks for mods. */
const runtimes = [
  { name: 'VODKA', folder: 'mods, beside vodka.exe' },
  { name: 'VIctory Bogdy', folder: 'mods, beside victory-amd.exe or bogdy.exe' },
  { name: 'larp-more-better', folder: 'mods, in its main folder or beside larp.exe' },
  { name: 'LarpCity', folder: 'mods, beside larp.exe' },
];

/** ROME VI for a game another launcher starts: one file, and where it goes. */
export function OtherLaunchers() {
  return (
    <section className="mb-10">
      <h2 className="mb-4 flex items-center gap-2 text-lead font-semibold">
        <Puzzle className="size-4 text-fg-3" /> ROME VI for other launchers
      </h2>
      <Card className="grid gap-6 p-5 lg:grid-cols-2">
        <div>
          <p className="text-secondary text-fg-3">One file for the mods folder of your game runtime. It downloads the rest by itself and keeps it up to date.</p>
          <ol className="mt-4 list-decimal space-y-1.5 ps-5 text-body">
            <li>Put romevi.dll into the mods folder. Make the folder if there is none.</li>
            <li>Start the game. ROME VI downloads itself while you play.</li>
            <li>When it says so, restart the game once and press Home.</li>
          </ol>
          <a href={FIRST_DLL} download className={buttonClass({ variant: 'primary', className: 'mt-5' })}>
            <Download className="size-4" /> romevi.dll
          </a>
          <p className="mt-4 text-secondary text-fg-3">
            Only VODKA has been fully played so far.{' '}
            <a className="underline" href={MOD_GUIDE}>
              Everything about installing it
            </a>
          </p>
        </div>
        <dl className="space-y-3">
          {runtimes.map((runtime) => (
            <div key={runtime.name}>
              <dt className="font-medium">{runtime.name}</dt>
              <dd className="text-secondary text-fg-3">{runtime.folder}</dd>
            </div>
          ))}
        </dl>
      </Card>
    </section>
  );
}
