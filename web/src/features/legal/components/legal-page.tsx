// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, type ReactNode } from 'react';
import { Link, useLocation } from 'react-router';
import { Wordmark } from '@/ui/brand';
import { READABLE } from '@/lib/layout';
import { useHead } from '@/lib/use-title';
import { PORTAL, PUBLIC_PAGES } from '../../../../shared/public-pages';

/*
 * The public pages' plain layout: the ground colour, the wordmark, one readable column, instead
 * of the app shell. Anyone can read them, signed in or not.
 */

export function LegalPage({ title, updated, intro, children }: { title: string; updated: string; intro: ReactNode; children: ReactNode }) {
  const { pathname } = useLocation();
  useHead({ ...(pathname === PUBLIC_PAGES.licenses.path ? PUBLIC_PAGES.licenses : PUBLIC_PAGES.privacy), address: PORTAL + pathname });
  // A link to one section (the sign-up form links to the privacy page's #age) opens at it.
  const { hash } = useLocation();
  useEffect(() => {
    if (hash) document.getElementById(decodeURIComponent(hash.slice(1)))?.scrollIntoView({ block: 'start' });
  }, [hash]);
  return (
    <div className="min-h-dvh bg-ground pt-[calc(3rem+env(safe-area-inset-top))] pr-[max(24px,env(safe-area-inset-right))] pb-[calc(3rem+env(safe-area-inset-bottom))] pl-[max(24px,env(safe-area-inset-left))] sm:pr-[max(48px,env(safe-area-inset-right))] sm:pl-[max(48px,env(safe-area-inset-left))]">
      <div className={`mx-auto ${READABLE}`}>
        <Link to="/browse" aria-label="ROME VI portal, server list" className="inline-block">
          <Wordmark />
        </Link>
        <h1 className="mt-10 font-display text-title font-semibold tracking-[-0.015em] text-fg">{title}</h1>
        <p className="mt-2 text-secondary text-fg-3">Last updated {updated}</p>
        <p className="mt-6 text-lead text-fg-2">{intro}</p>
        {children}
      </div>
    </div>
  );
}

export function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section id={id} className="mt-10 scroll-mt-8">
      <h2 className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</h2>
      <div className="mt-3 space-y-3 text-body text-fg-2">{children}</div>
    </section>
  );
}

/** A point that opens with a bold lead, as the launcher's legal notice does. */
export function Point({ lead, children }: { lead: string; children: ReactNode }) {
  return (
    <p>
      <b className="font-semibold text-fg">{lead}</b> {children}
    </p>
  );
}
