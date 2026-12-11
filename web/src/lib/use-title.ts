import { useEffect } from 'react';

export function useTitle(title: string) {
  useEffect(() => {
    document.title = title ? `${title} · ROME VI` : 'ROME VI Portal';
  }, [title]);
}
