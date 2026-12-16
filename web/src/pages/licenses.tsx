// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { useEffect } from 'react';
import { Link, useLocation } from 'react-router';
import romeviLicense from '../../../LICENSES/ROMEVI-1.0.md?raw';
import { Wordmark } from '@/components/brand';
import { READABLE } from '@/lib/layout';
import { useTitle } from '@/lib/use-title';

/*
 * Licenses and credits. Public, like the privacy page, with the same plain layout. The launcher
 * (Settings › About › Licenses), the game client and server packages and the docs link here:
 * it says what each part of ROME VI is licensed under, where the source of each build is, and
 * who else's work is in it. When a repository's LICENSE or NOTICE.md changes, change this page.
 */

const UPDATED = '16 December 2026';

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section id={id} className="mt-10 scroll-mt-8">
      <h2 className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</h2>
      <div className="mt-3 space-y-3 text-body text-fg-2">{children}</div>
    </section>
  );
}

function Point({ lead, children }: { lead: string; children: ReactNode }) {
  return (
    <p>
      <b className="font-semibold text-fg">{lead}</b> {children}
    </p>
  );
}

function Path({ children }: { children: ReactNode }) {
  return <code className="rounded-[4px] bg-fill-2 px-1 py-px font-mono text-[0.9em] text-fg">{children}</code>;
}

function Out({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a href={href} target="_blank" rel="noreferrer" className="font-medium text-accent-fg hover:underline">
      {children}
    </a>
  );
}

