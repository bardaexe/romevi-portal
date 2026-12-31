// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import { LegalPage, Point, Section } from '../components/legal-page';

/*
 * The privacy policy. Public: anyone can read it, signed in or not, so it has its own plain
 * layout (the ground colour, the wordmark, one readable column) instead of the app shell.
 * Points open with a bold lead, as the launcher's legal notice does. When what ROME VI records
 * changes, change this page and its date in the same commit.
 */

const UPDATED = '30 December 2026';

export function PrivacyPage() {
  return (
    <LegalPage
      title="Privacy"
      updated={UPDATED}
      intro={
        <>
          ROME VI (Runtime Online Modding Engine VI) is a multiplayer mod: this portal, the launcher and the game client are made by the ROME VI
          team. This page says what they record about you, why, where it is kept and for how long.
        </>
      }
    >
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

      <WhatTheProgramsRecord />

      <ModsOnServers />

      <RunningAServer />

      <Section id="why" title="Why we may use your data">
        <Point lead="To run the service you signed up for.">
          Your account, sign-ins, servers, assets, tickets, friends and messages: without them the portal and the launcher cannot work.
        </Point>
        <Point lead="To keep accounts and games safe and fair.">
          The security log and problem reports. These rest on our legitimate interest in protecting your account and stopping cheating, and you
          can object to them (see Your rights). Gameplay telemetry rests on the same interest. It is part of the terms of playing on servers,
          shown and accepted before the first join (see Gameplay telemetry).
        </Point>
        <Point lead="To improve ROME VI.">
          The community benchmark and the website's visit counts, also a legitimate interest. The benchmark can be turned off in the launcher,
          and the visit counts use no cookies and no names.
        </Point>
        <Point lead="Never sold.">
          We do not sell your data, show you ads, or share it with anyone except the services named on this page, which handle it for us, and the game servers you join.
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
          You can ask for a copy of the data we hold about you, ask us to correct it or delete it, and object to how we use it. Ask
          ROME VI support, below. If you live in the European Union or the United Kingdom, you can also complain to your country's data
          protection authority.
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
    </LegalPage>
  );
}

/** What the launcher, gameplay telemetry and the servers you join record. */
function WhatTheProgramsRecord() {
  return (
    <>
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
          (shooting, aiming, melee, reloading, changing weapons, jumping, climbing, falling, getting in and out of vehicles, picking things up,
          using doors, and explosions and fires you cause); the path of every shot you fire (where it started and its direction); what your shots and blows hit (what was hit, with which weapon, where on the body and from how far); the damage you give
          and take, and your deaths; and what the server decided and told your game (such as damage, respawns, positions, weapons, vehicles and
          doors). Each record is kept with the time, the server and your game's version, and names the ROME VI accounts of other players it
          involves. It is linked to your ROME VI account. Your chat, what you type and your voice are not part of it.
        </Point>
        <Point lead="Why.">
          To detect and prevent cheating, including building ROME VI's future anti-cheat, which needs to know what real play looks like.
        </Point>
        <Point lead="How it travels.">
          ROME VI's own code in the game sends it directly to ROME VI, about once a minute, signed in as you. It does not pass through the server
          you play on, and that server's owner cannot read it, change it or add to it.
        </Point>
        <Point lead="Part of playing on servers.">
          Gameplay telemetry is part of the terms of playing on ROME VI servers. The launcher shows you what is recorded before you join your
          first server, and you accept it there. If you do not accept, you cannot play on servers and nothing is recorded; the rest of the
          launcher works without it. There is no setting that turns it off. When what is recorded changes, the launcher asks you again.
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
        <Point lead="What the launcher asks you before you join.">
          One window lists everything a server asks for, each thing with a choice of its own. All of it is set to Allow when the window opens,
          except your email address. Nothing is allowed before you press the button to join, and you can set any of it to Don&apos;t allow
          first and still join. If you cancel or close the window, nothing is allowed.
        </Point>
        <Point lead="Profile fields.">
          Every server you join gets your picture, username and nickname. A server may also ask for your email address and your about text.
          The launcher asks you before you join, each on its own, and the server gets only what you allow. They are sent to the server by the
          portal, never from your PC, and only while you play on that server. Your email address is shared only once you have confirmed it. We
          keep your answer for each server until you change it or delete your account; you can change it in the launcher under Settings,
          General, Privacy, or on the portal. Switching a field off stops future answers, but what the server already received cannot be taken
          back.
        </Point>
        <Point lead="Which server you are on.">
          To know which server you are on, the portal notes the server and the time each time the launcher joins a listed server; those notes
          are deleted after two days, except the latest.
        </Point>
        <Point lead="Screenshots.">
          A server may ask for screenshots of your game. The launcher asks you before you join, and you can join without allowing it. If you
          allow the server, it can take more without asking again, and nothing in the game shows it. The launcher says when a server last took
          one. The pictures go to that server, not to ROME VI, and its owner is responsible for them. Your answer is kept on your PC only, for
          that server or for one visit, as you choose; a server that asks for a screenshot learns whether it gets one. You can take it back in
          the launcher under Settings, General, Privacy. That stops later screenshots, not ones the server already has.
        </Point>
        <Point lead="Microphone recordings.">
          A server may ask to record your microphone. The launcher asks you before you join, separately from everything else, and you can join
          without allowing it. If you allow it, the server can record your microphone while you play there, and your voice can also be in
          recordings it makes of other players' games. Nothing in the game shows that it records; the launcher does, under Settings, General,
          Privacy, where you can end it. It does not show when your voice is in a recording of another player's game. The recording goes to
          that server, not to ROME VI, and its owner is responsible for it and decides how long it is kept. The server can also play it to
          other players, who are not told that it is a recording. People near you can be heard in it too. Your answer is kept on your PC, for
          that server or for one visit, as you choose; while you play there, the server is told whether your voice may be recorded. You can
          take it back in the same place, which also ends a recording under way. It does not delete recordings the server already has.
        </Point>
        <Point lead="Recordings of your game's picture and sound.">
          A server may ask to record your game's picture and sound. The launcher asks you before you join, separately from everything else,
          and you can join without allowing it. Nothing in the game shows that it records; the launcher does, under Settings, General,
          Privacy, where you can end it. In the recording are the game's picture, also what a server puts on your in-game phone, the game's
          sound with what the server's pages play, and the voices of players who allowed this server to record their microphone, yours
          included. Not in it are the voices of everyone else, the picture of pages a server shows over your game, Home, and other programs on
          your PC. The recording goes to that server, not to ROME VI, and its owner is responsible for it and decides how long it is kept.
          Your answer is kept on your PC only, for that server or for one visit, as you choose; you can take it back in the same place. That
          does not delete recordings the server already has.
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
    </>
  );
}

