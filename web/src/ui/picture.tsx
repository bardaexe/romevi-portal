// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState, type ImgHTMLAttributes } from 'react';
import { classNames } from '@/lib/class-names';

/**
 * A large picture (a server's banner) that fades in once it has loaded, so it never
 * paints in strips. One already in the cache shows at once, without the fade. Nothing is shown,
 * and nothing is left behind, if it fails.
 */
export function Picture({ className, onLoad, onError, ...props }: ImgHTMLAttributes<HTMLImageElement>) {
  const [state, setState] = useState<'loading' | 'shown' | 'failed'>('loading');
  if (state === 'failed') return null;
  return (
    <img
      alt=""
      decoding="async"
      draggable={false}
      {...props}
      ref={(image) => {
        // Cached: complete before React attached onLoad.
        if (image?.complete && image.naturalWidth > 0 && state === 'loading') setState('shown');
      }}
      onLoad={(e) => {
        setState('shown');
        onLoad?.(e);
      }}
      onError={(e) => {
        setState('failed');
        onError?.(e);
      }}
      className={classNames('transition-opacity duration-300 ease-out motion-reduce:transition-none', state === 'shown' ? 'opacity-100' : 'opacity-0', className)}
    />
  );
}

export { ServerIcon } from '@romevi/social/ui/server-icon';
