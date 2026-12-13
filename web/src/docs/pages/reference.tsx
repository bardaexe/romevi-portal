import { ArrowRight, Search } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Link, Navigate, useParams } from 'react-router';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/cn';
import { CodeBox, Crumbs, DOC_COLUMN, DocsNotFound, LoadFailed, PageSkeleton, PageTitle, PartTitle, Prose } from '../components';
import { manifest, refUrl, useNatives, useReference } from '../data';
import { useDocMeta } from '../meta';
import type { Param, RefEntry } from '../types';

const SIDE_LABEL: Record<string, string> = {
  server: 'Server scripts',
  ingame: 'In-game',
  legacy: 'Legacy client',
  'server.cfg': 'server.cfg',
  console: 'Console',
  resource: 'Resources',
  player: 'Players',
  resources: 'Resources hear it',
  game: 'Sent to games',
  internal: 'Internal',
};

/** Retired (refused), ignored, read: a word and a tone. */
export function statusBadge(status: string | undefined) {
  switch (status) {
    case 'refused':
      return <Badge tone="danger">Retired</Badge>;
    case 'ignored':
      return <Badge tone="warn">Ignored</Badge>;
    case 'ignored-with-note':
      return <Badge tone="warn">Ignored, with a warning</Badge>;
    case 'read':
    case 'active':
      return null;
    default:
      return status ? <Badge>{status}</Badge> : null;
  }
}

function kindInfo(kind: string) {
  // In-game and legacy functions are listed with the functions.
  const k = kind === 'ingame' || kind === 'legacy' ? 'function' : kind;
  return manifest.referenceKinds.find((r) => r.kind === k);
}

/* /docs/reference */

export function ReferenceHome() {
  useDocMeta('Reference', 'Every Lua function, event, console command, setting and manifest key of ROME VI, and the game natives.', '/docs/reference');
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { label: 'Reference' }]} />
      <PageTitle title="Reference" lead="Every function, event, command, setting and manifest key, generated from ROME VI’s code. The guides explain how things fit together; these pages list every parameter." />
      <div className="grid gap-3 sm:grid-cols-2">
        {manifest.referenceKinds.map((k) => (
          <Link key={k.kind} to={`/docs/reference/${k.kind}`} className="group rounded-lg border border-line p-4 transition-colors hover:border-line-2 hover:bg-fill-1">
            <div className="flex items-baseline justify-between gap-3">
              <span className="font-display text-lead font-semibold text-fg group-hover:text-accent-fg">{k.title}</span>
              <span className="text-caption text-fg-4 tabular-nums">{k.count}</span>
            </div>
            <Prose inline html={k.description} className="mt-1 block text-secondary text-fg-3" />
          </Link>
        ))}
        <Link to="/docs/natives" className="group rounded-lg border border-line p-4 transition-colors hover:border-line-2 hover:bg-fill-1">
          <div className="flex items-baseline justify-between gap-3">
            <span className="font-display text-lead font-semibold text-fg group-hover:text-accent-fg">Game natives</span>
            <span className="text-caption text-fg-4 tabular-nums">{manifest.natives.count.toLocaleString('en')}</span>
          </div>
          <p className="mt-1 text-secondary text-fg-3">GTA VI’s own script functions, run in a player’s game from the server.</p>
        </Link>
      </div>
    </div>
  );
}

/* /docs/reference/:kind */

