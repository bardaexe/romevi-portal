import { cn } from '@/lib/cn';

/** Usage against a plan limit. No limit: a calm full bar labelled unlimited. */
export function Meter({ used, max, label, format = String }: { used: number; max: number | null; label: string; format?: (n: number) => string }) {
  const fraction = max === null ? 0 : max === 0 ? 1 : Math.min(1, used / max);
  const tone = fraction >= 1 ? 'bg-danger' : fraction >= 0.8 ? 'bg-warn' : 'bg-accent';
  return (
    <div>
      <div className="mb-2 flex items-baseline justify-between text-sm">
        <span className="text-muted">{label}</span>
        <span className="tabular text-fg">
          {format(used)}
          <span className="text-faint"> / {max === null ? '∞' : format(max)}</span>
        </span>
      </div>
      <div className="h-1.5 overflow-hidden rounded-full bg-white/6" role="meter" aria-label={label} aria-valuenow={used} aria-valuemin={0} aria-valuemax={max ?? undefined}>
        <div
          className={cn('h-full origin-left rounded-full transition-transform duration-500 ease-[var(--ease-out)]', max === null ? 'bg-white/10' : tone)}
          style={{ transform: `scaleX(${max === null ? 1 : fraction})` }}
        />
      </div>
    </div>
  );
}
