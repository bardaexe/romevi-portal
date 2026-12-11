import { useState } from 'react';
import { cn } from '@/lib/cn';

/** A person's profile picture, or the first letter of their name when they have none. */
export function Avatar({ name, url, className }: { name: string; url: string | null; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null);
  const shown = url && broken !== url ? url : null;
  return (
    <span
      className={cn(
        'grid size-8 shrink-0 place-items-center overflow-hidden rounded-md bg-fill-3 font-display text-body font-bold text-fg',
        className,
      )}
    >
      {shown ? (
        <img src={shown} alt="" className="size-full object-cover" draggable={false} onError={() => setBroken(shown)} />
      ) : (
        <span aria-hidden>{name.slice(0, 1).toUpperCase()}</span>
      )}
    </span>
  );
}