export function ReferenceKind() {
  const { kind = '' } = useParams();
  const info = kindInfo(kind);
  const { data, error, isPending } = useReference();
  const [filter, setFilter] = useState('');
  useDocMeta(info?.title ?? 'Reference', info ? `ROME VI ${info.title.toLowerCase()}: ${info.description.replace(/<[^>]+>/g, '')}` : '', `/docs/reference/${kind}`);
  const groups = useMemo(() => {
    if (!data || !info) return [];
    const f = filter.trim().toLowerCase();
    const list = data.entries.filter((e) => kindInfo(e.kind)?.kind === info.kind && (!f || e.name.toLowerCase().includes(f) || e.summary.toLowerCase().includes(f)));
    const map = new Map<string, RefEntry[]>();
    for (const e of list) {
      if (!map.has(e.group)) map.set(e.group, []);
      map.get(e.group)!.push(e);
    }
    for (const entries of map.values()) entries.sort((a, b) => a.name.localeCompare(b.name));
    return [...map];
  }, [data, info, filter]);

  if (!info) return <DocsNotFound what="part of the reference" />;
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { label: info.title }]} />
      <PageTitle title={info.title} lead={<Prose inline html={info.description} />} />
      <div className="relative mb-6">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
        <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder={`Filter ${info.count} ${info.title.toLowerCase()}`} aria-label="Filter" className="pl-9" />
      </div>
      {isPending ? (
        <PageSkeleton />
      ) : error ? (
        <LoadFailed error={error} />
      ) : groups.length === 0 ? (
        <p className="py-10 text-center text-body text-fg-3">Nothing matches.</p>
      ) : (
        groups.map(([group, entries]) => (
          <section key={group} className="mb-8">
            <h2 className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{group}</h2>
            <ul className="divide-y divide-line rounded-lg border border-line">
              {entries.map((e) => (
                <li key={e.id}>
                  <Link to={refUrl(e.id)} className="group flex flex-col gap-0.5 px-4 py-2.5 transition-colors hover:bg-fill-1 sm:flex-row sm:items-baseline sm:gap-4">
                    <span className="flex shrink-0 items-center gap-2 sm:w-[240px]">
                      <code className="truncate font-mono text-[13px] text-fg group-hover:text-accent-fg">{e.name}</code>
                      {statusBadge(e.status)}
                    </span>
                    <Prose inline html={e.summary} className="min-w-0 text-secondary text-fg-3" />
                  </Link>
                </li>
              ))}
            </ul>
          </section>
        ))
      )}
    </div>
  );
}

/* /docs/reference/:kind/:name */

