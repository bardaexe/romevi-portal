// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Messages on screen: for the friends list, which loads on first use. Kept apart from index.ts
// so the shell, which needs the chat context, does not carry them in its first load.
export { NewGroup } from './components/new-group';
export { Thread } from './components/thread';
