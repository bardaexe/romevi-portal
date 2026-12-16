// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { SendHorizontal } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { Button } from '@/ui/button';

/** The tallest the message box grows as you type; past it, it scrolls. */
const MAX_HEIGHT_PX = 180;

/** The longest message the chat sends, in characters. */
const MAX_MESSAGE = 2000;

/** The box a message is written in: Enter sends, Shift+Enter starts a new line. */
export function Composer({ onSend, sending, disabled, placeholder }: { onSend: (text: string) => Promise<boolean>; sending: boolean; disabled: boolean; placeholder: string }) {
  const [text, setText] = useState('');
  const box = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    element.style.height = 'auto';
    element.style.height = `${Math.min(element.scrollHeight, MAX_HEIGHT_PX)}px`;
  }, [text]);
  const submit = async () => {
    const trimmed = text.trim();
    if (!trimmed || sending || trimmed.length > MAX_MESSAGE) return;
    if (await onSend(trimmed)) setText('');
    box.current?.focus();
  };
  return (
    <form
      className="shrink-0 border-t border-line p-2"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div className="flex items-end gap-2 rounded-lg border border-line bg-fill-1 py-1.5 pr-1.5 pl-3 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
        <textarea
          ref={box}
          rows={1}
          value={text}
          disabled={disabled}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void submit();
            }
          }}
          placeholder={placeholder}
          aria-label={placeholder}
          maxLength={MAX_MESSAGE}
          className="max-h-[180px] min-h-8 flex-1 resize-none bg-transparent py-1.5 text-body text-fg placeholder:text-fg-4 focus:outline-none"
        />
        <Button type="submit" size="icon-sm" variant="primary" aria-label="Send" loading={sending} disabled={!text.trim() || disabled}>
          <SendHorizontal />
        </Button>
      </div>
      {text.length > MAX_MESSAGE - 200 && <p className="pt-1 pl-1 text-caption text-fg-4">{MAX_MESSAGE - text.length} characters left</p>}
    </form>
  );
}
