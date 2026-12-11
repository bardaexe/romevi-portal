import { useEffect } from 'react';

export function useTitle(title: string) {
  useEffect(() => {
    document.title = title ? `${title} · LeonidaMP` : 'LeonidaMP Portal';
  }, [title]);
}
