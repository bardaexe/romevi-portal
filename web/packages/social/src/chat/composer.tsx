// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { SendHorizontal } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { useText } from '../text';
import { Button } from '../ui/button';

/** The tallest the message box grows as you type; past it, it scrolls. */
const MAX_HEIGHT_PX = 180;

/** The longest message the chat sends, in characters. */
const MAX_MESSAGE = 2000;
/** With fewer characters left than this, the box says how many. */
const SHOW_LEFT_BELOW = 200;

/** The box a message is written in: Enter sends, Shift+Enter starts a new line. */
export function Composer({ onSend, sending, disabled, placeholder }: { onSend: (text: string) => Promise<boolean>; sending: boolean; disabled: boolean; placeholder: string }) {
  const text = useText();
  const [written, setWritten] = useState('');
  const box = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    element.style.height = 'auto';
    element.style.height = `${Math.min(element.scrollHeight, MAX_HEIGHT_PX)}px`;
  }, [written]);
  const submit = async () => {
    const trimmed = written.trim();
    if (!trimmed || sending || trimmed.length > MAX_MESSAGE) return;
    if (await onSend(trimmed)) setWritten('');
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
      <div className="flex items-end gap-2 rounded-lg border border-line bg-fill-1 py-1.5 pe-1.5 ps-3 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
        <textarea
          ref={box}
          rows={1}
          value={written}
          disabled={disabled}
          onChange={(e) => setWritten(e.target.value)}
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
        <Button type="submit" size="icon-sm" variant="primary" aria-label={text('chat.send')} loading={sending} disabled={!written.trim() || disabled}>
          <SendHorizontal className="rtl:-scale-x-100" />
        </Button>
      </div>
      {written.length > MAX_MESSAGE - SHOW_LEFT_BELOW && <p className="pt-1 ps-1 text-caption text-fg-4">{text('chat.charactersLeft', { count: MAX_MESSAGE - written.length })}</p>}
    </form>
  );
}