function ParamTable({ params, kind }: { params: Param[]; kind: 'param' | 'field' | 'option' }) {
  return (
    <div className="doc-table">
      <table>
        <thead>
          <tr>
            <th>{kind === 'option' ? 'Option' : 'Name'}</th>
            <th>{kind === 'option' ? 'Value' : 'Type'}</th>
            <th className="w-full">What it is</th>
          </tr>
        </thead>
        <tbody>
          {params.map((p) => (
            <tr key={p.name}>
              <td>
                <code className="font-mono text-[13px] text-fg">{p.name}</code>
                {p.optional && <span className="ml-1.5 text-caption text-fg-4">optional</span>}
              </td>
              <td>
                <code className="font-mono text-[13px] whitespace-nowrap text-accent-fg">{p.type}</code>
              </td>
              <td>
                <Prose inline html={p.doc || '<span class="text-fg-4">—</span>'} className="text-fg-2" />
                {p.choices && (
                  <div className="mt-1 flex flex-wrap gap-1">
                    {p.choices.map((c) => (
                      <code key={c} className="rounded bg-fill-2 px-1.5 font-mono text-[12px] text-fg-2">
                        {c}
                      </code>
                    ))}
                  </div>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** A `see` or `methods` id as a link with its name, natives included. */
function RefLink({ id }: { id: string }) {
  const name = id.split('/').slice(1).join('/');
  const kind = id.slice(4).split('/')[0];
  return (
    <Link to={refUrl(id)} className="inline-flex items-center gap-1.5 rounded-md border border-line px-2.5 py-1 transition-colors hover:border-line-2 hover:bg-fill-1">
      <span className="text-[11px] text-fg-4">{kind}</span>
      <code className="font-mono text-[13px] text-fg">{name}</code>
    </Link>
  );
}

export function ReferenceEntry() {
  const { kind = '', name = '' } = useParams();
  const { data, error, isPending } = useReference();
  const entry = data?.byId.get(`ref:${kind}/${name}`);
  // A link with the wrong kind (a setting linked as a command, say) goes to the one entry of
  // that name; a native's name goes to its page.
  const elsewhere = useMemo(() => {
    if (!data || entry) return null;
    const lower = name.toLowerCase();
    const same = [...data.byId.values()].filter((e) => e.name.toLowerCase() === lower);
    if (same.length === 1 && same[0]) return refUrl(same[0].id);
    if (same.length === 0 && (kind === 'native' || /^[A-Z0-9_]+$/.test(name))) return `/docs/natives/${encodeURIComponent(name)}`;
    return null;
  }, [data, entry, kind, name]);
  const info = kindInfo(kind);
  useDocMeta(entry?.name ?? name, entry ? entry.summary.replace(/<[^>]+>/g, '') : '', `/docs/reference/${kind}/${name}`);
  // Natives listed under see.
  useNatives();

  if (isPending) return <PageSkeleton />;
  if (error) return <LoadFailed error={error} />;
  if (elsewhere) return <Navigate to={elsewhere} replace />;
  if (!entry || !info) return <DocsNotFound what="entry" />;

  const sides = entry.sides.map((s) => (
    <Badge key={s} tone={s === 'server' || s === 'resources' ? 'accent' : 'neutral'}>
      {SIDE_LABEL[s] ?? s}
    </Badge>
  ));
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { to: `/docs/reference/${info.kind}`, label: info.title }, { label: entry.name }]} />
      <PageTitle title={entry.name} mono lead={<Prose inline html={entry.summary} />}>
        {statusBadge(entry.status)}
        {kind === 'ingame' && <Badge tone="warn">In players’ games only</Badge>}
        {kind === 'legacy' && <Badge tone="warn">Legacy client scripts only</Badge>}
        {sides}
      </PageTitle>

      {entry.signature && <CodeBox code={entry.signature} label={kind === 'command' ? 'Usage' : kind === 'event' ? 'Handler' : 'Signature'} />}
      {entry.overloads.length > 0 && (
        <div className="mt-3 space-y-1 text-secondary text-fg-3">
          <div>Also callable as:</div>
          {entry.overloads.map((o) => (
            <code key={o} className="block font-mono text-[13px] text-fg-2">
              {o}
            </code>
          ))}
        </div>
      )}

      {entry.description && <Prose html={entry.description} className="mt-6" />}

      {entry.params.length > 0 && (
        <>
          <PartTitle>{kind === 'event' ? 'Handler arguments' : 'Parameters'}</PartTitle>
          <ParamTable params={entry.params} kind="param" />
        </>
      )}
      {entry.fields.length > 0 && (
        <>
          <PartTitle>{kind === 'command' ? 'Options' : kind === 'event' ? 'Fields of its table' : 'Fields'}</PartTitle>
          <ParamTable params={entry.fields} kind={kind === 'command' ? 'option' : 'field'} />
        </>
      )}
      {entry.returns.length > 0 && (
        <>
          <PartTitle>Returns</PartTitle>
          <ul className="space-y-2">
            {entry.returns.map((r, i) => (
              <li key={i} className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <code className="font-mono text-[13px] text-accent-fg">{r.type}</code>
                {r.name && <code className="font-mono text-[13px] text-fg">{r.name}</code>}
                <Prose inline html={r.doc} className="text-body text-fg-2" />
              </li>
            ))}
          </ul>
        </>
      )}
      {entry.facts.length > 0 && (
        <dl className="mt-8 grid grid-cols-[minmax(110px,max-content)_1fr] gap-x-6 gap-y-2 rounded-lg border border-line p-4 text-body">
          {entry.facts.map(([label, value]) => (
            <div key={label} className="contents">
              <dt className="text-fg-3">{label}</dt>
              <dd className="min-w-0 text-fg-2">
                <Prose inline html={value} />
              </dd>
            </div>
          ))}
        </dl>
      )}
      {entry.methods.length > 0 && (
        <>
          <PartTitle>Methods</PartTitle>
          <div className="flex flex-wrap gap-2">
            {entry.methods.map((id) => (
              <RefLink key={id} id={id} />
            ))}
          </div>
        </>
      )}
      {entry.examples.length > 0 && (
        <>
          <PartTitle>{entry.examples.length > 1 ? 'Examples' : 'Example'}</PartTitle>
          <div className="space-y-5">
            {entry.examples.map((ex, i) => (
              <div key={i}>
                <h3 className="mb-2 text-body font-medium text-fg-2">{ex.title}</h3>
                <Prose html={ex.html} />
              </div>
            ))}
          </div>
        </>
      )}
      {entry.see.length > 0 && (
        <>
          <PartTitle>See also</PartTitle>
          <div className="flex flex-wrap gap-2">
            {entry.see.map((id) => (
              <RefLink key={id} id={id} />
            ))}
          </div>
        </>
      )}
      <div className={cn('mt-12 flex flex-wrap items-center justify-between gap-3 border-t border-line pt-4 text-caption text-fg-4')}>
        {entry.definedIn && (
          <span>
            Defined in <code className="font-mono">{entry.definedIn}</code>
          </span>
        )}
        <Link to={`/docs/reference/${info.kind}`} className="flex items-center gap-1 hover:text-fg-2">
          All {info.title.toLowerCase()} <ArrowRight className="size-3.5" />
        </Link>
      </div>
    </div>
  );
}
