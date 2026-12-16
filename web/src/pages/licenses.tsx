// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { ReactNode } from 'react';
import { useEffect } from 'react';
import { Link, useLocation } from 'react-router';
import { Wordmark } from '@/components/brand';
import { READABLE } from '@/lib/layout';
import { useTitle } from '@/lib/use-title';

/*
 * Licenses and credits. Public, like the privacy page, with the same plain layout. The launcher
 * (Settings › About › Licenses), the game client and server packages and the docs link here:
 * it says that ROME VI is free software under the GPL, where the source of each part and build
 * is, and whose work is in it. When a repository's NOTICE.md changes, change CREDITS here, and the
 * docs' Credits page (romevi-server docs/site/players/credits.md) with it.
 */

const UPDATED = '16 December 2026';

const GITHUB = 'https://github.com/bardaexe';

/** The repositories ROME VI is built from, each public under the GPL. */
const REPOSITORIES: { name: string; what: string }[] = [
  { name: 'romevi-server', what: 'the game server, the script framework, the script API, the editor extension and the documentation guides' },
  { name: 'romevi-client', what: 'the launcher' },
  { name: 'romevi-client-artifacts', what: 'the game client runtime' },
  { name: 'romevi-portal', what: 'this portal, its website and its API' },
  { name: 'romevi-landing', what: 'romevi.net' },
  { name: 'romevi-docs', what: 'the documentation website' },
];

type Credit = { who: string; href?: string; what: string; license: string };

