import { ChevronRight, Compass, TriangleAlert } from 'lucide-react';
import { useEffect, useRef, type ReactNode } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { toast } from 'sonner';
import { buttonClass } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy';
import { Empty } from '@/components/ui/empty';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/cn';
import { useDocMeta } from './meta';

/** The column guides and entries are read in. */
export const DOC_COLUMN = 'mx-auto w-full max-w-[780px]';

/**
 * HTML made by the build. Links to the site move within the app, code blocks' copy buttons copy,
 * and an address with #part scrolls there once the HTML is in.
 */
export function Prose({ html, className, inline = false }: { html: string; className?: string; inline?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const location = useLocation();

  useEffect(() => {
    if (!location.hash || inline) return;
    const el = document.getElementById(decodeURIComponent(location.hash.slice(1)));
    if (el) requestAnimationFrame(() => el.scrollIntoView({ block: 'start' }));
  }, [html, location.hash, inline]);

  const Tag = inline ? 'span' : 'div';
  return (
    <Tag
      ref={ref as never}
      className={cn(inline ? 'doc-inline' : 'doc-prose', className)}
      dangerouslySetInnerHTML={{ __html: html }}
      onClick={async (e) => {
        const target = e.target as HTMLElement;
        const copy = target.closest<HTMLButtonElement>('.doc-copy');
        if (copy) {
          const code = copy.closest('.doc-code')?.querySelector('pre')?.textContent ?? '';
          try {
            await navigator.clipboard.writeText(code);
            copy.setAttribute('data-copied', '');
            copy.setAttribute('aria-label', 'Copied');
            setTimeout(() => {
              copy.removeAttribute('data-copied');
              copy.setAttribute('aria-label', 'Copy code');
            }, 1600);
          } catch {
            toast.error('Copying failed. Select the code and copy it yourself.');
          }
          return;
        }
        const link = target.closest<HTMLAnchorElement>('a[href]');
        if (!link || link.target === '_blank' || e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
        const href = link.getAttribute('href')!;
        if (href.startsWith('/') && !href.startsWith('//')) {
          e.preventDefault();
          navigate(href);
        } else if (href.startsWith('#')) {
          e.preventDefault();
          navigate({ hash: href }, { replace: true });
          document.getElementById(href.slice(1))?.scrollIntoView({ block: 'start' });
        }
      }}
    />
  );
}

export function Crumbs({ items }: { items: { to?: string; label: string }[] }) {
  return (
    <nav aria-label="Breadcrumbs" className="flex flex-wrap items-center gap-1 pt-8 text-secondary text-fg-3 lg:pt-10">
      {items.map((item, i) => (
        <span key={i} className="flex min-w-0 items-center gap-1">
          {i > 0 && <ChevronRight className="size-3.5 shrink-0 text-fg-4" />}
          {item.to ? (
            <Link to={item.to} className="truncate hover:text-fg">
              {item.label}
            </Link>
          ) : (
            <span className="truncate text-fg-2">{item.label}</span>
          )}
        </span>
      ))}
    </nav>
  );
}

export function PageTitle({ title, lead, mono = false, children }: { title: ReactNode; lead?: ReactNode; mono?: boolean; children?: ReactNode }) {
  return (
    <header className="mt-3 mb-8">
      <h1 className={cn('text-fg', mono ? 'font-mono text-[24px] leading-[32px] font-semibold break-all sm:text-[28px] sm:leading-[36px]' : 'font-display text-[30px] leading-[38px] font-semibold tracking-[-0.015em] sm:text-[34px] sm:leading-[42px]')}>{title}</h1>
      {children && <div className="mt-3 flex flex-wrap items-center gap-1.5">{children}</div>}
      {lead && <div className="mt-3 text-lead text-fg-2">{lead}</div>}
    </header>
  );
}

export function DocsNotFound({ what = 'page' }: { what?: string }) {
  useDocMeta('Not found', '', '/docs');
  return (
    <Empty icon={Compass} title="Nothing here" action={<Link to="/docs" className={buttonClass()}>The docs’ home</Link>}>
      There is no such {what} in the docs. Search with Ctrl K.
    </Empty>
  );
}

export function LoadFailed({ error }: { error: unknown }) {
  return (
    <Empty icon={TriangleAlert} title="This did not load" action={<button type="button" className={buttonClass()} onClick={() => location.reload()}>Try again</button>}>
      {error instanceof Error ? error.message : 'Check your connection.'}
    </Empty>
  );
}

export function PageSkeleton() {
  return (
    <div className={cn(DOC_COLUMN, 'pt-12')} aria-busy="true" aria-label="Loading">
      <Skeleton className="h-9 w-2/3" />
      <Skeleton className="mt-4 h-5 w-full" />
      <div className="mt-10 space-y-3">
        {['w-full', 'w-11/12', 'w-4/5', 'w-full', 'w-3/4', 'w-11/12', 'w-2/3', 'w-5/6'].map((w, i) => (
          <Skeleton key={i} className={cn('h-4', w)} />
        ))}
      </div>
    </div>
  );
}

/** A value to copy: a hash, a name. */
export function CopyValue({ value, label, className }: { value: string; label?: string; className?: string }) {
  return (
    <span className={cn('inline-flex max-w-full items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 pr-0.5 pl-2.5', className)}>
      {label && <span className="text-caption text-fg-4">{label}</span>}
      <code className="min-w-0 truncate font-mono text-[13px] text-fg">{value}</code>
      <CopyButton value={value} label={`Copy ${label ?? value}`} className="size-7 pointer-coarse:size-10" />
    </span>
  );
}

/** A heading for a part of an entry's page. */
export function PartTitle({ children, id }: { children: ReactNode; id?: string }) {
  return (
    <h2 id={id} className="mt-10 mb-3 scroll-mt-24 font-display text-[18px] leading-[26px] font-semibold text-fg">
      {children}
    </h2>
  );
}

/** A code block drawn by the page rather than the build: the same look, a copy button. */
export function CodeBox({ code, label, children }: { code: string; label?: string; children?: ReactNode }) {
  return (
    <div className="doc-code">
      <div className="doc-code-bar">
        <span>{label}</span>
        <CopyButton value={code} label="Copy code" className="size-7 pointer-coarse:size-10" />
      </div>
      <pre>
        <code>{children ?? code}</code>
      </pre>
    </div>
  );
}