/** What the server panel keeps, here and on the server. */
function RunningAServer() {
  return (
    <Section id="your-server" title="If you run a server">
      <Point lead="Controlling a server from the portal.">
        If you run a server, you and the people you add can control it from its page here. We keep who you added and their rights until you
        remove them or delete the server, and a log of every action: who did it, when, what kind, what it was done to (such as a file's name
        or a player's number or id on that server) and whether it worked. We keep that log for 400 days. What an action carries, such as
        settings, passwords, console lines, player lists and backups, passes through the portal and is not stored here.
      </Point>
      <Point lead="A server's whitelist.">
        If you put players on your server's whitelist here, we keep their accounts, your note, the end date, and who added them when. Your server
        gets the accounts, names and end dates, not the notes, and keeps them. We delete an entry when you remove it, 30 days after its end, and
        with the account or the server. The people you gave the right see the list and the notes; the player does not.
      </Point>
      <Point lead="Server statistics.">
        A server sends us sums by the hour: how many played and for how long, joins and ways of leaving, speed, memory and crashes. They name
        no player. We keep them for 400 days; the server's owner can turn them off or delete them.
      </Point>
      <Point lead="On the server itself.">
        A server's owner keeps its log for 30 days (with players' names and what they did there), and notes and warnings about players until
        they delete them. These are on the owner's machine, not with us; ask the owner about them.
      </Point>
    </Section>
  );
}

/** What is recorded where when a server has mods that every player on it needs. */
function ModsOnServers() {
  return (
    <Section id="mods" title="Mods on servers">
      <Point lead="Where mods come from.">
        After you allow a server's mods, the launcher downloads them from where they are: GitHub, GitLab, Codeberg, ViperMods, or the server itself.
        That site or server sees your IP address, the file you ask for and that ROME VI's launcher asks. We do not see it, and their own
        privacy rules apply.
      </Point>
      <Point lead="Your answers.">
        Which mods you allowed on which server is kept on your PC only. The server learns that you have its mods, and, if the game closed
        right after it loaded a program and you try again, which one.
      </Point>
      <Point lead="The list of blocked mods.">
        Before you join a server with mods, and every five minutes while you play there, the launcher gets our list of blocked mods. The portal
        sees your IP address, as with every request. The request does not say which server or which mods it is for.
      </Point>
      <Point lead="The check on your PC.">
        The launcher checks every program, and every mod it downloads from a mod site, and on Windows asks your virus scanner about it. Files
        that come from the server itself are only compared with the server's list. ROME VI does not get the result. Your virus scanner may send
        files to its maker, depending on its settings.
      </Point>
      <Point lead="Reports.">
        When you report a mod, we keep your account, the mod's name, file fingerprint and page, the server you name, your reason and what you
        write, and which staff member closed it. Staff see it; the mod's creator and the server's owner are not told who reported. Your reports
        are deleted with your account.
      </Point>
      <Point lead="Blocks.">
        A block names a file, a mod's page, a creator's name at a site, or a source, with a short public reason. This list is public. Who
        blocked it and the internal notes are seen by staff only.
      </Point>
    </Section>
  );
}
