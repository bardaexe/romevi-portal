// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { TERMS_VERSION } from '@/lib/terms';
import { LegalPage, Point, Section } from '../components/legal-page';

/*
 * The terms of use. Public, with the privacy page's plain layout. Everyone agrees to them when they
 * make an account, and again when TERMS_VERSION goes up. They say nothing the privacy page, the
 * licenses page or the launcher's notices do not also say: change those together.
 *
 * <Gap> marks what only the owner can supply. None may be left when this page goes live.
 */

const UPDATED = '22 December 2026';

/** Where the launcher's notices are explained (Settings › About, and before the first join). */
const PLAYERS_PRIVACY = 'https://docs.romevi.net/players/privacy';

/** Something the owner still has to supply. */
function Gap({ children }: { children: ReactNode }) {
  return <mark className="rounded-[4px] bg-warn/20 px-1.5 py-0.5 font-medium text-warn">[To be filled in: {children}]</mark>;
}

function Page({ to, children }: { to: string; children: ReactNode }) {
  return (
    <Link to={to} className="font-medium text-accent-fg hover:underline">
      {children}
    </Link>
  );
}

function Out({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a href={href} target="_blank" rel="noreferrer" className="font-medium text-accent-fg hover:underline">
      {children}
    </a>
  );
}

export function TermsPage() {
  return (
    <LegalPage
      title="Terms"
      updated={`${UPDATED}, version ${TERMS_VERSION}`}
      intro={
        <>
          These are the rules for using ROME VI (Runtime Online Modding Engine VI), a multiplayer mod: this portal, the launcher, the game
          client, and the servers you join or run. The <Page to="/privacy">Privacy</Page> page says what is recorded about you, and the{' '}
          <Page to="/licenses">Licenses</Page> page what you may do with the programs. The launcher shows its own legal notice when you first
          start it (you can read it again under Settings › About), and before your first join what is recorded while you play on servers (
          <Out href={PLAYERS_PRIVACY}>explained here</Out>).
        </>
      }
    >
      <Everyone />
      <ServersAndPrograms />
      <TheseTerms />
    </LegalPage>
  );
}

/** What everyone with an account agrees to. */
function Everyone() {
  return (
    <>
      <Section id="who" title="Who runs ROME VI">
        <p>
          <Gap>who runs ROME VI, and how to reach them</Gap>
        </p>
      </Section>

      <Section id="age" title="Age">
        <p>
          ROME VI is for people 18 and older, because GTA VI is rated for adults. You confirm that you are when you create your account. If we
          learn that an account belongs to someone under 18, we delete it.
        </p>
      </Section>

      <Section id="game" title="The game">
        <Point lead="You need your own legal copy.">
          ROME VI does not include, download or distribute the game or any of its files. It works only with a copy of the game that you own and
          supply yourself.
        </Point>
        <Point lead="Not affiliated.">
          ROME VI and its team are not affiliated with, endorsed by or connected to Rockstar Games or Take-Two Interactive. Game titles, names and
          marks belong to their owners.
        </Point>
      </Section>

      <Section id="playing" title="Playing on servers">
        <Point lead="Gameplay telemetry is part of it.">
          While you play on a ROME VI server, ROME VI records gameplay telemetry to detect and prevent cheating. The launcher shows you what is
          recorded before your first join, and you accept it to play on servers. If you do not accept it, you cannot play on servers; the rest of
          the launcher works without it.
        </Point>
        <Point lead="So is the anti-cheat.">
          On servers that ask for it, ROME VI's anti-cheat runs beside the game, checks that your PC started securely, and can recognise your PC
          again. The <Page to="/privacy#anti-cheat">Privacy</Page> page says what is read, what is kept and for how long.
        </Point>
        <Point lead="Every server has its own rules.">
          Servers are run by their owners, not by the ROME VI team. What a server does and what it keeps about you is up to its owner.
        </Point>
      </Section>

      <Section id="bans" title="Cheating and bans">
        <Point lead="Cheating leads to bans.">There are two kinds.</Point>
        <Point lead="From one server.">
          A server's owner can ban you from that server, for as long as they choose. To appeal, ask that owner.
        </Point>
        <Point lead="From every server.">
          ROME VI can ban you from all servers. Such a ban is permanent. It is made only on clear proof, and a person approves it. You can appeal
          it to ROME VI. It can hold for your PC as well as your account: if you bought the PC used or share it, appeal, and say so. <Gap>how to appeal, and how long an answer takes</Gap>
        </Point>
      </Section>
    </>
  );
}

/** Running a server, and the programs themselves. */
function ServersAndPrograms() {
  return (
    <>
      <Section id="servers" title="Running a server">
        <Point lead="You are responsible for it.">
          That includes your server, the resources you run on it, what they record about players and how long they keep it.
        </Point>
        <Point lead="The license key is personal.">
          Each server has its own key, and a key runs one server at a time. Keep it secret: anyone who has it can run a server under your name. If
          it leaks, make a new one on the portal, and the old one stops at once.
        </Point>
        <Point lead="Gameplay telemetry is part of running one.">
          It goes from each player's game straight to ROME VI. You cannot turn it off for your server, read it, change it or add to it.
        </Point>
        <Point lead="Bans from every server apply to yours.">A server cannot let in someone ROME VI has banned from all servers.</Point>
        <Point lead="Official builds.">Servers for the public run the server program as ROME VI publishes it, unchanged.</Point>
        <Point lead="Your resources are yours.">
          No ROME VI license claims the scripts and resources you write. You may sell them, and you may charge for access to your server or for
          benefits on it. You may not charge for ROME VI itself. <Gap>any limits on what servers may charge for</Gap>
        </Point>
      </Section>

      <Section id="programs" title="The programs">
        <p>
          ROME VI is provided "as is", without warranty of any kind, express or implied. As far as the law allows, the ROME VI team is not liable
          for any damage or loss arising from its use. Each part has its own license: see <Page to="/licenses">Licenses</Page>.
        </p>
      </Section>
    </>
  );
}

/** Leaving, changes, and the law. */
function TheseTerms() {
  return (
    <>
      <Section id="leaving" title="Leaving">
        <p>
          You can delete your account at any time, under Account › Delete account. The <Page to="/privacy#deleting">Privacy</Page> page says what is
          deleted with it.
        </p>
      </Section>

      <Section id="changes" title="Changes to these terms">
        <p>
          These terms have a version. When a change matters, the portal asks you to agree to the new version the next time you sign in, and server
          owners agree to it before they create or manage a server. We keep which version you agreed to and when.
        </p>
      </Section>

      <Section id="law" title="The law that applies">
        <p>
          <Gap>governing law and courts</Gap>
        </p>
      </Section>

      <Section id="questions" title="Questions">
        <p>
          Ask ROME VI support: <Page to="/support">open a ticket</Page>.
        </p>
      </Section>
    </>
  );
}
