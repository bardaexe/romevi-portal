// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ChatClient } from '@romevi/social';

/**
 * Stream's own client, loaded the first time it is needed, so pages that never touch messages do not
 * carry it. Only the website has it: its licence does not go with the launcher's.
 */
export async function streamClient(apiKey: string): Promise<ChatClient> {
  const { StreamChat } = await import('stream-chat');
  return new StreamChat(apiKey);
}
