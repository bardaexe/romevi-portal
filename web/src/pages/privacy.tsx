// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { useEffect } from 'react';
import { Link, useLocation } from 'react-router';
import { Wordmark } from '@/components/brand';
import { READABLE } from '@/lib/layout';
import { useTitle } from '@/lib/use-title';

/*
 * The privacy policy. Public: anyone can read it, signed in or not, so it has its own plain
 * layout (the ground colour, the wordmark, one readable column) instead of the app shell.
 * Points open with a bold lead, as the launcher's legal notice does. When what ROME VI records
 * changes, change this page and its date in the same commit.
 */

const UPDATED = '13 December 2026';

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

export function PrivacyPage() {
  useTitle('Privacy');
  // A link to one section (the sign-up form links to #age) opens at it.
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
        <h1 className="mt-10 font-display text-title font-semibold tracking-[-0.015em] text-fg">Privacy</h1>
        <p className="mt-2 text-secondary text-fg-3">Last updated {UPDATED}</p>
        <p className="mt-6 text-lead text-fg-2">
          ROME VI (Rage Online Modding Engine VI) is a multiplayer mod: this portal, the launcher and the game client are made by the ROME VI
          team. This page says what they record about you, why, where it is kept and for how long.
        </p>

        <Section id="account" title="Your account">
          <Point lead="What you give us.">
            Your username, nickname, email address and password when you sign up, and a profile picture and an about text if you add them. The
            password is stored only as a one-way hash. We also keep when you confirmed that you are 18 or older; we do not ask for your birth date.
          </Point>
          <Point lead="Signing in.">
            Each browser and launcher signed in to your account is kept with the address it signed in from and its browser name, so you can see and
            end them on the Account page.
          </Point>
          <Point lead="Security log.">
            Sign-ins, password and email changes and similar account actions are logged with the address they came from, and kept for 400 days.
          </Point>
          <Point lead="What you make.">
            Your servers, assets, support tickets, reports, friends and messages are kept until you delete them or your account. Messages are
            carried by Stream (getstream.io).
          </Point>
        </Section>

        <Section id="age" title="Age">
          <p>
            ROME VI is for people 18 and older, because GTA VI is rated for adults. We do not knowingly keep data about anyone younger. If we
            learn that an account belongs to someone under 18, we delete it. If you know of one, tell ROME VI support.
          </p>
        </Section>

        <Section id="launcher" title="The launcher">
          <Point lead="Community benchmark.">
            When you finish playing a ROME VI build, the launcher sends that session's numbers to ROME VI's community benchmark under your account:
            frame rate, memory, how it ended, the game settings, and your graphics card, processor, memory and system version. The portal publishes
            them without names, and the launcher's Settings › Privacy turns sending off.
          </Point>
          <Point lead="Problem reports.">
            The problem-report button builds text on your PC and shows it to you first; only when you press Send does it go to ROME VI support, as a
            ticket in your account's name. Names and your folders are removed before anything is sent.
          </Point>
        </Section>

        <Section id="telemetry" title="Gameplay telemetry">
          <Point lead="What is recorded.">
            While you play on a ROME VI server, the game records what your player does: your position and heading ten times a second; your actions
            (shooting, aiming, melee, reloading, getting in and out of vehicles, interactions); the path of every shot you fire (where it started and
            its direction); what your shots and blows hit (what was hit, with which weapon, where on the body and from how far); the damage you give
            and take, and your deaths; and the server's decisions on these. It is linked to your ROME VI account.
          </Point>
          <Point lead="Why.">
            To detect and prevent cheating, including building ROME VI's future anti-cheat, which needs to know what real play looks like.
          </Point>
          <Point lead="How it travels.">
            ROME VI's own code in the game sends it directly to ROME VI, about once a minute, signed in as you. It does not pass through the server
            you play on, and that server's owner cannot read it, change it or add to it.
          </Point>
          <Point lead="On by default, and your choice.">
            Telemetry is on unless you turn it off in the launcher (Settings › Privacy) or a server's owner turns it off for their server. When
            either is off, nothing is recorded or sent, and you can still join every server. A change in the launcher applies at once, even while
            you play.
          </Point>
          <Point lead="Where, and for how long.">
            It is stored with Cloudflare R2, Cloudflare's storage service, in the European Union, kept for 90 days and then deleted automatically.
            Deleting your account deletes it too.
          </Point>
          <Point lead="Deleting it.">
            You can also ask for what was already recorded to be deleted (see Your rights below).
          </Point>
        </Section>

        <Section id="servers" title="Game servers you join">
          <Point lead="Run by others.">
            ROME VI servers are run by their owners, not by the ROME VI team. When you join one, it sees your nickname, your ROME VI account id,
            your IP address, and what you do in the game, and its scripts may keep data about you (for example your money, items or bans in their
            own database).
          </Point>
          <Point lead="Profile fields you choose to share.">
            A server's scripts may ask for some of your ROME VI profile: your picture, username, nickname, email address or about text. The
            game and the launcher ask you first, with one checkbox per field, and the server gets only the fields you tick. They are sent to the
            server by the portal, never from your PC, and only while you play on that server. Your email address is shared only once you have
            confirmed it. If you do not answer within about two minutes, nothing more is shared.
          </Point>
          <Point lead="Your answers are kept.">
            We keep your answer for each server and field until you change it or delete your account, so a server does not ask you every time.
            "Don't ask again for this server" stops it asking. Profile › Servers you share with lists every server you answered,
            where you can switch each field on or off and let a server ask again. Switching a field off stops future answers, but what the server
            already received cannot be taken back: from then on it is held by the server's owner, as below.
            To know which server you are on, the portal notes the server and the time each time the launcher joins a listed server; those notes
            are deleted after two days, except the latest.
          </Point>
          <Point lead="Their responsibility.">
            What a server records and how long it keeps it is up to its owner, and that owner is responsible for it. ROME VI does not control or
            receive it. Ask the server's owner about it, or report a server that misuses it to ROME VI support.
          </Point>
          <Point lead="Discord.">
            If Discord is running on your PC, a server may show what you are doing in the game on your Discord profile. That goes from your PC to
            Discord, and Discord's own privacy policy applies.
          </Point>
        </Section>

        <Section id="why" title="Why we may use your data">
          <Point lead="To run the service you signed up for.">
            Your account, sign-ins, servers, assets, tickets, friends and messages: without them the portal and the launcher cannot work.
          </Point>
          <Point lead="To keep accounts and games safe and fair.">
            The security log, problem reports and gameplay telemetry. These rest on our legitimate interest in protecting your account and
            stopping cheating, and you can object to them (see Your rights).
          </Point>
          <Point lead="To improve ROME VI.">
            The community benchmark and the website's visit counts, also a legitimate interest. The benchmark can be turned off in the launcher,
            and the visit counts use no cookies and no names.
          </Point>
          <Point lead="Never sold.">
            We do not sell your data, show you ads, or share it with anyone except the services named on this page, which handle it for us, and the game servers you choose to share profile fields with.
          </Point>
        </Section>

        <Section id="cookies" title="Cookies">
          <p>
            The portal sets one cookie, <code>__Host-romevi_session</code>, which keeps you signed in. It is needed for the portal to work, so it
            is not optional, and there are no advertising or tracking cookies.
          </p>
        </Section>

        <Section id="services" title="Where your data is kept">
          <p>
            The portal's database runs on Railway. Files (assets, downloads, pictures) and gameplay telemetry are stored with Cloudflare R2, and
            emails are sent through Cloudflare. The website is served by Vercel, which also measures page visits and loading speed without cookies
            (Vercel Web Analytics and Speed Insights) and checks the sign-up and sign-in forms for automated requests. Some of these services
            may handle data outside your country, including in the United States, under their own data protection terms.
          </p>
        </Section>

        <Section id="deleting" title="Deleting your data">
          <p>
            Account › Delete account deletes your account and everything in it, including your benchmark sessions and your gameplay telemetry. The
            security log keeps its entries, no longer linked to your account, until they expire. You can also remove your benchmark sessions on
            their own, or end any sign-in, from the Account page.
          </p>
        </Section>

        <Section id="rights" title="Your rights">
          <p>
            You can ask for a copy of the data we hold about you, ask us to correct it or delete it, and object to how we use it, including the
            gameplay telemetry. Ask ROME VI support, below. If you live in the European Union or the United Kingdom, you can also complain to your
            country's data protection authority.
          </p>
        </Section>

        <Section id="changes" title="Changes to this page">
          <p>
            When what ROME VI records changes, this page changes with it, along with the date at the top. The launcher tells you about important
            changes before you play.
          </p>
        </Section>

        <Section id="questions" title="Questions">
          <p>
            Ask ROME VI support:{' '}
            <Link to="/support" className="font-medium text-accent-fg hover:underline">
              open a ticket
            </Link>
            .
          </p>
        </Section>
      </div>
    </div>
  );
}