export function LicensesPage() {
  useTitle('Licenses and credits');
  const { hash } = useLocation();
  useEffect(() => {
    if (hash) document.getElementById(decodeURIComponent(hash.slice(1)))?.scrollIntoView({ block: 'start' });
  }, [hash]);
  return (
    <div className="min-h-dvh bg-ground pt-[calc(3rem+env(safe-area-inset-top))] pr-[max(24px,env(safe-area-inset-right))] pb-[calc(3rem+env(safe-area-inset-bottom))] pl-[max(24px,env(safe-area-inset-left))] sm:pr-[max(48px,env(safe-area-inset-right))] sm:pl-[max(48px,env(safe-area-inset-left))]">
      <div className={`mx-auto ${READABLE}`}>
        <Link to="/" aria-label="ROME VI portal" className="inline-block">
          <Wordmark />
        </Link>
        <h1 className="mt-10 font-display text-title font-semibold tracking-[-0.015em] text-fg">Licenses and credits</h1>
        <p className="mt-2 text-secondary text-fg-3">Last updated {UPDATED}</p>
        <p className="mt-6 text-lead text-fg-2">
          ROME VI (Rage Online Modding Engine VI) is made of several programs. Its own code is source-available under the ROME VI
          Source-Available License; the parts that come from free software stay free software under the GNU General Public License. This page
          says which is which, where the source of each build is, and whose work ROME VI is built on.
        </p>

        <Section id="parts" title="What each part is licensed under">
          <Point lead="Game client runtime.">
            The program that runs the game (<Path>larp-multiplayer.exe</Path>) is a changed version of VODKA and is free software under the GNU
            General Public License, version 3 or later (GPL).
          </Point>
          <Point lead="Launcher.">
            Most of the launcher comes from VILauncher and Mandyhub and is under the GPL. The files written for ROME VI (its online features:
            accounts, friends, servers, downloads) are under the ROME VI Source-Available License. Each source file names its license in its
            first lines.
          </Point>
          <Point lead="Game server and framework.">
            Under the ROME VI Source-Available License, except: the key-prompt code, which comes from VODKA, larp and Darner, is under the GPL;
            the script examples, the script API definitions, the editor extension and the runtime interface are under the MIT License, so
            resource authors can copy from them freely; the native reference data is under Creative Commons Attribution 4.0 (CC BY 4.0).
          </Point>
          <Point lead="Websites and the community bot.">
            This portal's website, romevi.net, the documentation and the community bot are under the ROME VI Source-Available License. The
            documentation's code examples are under the MIT License, and its native reference pages under CC BY 4.0. The portal's API is
            private.
          </Point>
          <Point lead="Your resources and servers.">
            Scripts and resources you write for ROME VI are yours: no ROME VI license claims them. Running a server, and charging for what
            you make, is allowed as the portal's terms allow.
          </Point>
        </Section>

        <Section id="source" title="Where the source is">
          <p>
            For every build that contains GPL code, its complete corresponding source is published at no charge: the launcher at the tag of
            its version (<Path>v&lt;version&gt;</Path>), the game client at the tag of its build. The game client package names both source
            commits it was built from in <Path>SOURCE.txt</Path>. If a source link does not work for a build you got from ROME VI, open a
            ticket with{' '}
            <Link to="/support" className="font-medium text-accent-fg hover:underline">
              ROME VI support
            </Link>{' '}
            and we send it to you at no charge.
          </p>
          <p>
            You may share and change the GPL parts under the GPL. Changed builds cannot use the ROME VI name or logos, and the portal's
            server list and sign-in accept official builds only.
          </p>
        </Section>

        <Section id="additional-terms" title="Additional terms for the GPL parts">
          <p>
            For the parts of the GPL files written by ROME VI, these terms apply as section 7 of the GPL permits. Every package carries them in{' '}
            <Path>ADDITIONAL-TERMS.md</Path>.
          </p>
          <ol className="list-decimal space-y-2 pl-5">
            <li>The credits in the source files, in NOTICE.md and on the About or Licenses screen are kept in every copy.</li>
            <li>A changed version is marked as changed and as not coming from the ROME VI project.</li>
            <li>No right is given to the names "ROME VI" and "Rage Online Modding Engine VI" or the ROME VI logos.</li>
            <li>Logos, icons, backdrops and other brand artwork are not under the GPL; all rights in them are reserved.</li>
          </ol>
        </Section>

        <Section id="credits" title="Credits">
          <Point lead="VODKA">
            by skuza and contributors, a fork of larp (<Out href="https://github.com/skuza-oss/vodka">skuza-oss/vodka</Out>,
            GPL-3.0-or-later): the game client runtime, and the key-prompt code of the server framework.
          </Point>
          <Point lead="larp, and Darner by tyr0nsur (TrustNo1) and contributors">(GPL-3.0-or-later): parts of the key-prompt code, by way of VODKA.</Point>
          <Point lead="VILauncher">by the VIPortLive team, and Mandyhub by Zettrox and the Mandyhub contributors (GPL-3.0-or-later): the launcher ROME VI's launcher grew from.</Point>
          <Point lead="AutumnSoftwares">
            (GPL-3.0-or-later): the first version of the server, the session protocol, the script runtime and the voice crate. Parts of it
            still live in the server framework and stay under the GPL until they are replaced.
          </Point>
          <Point lead="vicehook">by Ethan Aldrich (MIT License): the layouts of the object and weapon requests, and the weapon list.</Point>
          <Point lead="Sprint Indoors & Hotel Fast Travel">(MIT License): the flags for sprinting indoors and running in shops.</Point>
          <Point lead="NativeDB for Xbox build 1.0.2.1, ScriptHook VI contributors">
            (CC BY 4.0): the native reference data. VISE by letilav0 and gta6-hash-database by NotHGM (MIT License): more native names.
          </Point>
          <Point lead="Servo and mozjs">
            (Mozilla Public License 2.0, unchanged): the in-game pages. Source:{' '}
            <Out href="https://github.com/servo/servo/tree/v0.9.0">servo/servo v0.9.0</Out>.
          </Point>
          <Point lead="GStreamer">(LGPL-2.1-or-later, separate libraries): video and sound in in-game pages.</Point>
          <Point lead="Lua 5.4">(MIT License, Copyright 1994–2025 Lua.org, PUC-Rio): the script engine.</Point>
          <Point lead="Fonts:">Inter and Schibsted Grotesk (SIL Open Font License 1.1), Yellowtail (Apache License 2.0).</Point>
        </Section>

        <Section id="libraries" title="Libraries">
          <p>
            Every program carries the full list of the libraries it is built with and their license texts in{' '}
            <Path>THIRD-PARTY-LICENSES</Path>: the server and game client packages beside their programs, the launcher under Settings › About
            › Licenses. This website's list is{' '}
            <a href="/THIRD-PARTY-LICENSES.txt" className="font-medium text-accent-fg hover:underline">
              THIRD-PARTY-LICENSES.txt
            </a>
            .
          </p>
        </Section>

        <Section id="license-texts" title="License texts">
          <details className="rounded-md border border-line">
            <summary className="cursor-pointer select-none px-3 py-2 font-medium text-fg">ROME VI Source-Available License 1.0</summary>
            <pre className="max-h-[480px] overflow-auto whitespace-pre-wrap break-words border-t border-line px-3 py-2 font-mono text-caption text-fg-2">
              {romeviLicense}
            </pre>
          </details>
          <p>
            The GNU General Public License, version 3: <Out href="https://www.gnu.org/licenses/gpl-3.0.html">gnu.org/licenses/gpl-3.0</Out>.
            Every package also carries the texts of all its licenses in its <Path>LICENSES</Path> folder.
          </p>
        </Section>

        <Section id="names" title="Names and pictures">
          <p>
            "ROME VI" and its logos are not licensed by any of these licenses. ROME VI is not affiliated with or endorsed by Rockstar Games or
            Take-Two Interactive; game names, pictures and marks belong to their owners.
          </p>
        </Section>
      </div>
    </div>
  );
}
