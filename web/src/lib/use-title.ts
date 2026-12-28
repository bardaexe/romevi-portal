// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from 'react';

/** The `<head>` element `selector` finds, made as `make` says when there is none. */
function headElement(selector: string, make: () => HTMLElement) {
  const found = document.head.querySelector<HTMLElement>(selector);
  if (found) return found;
  const made = make();
  document.head.append(made);
  return made;
}

function setMeta(name: string, content: string | undefined) {
  if (!content) return document.head.querySelector(`meta[name="${name}"]`)?.remove();
  headElement(`meta[name="${name}"]`, () => {
    const meta = document.createElement('meta');
    meta.setAttribute('name', name);
    return meta;
  }).setAttribute('content', content);
}

function setCanonical(address: string | undefined) {
  if (!address) return document.head.querySelector('link[rel="canonical"]')?.remove();
  headElement('link[rel="canonical"]', () => {
    const link = document.createElement('link');
    link.setAttribute('rel', 'canonical');
    return link;
  }).setAttribute('href', address);
}

/** A page's title. What an earlier page said about itself (its description, its address) goes. */
export function useTitle(title: string) {
  useHead({ title: title ? `${title} · ROME VI` : 'ROME VI Portal' });
}

/** What search engines read of a page: its whole title, its description and its one address. */
export function useHead({ title, description, address, hidden }: { title: string; description?: string; address?: string; hidden?: boolean }) {
  useEffect(() => {
    document.title = title;
    setMeta('description', description);
    setMeta('robots', hidden ? 'noindex' : undefined);
    setCanonical(address);
  }, [title, description, address, hidden]);
}
