import { cva, type VariantProps } from 'class-variance-authority';
import type { HTMLAttributes } from 'react';
import { cn } from '@/lib/cn';

const badge = cva('inline-flex items-center gap-1.5 rounded-md px-2 py-0.5 text-xs font-medium', {
  variants: {
    tone: {
      neutral: 'bg-white/6 text-muted',
      accent: 'bg-accent-soft text-accent',
      ok: 'bg-ok/12 text-ok',
      warn: 'bg-warn/12 text-warn',
      danger: 'bg-danger/12 text-danger',
    },
  },
  defaultVariants: { tone: 'neutral' },
});

export function Badge({ className, tone, ...props }: HTMLAttributes<HTMLSpanElement> & VariantProps<typeof badge>) {
  return <span className={cn(badge({ tone }), className)} {...props} />;
}

/** A status dot that pulses gently while live. */
export function LiveDot({ live }: { live: boolean }) {
  return (
    <span className="relative inline-flex size-2">
      {live && <span className="absolute inset-0 animate-ping rounded-full bg-ok/60 [animation-duration:2s] motion-reduce:hidden" />}
      <span className={cn('relative inline-flex size-2 rounded-full', live ? 'bg-ok' : 'bg-faint')} />
    </span>
  );
}
