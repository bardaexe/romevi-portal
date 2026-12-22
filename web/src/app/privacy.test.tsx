// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The privacy page, and the file that tells the API which version is live and what it covers.
import { cleanup, render } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it } from 'vitest';
import { PrivacyPage } from '@/features/legal/pages/privacy';
import { PRIVACY_COVERS, PRIVACY_VERSION } from '@/lib/privacy';
import published from '../../public/privacy.json?raw';

/** The section that covers each part the anti-cheat switches on. */
const SECTIONS: Record<(typeof PRIVACY_COVERS)[number], string> = { pc_check: 'pc-check', identifiers: 'pc-identifiers' };

afterEach(cleanup);

function page(): HTMLElement {
  return render(
    <MemoryRouter>
      <PrivacyPage />
    </MemoryRouter>,
  ).container;
}

/** A section's words, one point a line. */
function words(container: HTMLElement, id: string): string {
  const section = container.querySelector(`#${id}`);
  return [...section!.querySelectorAll('h2, p')].map((line) => line.textContent!.replace(/\s+/g, ' ').trim()).join('\n');
}

it('the published file says the version and what the page covers', () => {
  expect(JSON.parse(published)).toEqual({ version: PRIVACY_VERSION, covers: [...PRIVACY_COVERS] });
  expect(page().textContent).toContain(`version ${PRIVACY_VERSION}`);
});

it('what is covered has a section, and no words of it change without a new version', async () => {
  const container = page();
  const text = ['anti-cheat', ...PRIVACY_COVERS.map((part) => SECTIONS[part])].map((id) => words(container, id)).join('\n\n');
  // Changed words? Raise PRIVACY_VERSION and public/privacy.json, then run the tests with -u.
  await expect(`${text}\n`).toMatchFileSnapshot(`./privacy-text/version-${PRIVACY_VERSION}.txt`);
});
