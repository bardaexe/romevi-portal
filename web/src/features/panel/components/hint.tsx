// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Popover } from '@base-ui/react/popover';
import { CircleHelp } from 'lucide-react';

/** What a word means, for who points at, taps or tabs to the mark beside it. */
export function Hint({ about, children }: { about: string; children: string }) {
  return (
    <Popover.Root>
      <Popover.Trigger
        openOnHover
        delay={200}
        aria-label={`What is “${about}”?`}
        className="relative inline-grid size-4 cursor-help place-items-center rounded-full align-[-3px] text-fg-4 after:absolute after:-inset-2 hover:text-fg-2 data-popup-open:text-fg-2 pointer-coarse:after:-inset-3.5"
      >
        <CircleHelp className="size-3.5" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner sideOffset={6} collisionPadding={12} className="z-50 outline-none">
          <Popover.Popup className="popup-motion max-w-64 rounded-lg border border-line bg-raised/95 px-3 py-2 text-secondary text-fg-2 shadow-[var(--shadow-float)] backdrop-blur-xl outline-none">
            {children}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** The two figures whose names say too little, the same wherever they stand. */
export const RESPONSE_TIME = {
  title: 'Server response time',
  hint: 'How long the server works on its answer to one update from a player’s game, on average. The way over the internet is not in it.',
};
export const SCRIPT_LOAD = {
  title: 'Script load',
  hint: 'How much of one processor core the scripts of all your resources use. They share that one core: near 100 % they run late.',
};
