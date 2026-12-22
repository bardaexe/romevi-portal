// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import { Point, Section } from './legal-page';

/*
 * What the anti-cheat receives, in three parts that go live separately: the service itself, once it
 * is connected to the portal, then the PC check, then the PC's identifiers. The page names a part
 * before it goes live: any change here raises PRIVACY_VERSION (lib/privacy.ts). It says what is
 * read, kept and why; how anything is judged is not published.
 */

const LINK = 'font-medium text-accent-fg hover:underline';

/** Live before the anti-cheat service is connected to the portal at all. */
export function AntiCheat() {
  return (
    <Section id="anti-cheat" title="The anti-cheat">
      <Point lead="Why.">
        To keep cheating off the servers. When you start the game to play on servers, ROME VI's anti-cheat runs beside it, and it ends when the game
        ends. It is part of playing on servers: you cannot turn it off and play on servers that ask for it.
      </Point>
      <Point lead="What it receives.">
        Your ROME VI account id. What it finds about the files and the process of the game: whether they are as ROME VI made them. And with each
        play session, when it began and ended, the servers you joined, the version of the anti-cheat, and whether you play on Windows or Linux.
      </Point>
      <Point lead="Your IP address.">
        It is kept as a scrambled value only, for 30 days. It is never a reason for a ban.
      </Point>
      <Point lead="For how long.">
        Play sessions and what was found in them are kept for 30 days. What belongs to a case about cheating is kept until a person has decided it,
        and 24 months after. If you delete your account, it is deleted too, except what a ban in force or a case that is not decided yet needs.
      </Point>
      <Point lead="Who sees it.">
        Only the ROME VI staff who decide such cases, and each look at a case is recorded. A server's owner sees whether your session is in order,
        not what was found.
      </Point>
    </Section>
  );
}

/** Covers `pc_check`. */
export function PcCheck() {
  return (
    <Section id="pc-check" title="The PC check">
      <Point lead="Why.">
        To confirm that you play on a real PC that started securely. It is there to protect servers from cheating, and a server can choose to let in
        only PCs that are confirmed. The check runs when you start the game to play on servers, not while you play. It is part of playing on
        servers: you cannot turn it off and play on them.
      </Point>
      <Point lead="What is read.">
        Whether your PC has a TPM (a security chip) and which version. Whether Secure Boot is on. Whether Windows started by UEFI. Whether Windows
        runs in a virtual machine. Whether two settings of Windows are on: memory integrity and test signing.
      </Point>
      <Point lead="What our service sees but does not keep as it is.">
        The certificate and the public key of your TPM. They are unique to your PC. And the part of your PC's own record of its start that is
        about Secure Boot, with the certificates your PC started with. Those are nearly always Microsoft's; if you made keys of your own, they can
        contain a name you put in them.
      </Point>
      <Point lead="What is kept, and for how long.">
        The result, the maker of your TPM, and what Windows said about the points above. They are kept with that play session for 30 days.
      </Point>
      <Point lead="If your PC cannot be confirmed.">
        That is not a ban, and nobody accuses you of anything. You can play on every server that does not ask for a confirmed PC; on Linux, on the
        servers that allow Linux. The launcher tells you what to do, for example to switch on Secure Boot or the TPM in your PC's settings, to
        install updates, or to restart. If your PC is in order and still cannot prove it, your account and your PC get a pass for a limited time,
        once; that it was given is kept for 12 months. If it keeps failing,{' '}
        <Link to="/support" className={LINK}>
          open a ticket
        </Link>
        : it can be ours to fix.
      </Point>
    </Section>
  );
}

/** Covers `identifiers`. */
export function PcIdentifiers() {
  return (
    <Section id="pc-identifiers" title="Recognising your PC">
      <Point lead="Why.">
        To recognise a PC that was banned, also when it comes back with a new account. And to give each server a name for your PC, so it can tell
        that it is the same PC again; every server gets a different name, and only that server knows it. There is no other use: no advertising, and
        it is never sold. It is part of playing on servers: you cannot turn it off and play on them.
      </Point>
      <Point lead="What is kept, as scrambled values only.">
        Identifiers of your PC's hardware and of your Windows installation. Your PC turns each of them into a scrambled value (a keyed hash) before
        anything is sent. The identifiers themselves never leave your PC, except for what the PC check above names, which our service sees and does
        not keep as it is.
      </Point>
      <Point lead="A mark in the launcher's folder.">
        A file with a random text that ROME VI made. It says nothing about you or your PC, and it is removed when you uninstall the launcher.
      </Point>
      <Point lead="For how long.">
        12 months after your account last played. For a ban, as long as the ban holds and 12 months after it ends. If you delete your account, it is
        deleted at once, except what a ban in force or a case that is not decided yet needs.
      </Point>
      <Point lead="A ban can hold for a PC.">
        Not only for an account. Another account that plays on that PC can then be refused too, also when the PC is shared or was bought used. No
        machine decides alone that someone is banned from every server: a person approves each such ban.
      </Point>
      <Point lead="How to appeal.">
        The message that refuses you has a case number and a link to appeal. A person reads your appeal. If you bought the PC used, or share it, say
        so there, also when you were never banned yourself: an appeal can free the PC. You can appeal each ban once, and once more when there are new
        facts.
      </Point>
      <Point lead="What is stored about you.">
        You can ask{' '}
        <Link to="/support" className={LINK}>
          ROME VI support
        </Link>{' '}
        what the anti-cheat, the PC check and this part have stored about you.
      </Point>
    </Section>
  );
}