/** Everyone whose work ROME VI is built on, by the part it is in: each repository's NOTICE.md in short. */
const CREDITS: { part: string; credits: Credit[] }[] = [
  {
    part: 'The game server and its framework',
    credits: [
      { who: 'AutumnSoftwares', what: 'the first version of the ROME VI server (5 to 7 December 2026): the server, the session protocol, the script runtime and the voice code', license: 'GPL-3.0-or-later' },
      { who: 'VODKA, by skuza and contributors', href: 'https://github.com/skuza-oss/vodka', what: 'the key prompts: the icon movie, the key caps, the PlayStation symbols, the glyph outlines and the title hooks', license: 'GPL-3.0-or-later' },
      { who: 'larp and its contributors', what: 'the call-hook thunks, by way of VODKA', license: 'GPL-3.0-or-later' },
      { who: 'Darner, by tyr0nsur (TrustNo1) and contributors', href: 'https://git.gtahub.st/TrustNo1/Darner', what: 'the glyph outlines and the prompt hooks, by way of VODKA', license: 'GPL-3.0-or-later' },
      { who: 'SixM, by traidy2222', href: 'https://github.com/traidy2222/sixm', what: "the game's own UI for server resources: HUD notices, button prompts, world interactions and the list menu", license: 'GPL-3.0-or-later' },
      { who: 'VISE, by letilav0', href: 'https://github.com/letilav0/VISE', what: 'the addresses and recipes behind that UI, by way of SixM, and native names', license: 'MIT' },
      { who: 'vise-skate, by xdyujx', href: 'https://github.com/xdyujx/vise-skate', what: "the list menu's arguments and labels, by way of SixM", license: 'MIT' },
      { who: 'vicehook, by Ethan Aldrich', href: 'https://github.com/0x000NULL/vicehook', what: 'how objects are made and weapons given in the game, and the weapon list', license: 'MIT' },
      { who: 'Sprint Indoors & Hotel Fast Travel, by Derksniff and contributors', href: 'https://gitlab.com/Derksniff/gta6-sprint-indoors-hotel-fast-travel', what: 'the flags for sprinting indoors and running in shops', license: 'MIT' },
      { who: 'ScriptHook VI contributors', what: 'the native reference data: "NativeDB for Xbox build 1.0.2.1, ScriptHook VI contributors", reduced to the columns ROME VI uses, with names added', license: 'CC BY 4.0' },
      { who: 'gta6-hash-database, by NotHGM, with names from openrage and GTAVI-Native-Database; ragetools/vi-natives, SparkIV and OpenRage by way of VISE', href: 'https://github.com/NotHGM/gta6-hash-database', what: 'more native names', license: 'MIT' },
      { who: 'Servo and mozjs', href: 'https://github.com/servo/servo/tree/v0.9.0', what: 'the in-game pages, unchanged (source: servo/servo v0.9.0)', license: 'MPL-2.0' },
      { who: 'GStreamer', href: 'https://gstreamer.freedesktop.org', what: 'video and sound in in-game pages, as separate libraries', license: 'LGPL-2.1-or-later' },
      { who: 'Lua 5.4, by Lua.org, PUC-Rio', what: 'the script engine', license: 'MIT' },
    ],
  },
  {
    part: 'The launcher',
    credits: [
      { who: 'VILauncher, by the VIPortLive team (dazacode and contributors)', href: 'https://github.com/dazacode/vilauncher', what: "the launcher ROME VI's launcher began as a fork of", license: 'GPL-3.0-or-later' },
      { who: 'Mandyhub, by Zettrox and the Mandyhub contributors', href: 'https://github.com/TheGameOnAddict/mandyhub-sinkfinger', what: "VILauncher's own origin", license: 'GPL-3.0-or-later' },
      { who: 'ellion369, Dolo22, karrot0, TheGameOnAddict, ySKELLETONX, akosd127, neocromicon, Matartos, donpolloasd, GTA SIX Whispers', what: 'the redesign, the macOS port, Linux support, the save picker, checkpoints, presets and build tracking, translations, what’s new, the changes tab and save protection, controller support and safety feedback, in VILauncher and Mandyhub', license: 'GPL-3.0-or-later' },
      { who: 'Louisreed, Sym3d, Danial Shirali, Elliot, arno721, 0xSAW, Maxim Mudryi, ShyVortex, all3n1k, yasserxb', what: "their commits in the launcher's history", license: 'GPL-3.0-or-later' },
      { who: 'XSEmu, by zortos293', href: 'https://github.com/zortos293/XSEmu', what: 'version picking and runner updates, progress parsing, save transfer, hardware details, the window and the in-game bar, and the launch profiles', license: 'GPL-3.0-or-later' },
      { who: 'Ignition, by femurfracture', href: 'https://github.com/femurfracture/Ignition', what: 'the game settings editor, launch options, ReShade looks, the quit hotkey and save transfer', license: 'MIT' },
      { who: 'Dashboard Icons, by homarr-labs', href: 'https://github.com/homarr-labs/dashboard-icons', what: "the vector of the game's logo on the library page (the logo itself belongs to its owner)", license: 'Apache-2.0' },
    ],
  },
  {
    part: 'The game client runtime',
    credits: [
      { who: 'VODKA, by skuza and contributors', href: 'https://github.com/skuza-oss/vodka', what: 'the whole runtime, of which ROME VI’s is a changed version', license: 'GPL-3.0-or-later' },
      { who: 'larp (CNF build), upstream larp (LarpCity) and their contributors', what: "VODKA's base, and dozens of CPU, GPU, ray tracing, shader and correctness improvements, the mods folder and haptics", license: 'GPL-3.0-or-later' },
      { who: 'VIctory, by Marvisak and contributors', what: 'the original compatibility layer', license: 'GPL-3.0-or-later' },
      { who: 'XCL, by ivall and contributors', what: 'a reference for how the title behaves', license: 'reference only' },
      { who: "Darner, by TrustNo1 and contributors, with effects from VIda and ZiZc3's VI-Patch", href: 'https://git.gtahub.st/TrustNo1/Darner', what: 'mouse and keyboard bindings, mouse look, map and menu hooks, the post-processing toggles, HDR and the benchmark baseline', license: 'GPL-3.0-or-later' },
      { who: 'Community Enhanced larp, by gamingwithhomie and contributors', what: 'save recovery, decoding and GPU fixes, screen-effect toggles and more', license: 'GPL-3.0-or-later' },
      { who: 'VI-Ultrawide, by outcome (PicaroDL)', href: 'https://github.com/outcome/VI-Ultrawide', what: 'ultrawide and any-resolution support with a scaled HUD', license: 'MIT' },
      { who: 'OceanDrive, by SpaYco and contributors', what: 'pipeline compilation, diagnostics, an upscaler fallback, the NVIDIA shader-heap setup', license: 'GPL-3.0' },
      { who: 'GIMZZY', what: 'the audio crackling fixes, memory and hitch fixes, GPU and shader passes', license: 'GPL-3.0-or-later' },
      { who: 'DropItLikeItsHot (RicerBoy), MiniXS (Androtim), Boxon (CaullenOmdahl)', what: 'texture levels, descriptor fixes, memory watching and frame pacing, culling first', license: 'GPL-3.0-or-later' },
      { who: 'larp-weather-fix, by sov87', href: 'https://github.com/sov87/larp-weather-fix', what: 'the weather fix', license: 'GPL-3.0-or-later' },
      { who: 'SAS CNF LARP LAUNCHER, by SASKOMANDO', what: 'a hook fix, by way of upstream larp', license: 'GPL-3.0' },
      { who: 'jaxe, by MrEikka', what: 'XeSS frame generation', license: 'GPL-3.0' },
      { who: 'Universal MFG-Unlocker, by dashdogy', href: 'https://github.com/dashdogy/MFG-Unlocker', what: 'DLSS frame generation on more graphics cards, downloaded on demand', license: 'MIT' },
      { who: 'D3D12 Memory Allocator (AMD), libdeflate (Eric Biggers and Google), Opus (Xiph.Org and others)', what: 'built into the runtime', license: 'MIT, MIT, BSD-3-Clause' },
      { who: 'Direct3D 12 Agility SDK, DLSS, Streamline, FidelityFX, XeSS, SDL3, dlssg_for_sm86 (sdli1995)', what: 'downloaded at install, each with its own license beside it', license: "their vendors' terms" },
    ],
  },
  {
    part: 'The websites',
    credits: [
      { who: 'React, React Router, TanStack Query, Vite, Tailwind CSS and other libraries', what: 'this portal, romevi.net and the documentation', license: 'MIT, ISC, Apache-2.0 and others' },
      { who: 'Inter, Schibsted Grotesk and Vazirmatn; Yellowtail by Astigmatic', what: 'the fonts', license: 'OFL-1.1; Apache-2.0' },
      { who: 'Stream (stream-chat) and Vercel (BotID)', what: "this portal's messages and its bot protection, installed when the website is built", license: "their vendors' terms" },
    ],
  },
];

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
          ROME VI (Rage Online Modding Engine VI) is free software. All of it, the game client, the server and its framework, the launcher,
          the websites and the documentation, is under the GNU General Public License, version 3 or later (GPL), and its source code is
          public. This page says where the source is and credits everyone whose work ROME VI is built on.
        </p>

        <Section id="license" title="The license">
          <p>
            You may run, study, share and change ROME VI under the terms of the GPL. If you share it, changed or not, you share its source
            code under the same license. The code ROME VI took from others keeps its own license and notices (MIT, CC BY 4.0 and others,
            below); the GPL allows that. The full text:{' '}
            <Out href="https://www.gnu.org/licenses/gpl-3.0.html">gnu.org/licenses/gpl-3.0</Out>. Every repository and package also carries it
            in <Path>LICENSE</Path>.
          </p>
          <Point lead="Your resources and servers.">
            Scripts and resources you write for ROME VI are yours: ROME VI does not claim them, and running them on ROME VI does not put them
            under the GPL. Running a server, and charging for what you make, is allowed as the portal's terms allow.
          </Point>
        </Section>

        <Section id="source" title="Where the source is">
          <p>Every part of ROME VI is in a public repository on GitHub:</p>
          <ul className="list-disc space-y-1 pl-5">
            {REPOSITORIES.map((repository) => (
              <li key={repository.name}>
                <Out href={`${GITHUB}/${repository.name}`}>{repository.name}</Out>: {repository.what}.
              </li>
            ))}
          </ul>
          <p>
            Each build's complete source is at the tag of its version: the launcher at <Path>v&lt;version&gt;</Path>, the game client and
            the server at the tag of their build. The game client package names both source commits it was built from in{' '}
            <Path>SOURCE.txt</Path>. If a source link does not work for a build you got from ROME VI, open a ticket with{' '}
            <Link to="/support" className="font-medium text-accent-fg hover:underline">
              ROME VI support
            </Link>{' '}
            and we send it to you at no charge.
          </p>
        </Section>

        <Section id="names" title="Names and logos">
          <p>
            The GPL covers the code, not the names "ROME VI" and "Rage Online Modding Engine VI", the ROME VI logos or its other brand
            artwork. A fork or a changed version you share uses its own name and artwork, and may say truthfully what it is based on, such as
            "a fork of ROME VI". Each repository's <Path>TRADEMARKS.md</Path> says this in full. The portal's server list and sign-in decide
            which builds they accept.
          </p>
          <p>
            ROME VI is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive; game names, pictures and marks belong to
            their owners.
          </p>
        </Section>

        <Section id="credits" title="Credits">
          <p>
            ROME VI stands on the work of many people. Thank you all. Each repository's <Path>NOTICE.md</Path> names them with the notices
            their licenses ask for, and says what of theirs is used where.
          </p>
          {CREDITS.map((group) => (
            <div key={group.part} className="space-y-2">
              <h3 className="pt-2 font-semibold text-fg">{group.part}</h3>
              {group.credits.map((credit) => (
                <p key={credit.who}>
                  <b className="font-semibold text-fg">{credit.href ? <Out href={credit.href}>{credit.who}</Out> : credit.who}</b> ({credit.license}
                  ): {credit.what}.
                </p>
              ))}
            </div>
          ))}
          <p>And the ROME VI contributors, and everyone who tests, reports problems and helps in the community.</p>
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
      </div>
    </div>
  );
}
