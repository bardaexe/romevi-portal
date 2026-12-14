import { ArrowRight, Search } from 'lucide-react';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Link, Navigate, useLocation, useParams } from 'react-router';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/cn';
import { CodeBox, Crumbs, DOC_COLUMN, DocsNotFound, LoadFailed, PageSkeleton, PageTitle, PartTitle, Prose } from '../components';
import { classByName, manifest, refLabel, refUrl, useDocFile, useReference } from '../data';
import { useDocMeta } from '../meta';
import { isMemberKind } from '../names';
import type { ClassInfo, ClassPage, Example, Member, Param, RefEntry } from '../types';

const SIDE_LABEL: Record<string, string> = {
  server: 'Server scripts',
  ingame: 'In-game functions',
  'server.cfg': 'server.cfg',
  console: 'Console',
  resource: 'Resources',
  player: 'Players',
  resources: 'Handed to hooks',
  game: 'Sent to games',
  internal: 'Internal',
};

const CLASS_KIND: Record<string, { one: string; many: string; tone: 'accent' | 'neutral' | 'ok' }> = {
  class: { one: 'Class', many: 'Classes', tone: 'accent' },
  group: { one: 'Group', many: 'Groups', tone: 'neutral' },
  value: { one: 'Value type', many: 'Value types', tone: 'ok' },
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
  return manifest.referenceKinds.find((r) => r.kind === kind);
}

const strip = (html: string) => html.replace(/<[^>]+>/g, '');

/* /docs/reference */

export function ReferenceHome() {
  useDocMeta('Reference', 'Every class and group of ROME VI’s scripting API with its functions, methods, properties and hooks, every console command, setting and manifest key, and the game natives.', '/docs/reference');
  const groups = classGroups(manifest.classes);
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { label: 'Reference' }]} />
      <PageTitle
        title="Reference"
        lead="Every class, function, method, property and hook, every command, setting and manifest key, generated from ROME VI’s code. The guides explain how things fit together; these pages list every parameter, with an example of each."
      />
      <section className="mb-10">
        <div className="mb-3 flex items-baseline justify-between gap-3">
          <h2 className="font-display text-lead font-semibold text-fg">
            <Link to="/docs/reference/class" className="hover:text-accent-fg">
              Classes and groups
            </Link>
          </h2>
          <span className="text-caption text-fg-4 tabular-nums">{manifest.classes.length}</span>
        </div>
        {groups.map(([kind, list]) => (
          <div key={kind} className="mb-4">
            <div className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{CLASS_KIND[kind]?.many ?? kind}</div>
            <div className="flex flex-wrap gap-2">
              {list.map((c) => (
                <Link
                  key={c.name}
                  to={`/docs/reference/class/${c.name}`}
                  title={strip(c.summary)}
                  className="rounded-md border border-line px-2.5 py-1 font-mono text-[13px] text-fg transition-colors hover:border-line-2 hover:bg-fill-1 hover:text-accent-fg"
                >
                  {c.name}
                </Link>
              ))}
            </div>
          </div>
        ))}
      </section>
      <div className="grid gap-3 sm:grid-cols-2">
        {manifest.referenceKinds
          .filter((k) => k.kind !== 'class')
          .map((k) => (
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
          <p className="mt-1 text-secondary text-fg-3">
            GTA VI’s own script functions in {manifest.natives.domains} domains: <code className="font-mono text-fg-2">Native.&lt;Domain&gt;.&lt;NAME&gt;</code> in a game, <code className="font-mono text-fg-2">player.Native…</code> from the server.
          </p>
        </Link>
      </div>
    </div>
  );
}

/** Classes, then groups, then value types, each by name. */
function classGroups(list: ClassInfo[]): [string, ClassInfo[]][] {
  const order = ['class', 'group', 'value'];
  const map = new Map<string, ClassInfo[]>();
  for (const c of list) {
    if (!map.has(c.kind)) map.set(c.kind, []);
    map.get(c.kind)!.push(c);
  }
  return [...map].sort(([a], [b]) => (order.indexOf(a) + 1 || 9) - (order.indexOf(b) + 1 || 9));
}

/* /docs/reference/:kind */

function FilterBox({ value, onChange, placeholder }: { value: string; onChange: (v: string) => void; placeholder: string }) {
  return (
    <div className="relative mb-6">
      <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
      <Input value={value} onChange={(e) => onChange(e.target.value)} placeholder={placeholder} aria-label="Filter" className="pl-9" />
    </div>
  );
}

function GroupTitle({ children }: { children: ReactNode }) {
  return <h2 className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{children}</h2>;
}

function memberCount(c: ClassInfo) {
  const parts: string[] = [];
  const n = c.counts;
  if (n.function) parts.push(`${n.function} function${n.function > 1 ? 's' : ''}`);
  if (n.method) parts.push(`${n.method} method${n.method > 1 ? 's' : ''}`);
  if (n.property) parts.push(`${n.property} propert${n.property > 1 ? 'ies' : 'y'}`);
  if (n.hook) parts.push(`${n.hook} hook${n.hook > 1 ? 's' : ''}`);
  return parts.join(' · ');
}

function ClassList() {
  const info = kindInfo('class')!;
  const [filter, setFilter] = useState('');
  useDocMeta(info.title, `ROME VI’s scripting API: ${strip(info.description)}`, '/docs/reference/class');
  const f = filter.trim().toLowerCase();
  const groups = classGroups(manifest.classes.filter((c) => !f || c.name.toLowerCase().includes(f) || strip(c.summary).toLowerCase().includes(f)));
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { label: info.title }]} />
      <PageTitle title={info.title} lead={<Prose inline html={info.description} />} />
      <FilterBox value={filter} onChange={setFilter} placeholder={`Filter ${manifest.classes.length} classes and groups`} />
      {groups.length === 0 ? (
        <p className="py-10 text-center text-body text-fg-3">Nothing matches. Search (Ctrl K) finds members too: GetHealth, Player:Spawn.</p>
      ) : (
        groups.map(([kind, list]) => (
          <section key={kind} className="mb-8">
            <GroupTitle>{CLASS_KIND[kind]?.many ?? kind}</GroupTitle>
            <ul className="divide-y divide-line rounded-lg border border-line">
              {list.map((c) => (
                <li key={c.name}>
                  <Link to={`/docs/reference/class/${c.name}`} className="group flex flex-col gap-0.5 px-4 py-2.5 transition-colors hover:bg-fill-1 sm:flex-row sm:items-baseline sm:gap-4">
                    <span className="flex shrink-0 items-center gap-2 sm:w-[200px]">
                      <code className="truncate font-mono text-[13px] text-fg group-hover:text-accent-fg">{c.name}</code>
                    </span>
                    <span className="min-w-0">
                      <Prose inline html={c.summary} className="text-secondary text-fg-3" />
                      <span className="block text-caption text-fg-4">{memberCount(c)}</span>
                    </span>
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

export function ReferenceKind() {
  const { kind = '' } = useParams();
  if (kind === 'class') return <ClassList />;
  return <EntryList kind={kind} />;
}

function EntryList({ kind }: { kind: string }) {
  const info = kindInfo(kind);
  const { data, error, isPending } = useReference();
  const [filter, setFilter] = useState('');
  useDocMeta(info?.title ?? 'Reference', info ? `ROME VI ${info.title.toLowerCase()}: ${strip(info.description)}` : '', `/docs/reference/${kind}`);
  const groups = useMemo(() => {
    if (!data || !info) return [];
    const f = filter.trim().toLowerCase();
    const list = data.entries.filter((e) => e.kind === info.kind && (!f || e.name.toLowerCase().includes(f) || e.summary.toLowerCase().includes(f)));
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
      <FilterBox value={filter} onChange={setFilter} placeholder={`Filter ${info.count} ${info.title.toLowerCase()}`} />
      {isPending ? (
        <PageSkeleton />
      ) : error ? (
        <LoadFailed error={error} />
      ) : groups.length === 0 ? (
        <p className="py-10 text-center text-body text-fg-3">Nothing matches.</p>
      ) : (
        groups.map(([group, entries]) => (
          <section key={group} className="mb-8">
            <GroupTitle>{group}</GroupTitle>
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

/* Parts shared by entries and members. */

/** A type made by the build: HTML, its classes and tables linked. */
function Type({ html, className }: { html: string; className?: string }) {
  return (
    <code className={cn('font-mono text-[13px] text-accent-fg', className)}>
      <Prose inline html={html} className="doc-type" />
    </code>
  );
}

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
                <code className="font-mono text-[13px] whitespace-nowrap text-fg">{p.name}</code>
                {p.optional && <span className="ml-1.5 text-caption text-fg-4">optional</span>}
              </td>
              <td>{p.type ? <Type html={p.type} className="whitespace-nowrap" /> : <span className="text-fg-4">—</span>}</td>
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

function Returns({ list }: { list: { type: string; name?: string; doc: string }[] }) {
  return (
    <ul className="space-y-2">
      {list.map((r, i) => (
        <li key={i} className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <Type html={r.type} />
          {r.name && <code className="font-mono text-[13px] text-fg">{r.name}</code>}
          {r.doc && <Prose inline html={r.doc} className="text-body text-fg-2" />}
        </li>
      ))}
    </ul>
  );
}

/** A `see` id as a link with its name, natives included. */
function RefLink({ id }: { id: string }) {
  const kind = id.slice(4).split('/')[0];
  return (
    <Link to={refUrl(id)} className="inline-flex items-center gap-1.5 rounded-md border border-line px-2.5 py-1 transition-colors hover:border-line-2 hover:bg-fill-1">
      <span className="text-[11px] text-fg-4">{kind}</span>
      <code className="font-mono text-[13px] text-fg">{refLabel(id)}</code>
    </Link>
  );
}

function SeeAlso({ ids, small = false }: { ids: string[]; small?: boolean }) {
  if (!ids.length) return null;
  return (
    <>
      {small ? <SubTitle>See also</SubTitle> : <PartTitle>See also</PartTitle>}
      <div className="flex flex-wrap gap-2">
        {ids.map((id) => (
          <RefLink key={id} id={id} />
        ))}
      </div>
    </>
  );
}

function Examples({ list, small = false }: { list: Example[]; small?: boolean }) {
  if (!list.length) return null;
  const title = list.length > 1 ? 'Examples' : 'Example';
  return (
    <>
      {small ? <SubTitle>{title}</SubTitle> : <PartTitle>{title}</PartTitle>}
      <div className="space-y-5">
        {list.map((ex, i) => (
          <div key={i}>
            <p className="mb-2 text-body font-medium text-fg-2">{ex.title}</p>
            <Prose html={ex.html} />
            {ex.page && <Prose html={ex.page} className="mt-3" />}
          </div>
        ))}
      </div>
    </>
  );
}

function SubTitle({ children }: { children: ReactNode }) {
  return <h4 className="mt-6 mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{children}</h4>;
}

/* /docs/reference/class/:name */

const SECTIONS: { key: 'properties' | 'functions' | 'methods' | 'hooks' | 'page'; id: string; title: string; lead: (c: ClassPage) => string }[] = [
  { key: 'properties', id: 'properties', title: 'Properties', lead: (c) => `Read without a call, as ${holder(c)}.Name; they never change, and cannot be assigned.` },
  { key: 'functions', id: 'functions', title: 'Functions', lead: (c) => `Called on ${c.name} itself, with a dot: ${c.name}.Name(...).` },
  { key: 'methods', id: 'methods', title: 'Methods', lead: (c) => `Called on ${article(c.name).toLowerCase()} ${instance(c.name)}, with a colon: ${instance(c.name)}:Name(...).` },
  {
    key: 'hooks',
    id: 'hooks',
    title: 'Hooks',
    lead: () => 'Each takes a function, which runs as its own thread every time it happens, so it may wait. It returns a Handler; handler:Remove() takes it off.',
  },
  { key: 'page', id: 'page', title: 'In the page', lead: () => 'The page’s own JavaScript has a Nui object: what the page’s scripts call to talk to the resource.' },
];

const holder = (c: ClassPage) => (c.kind === 'group' ? c.name : instance(c.name));

const INSTANCE: Record<string, string> = { InGameFunction: 'fn', RelationshipGroup: 'group', TaskGroup: 'group', Vector2: 'vector', Vector3: 'vector', Vector4: 'vector' };
const instance = (name: string) => INSTANCE[name] ?? name[0]!.toLowerCase() + name.slice(1);

function useHashScroll(ready: boolean) {
  const { hash } = useLocation();
  useEffect(() => {
    if (!ready || !hash) return;
    const el = document.getElementById(decodeURIComponent(hash.slice(1)));
    if (el) requestAnimationFrame(() => el.scrollIntoView({ block: 'start' }));
  }, [ready, hash]);
}

export function ClassPageRoute() {
  const { name = '' } = useParams();
  const info = classByName(name);
  const { data, error, isPending } = useDocFile<ClassPage>(info?.file ?? null);
  useDocMeta(info?.name ?? name, info ? `${info.name}, ${CLASS_KIND[info.kind]?.one.toLowerCase() ?? 'class'} of ROME VI’s scripting API: ${strip(info.summary)}` : '', `/docs/reference/class/${info?.name ?? name}`);
  useHashScroll(!!data);
  if (!info) return <DocsNotFound what="class" />;
  if (isPending) return <PageSkeleton />;
  if (error || !data) return <LoadFailed error={error} />;
  return <ClassView cls={data} />;
}

function sideBadges(sides: string[]) {
  return sides.map((s) => (
    <Badge key={s} tone={s === 'server' ? 'accent' : 'neutral'}>
      {SIDE_LABEL[s] ?? s}
    </Badge>
  ));
}

export function ClassView({ cls }: { cls: ClassPage }) {
  const kind = CLASS_KIND[cls.kind];
  const sections = SECTIONS.filter((s) => cls[s.key].length > 0);
  const toc: { id: string; title: string; members: Member[] }[] = [
    ...(cls.call ? [{ id: 'call', title: 'Make one', members: [] }] : []),
    ...sections.map((s) => ({ id: s.id, title: s.title, members: cls[s.key] })),
    ...(cls.inherited.length ? [{ id: 'inherited', title: `From ${cls.inherited.map((i) => i.from).join(', ')}`, members: [] }] : []),
    ...(cls.shapes.length ? [{ id: 'tables', title: 'Tables', members: [] }] : []),
  ];
  return (
    <div className="mx-auto grid max-w-[1120px] grid-cols-[minmax(0,1fr)] gap-12 xl:grid-cols-[minmax(0,780px)_220px]">
      <article className={cn(DOC_COLUMN, 'xl:mx-0')}>
        <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { to: '/docs/reference/class', label: 'Classes and groups' }, { label: cls.name }]} />
        <PageTitle title={cls.name} mono lead={<Prose inline html={cls.summary} />}>
          {kind && <Badge tone={kind.tone}>{kind.one}</Badge>}
          {sideBadges(cls.sides)}
          {cls.extends.length > 0 && (
            <span className="text-secondary text-fg-3">
              builds on{' '}
              {cls.extends.map((e, i) => (
                <span key={e}>
                  {i > 0 && ', '}
                  <Link to={`/docs/reference/class/${e}`} className="font-mono text-accent-fg hover:underline">
                    {e}
                  </Link>
                </span>
              ))}
            </span>
          )}
        </PageTitle>
        {cls.description && <Prose html={cls.description} />}
        <Examples list={cls.examples} />

        {cls.call && (
          <>
            <PartTitle id="call">Make one</PartTitle>
            <MemberView m={cls.call} cls={cls} plain />
          </>
        )}
        {cls.operators.length > 0 && (
          <>
            <PartTitle id="operators">Operators</PartTitle>
            <div className="doc-table">
              <table>
                <thead>
                  <tr>
                    <th>Written</th>
                    <th className="w-full">Gives</th>
                  </tr>
                </thead>
                <tbody>
                  {cls.operators.map((o) => (
                    <tr key={o.op + (o.with ?? '')}>
                      <td>
                        <code className="font-mono text-[13px] whitespace-nowrap text-fg">{o.with ? `${cls.name} ${o.symbol} ${o.with}` : `${o.symbol}${cls.name}`}</code>
                      </td>
                      <td>
                        <code className="font-mono text-[13px] text-accent-fg">{o.returns}</code>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}

        {sections.map((s) => (
          <section key={s.id}>
            <PartTitle id={s.id}>{s.title}</PartTitle>
            <p className="-mt-1 mb-2 text-secondary text-fg-3">{s.lead(cls)}</p>
            {cls[s.key].map((m) => (
              <MemberView key={m.id} m={m} cls={cls} />
            ))}
          </section>
        ))}

        {cls.inherited.length > 0 && (
          <>
            <PartTitle id="inherited">From {cls.inherited.map((i) => i.from).join(', ')}</PartTitle>
            {cls.inherited.map((group) => (
              <div key={group.from} className="mb-5">
                <p className="mb-2 text-secondary text-fg-3">
                  {article(cls.name)} {cls.name} is {article(group.from).toLowerCase()}{' '}
                  <Link to={`/docs/reference/class/${group.from}`} className="font-mono text-accent-fg hover:underline">
                    {group.from}
                  </Link>
                  : these work on it too.
                </p>
                <ul className="divide-y divide-line rounded-lg border border-line">
                  {group.members.map((m) => (
                    <li key={m.id}>
                      <Link to={refUrl(m.id)} className="group flex flex-col gap-0.5 px-4 py-2 transition-colors hover:bg-fill-1 sm:flex-row sm:items-baseline sm:gap-4">
                        <code className="shrink-0 font-mono text-[13px] text-fg group-hover:text-accent-fg sm:w-[220px]">
                          {instance(cls.name)}
                          {m.kind === 'method' ? ':' : '.'}
                          {m.name}
                        </code>
                        <Prose inline html={m.summary} className="min-w-0 text-secondary text-fg-3" />
                      </Link>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </>
        )}

        {cls.shapes.length > 0 && (
          <>
            <PartTitle id="tables">Tables</PartTitle>
            <p className="-mt-1 mb-2 text-secondary text-fg-3">Plain tables with named fields that these members take or give.</p>
            {cls.shapes.map((s) => (
              <section key={s.id} id={`shape-${s.name}`} className="scroll-mt-24 border-t border-line pt-5 pb-3">
                <h3 className="font-mono text-[16px] font-semibold text-fg">
                  <Link to={refUrl(s.id)} className="hover:text-accent-fg">
                    {s.name}
                  </Link>
                </h3>
                <Prose inline html={s.summary} className="mt-1 mb-3 block text-body text-fg-2" />
                {s.description && <Prose html={s.description} className="mb-3" />}
                {s.fields.length > 0 && <ParamTable params={s.fields} kind="field" />}
              </section>
            ))}
          </>
        )}

        <SeeAlso ids={cls.see} />
        <div className="mt-12 flex justify-end border-t border-line pt-4 text-caption text-fg-4">
          <Link to="/docs/reference/class" className="flex items-center gap-1 hover:text-fg-2">
            All classes and groups <ArrowRight className="size-3.5" />
          </Link>
        </div>
      </article>
      <ClassToc toc={toc} />
    </div>
  );
}

function article(word: string) {
  return /^[AEIOU]/.test(word) ? 'An' : 'A';
}

/** One member: its signature, what it does, its parameters, results, examples and links. */
function MemberView({ m, cls, plain = false }: { m: Member; cls: ClassPage; plain?: boolean }) {
  const sideDiffers = m.kind !== 'page' && (cls.sides.length > 1 || m.sides.join() !== cls.sides.join());
  return (
    <section id={plain ? undefined : m.anchor} className={cn('scroll-mt-24', !plain && 'border-t border-line pt-6 pb-4')}>
      {!plain && (
        <h3 className="flex flex-wrap items-center gap-2">
          <Link to={{ hash: m.anchor }} className="font-mono text-[16px] leading-[24px] font-semibold text-fg hover:text-accent-fg">
            {m.name}
          </Link>
          {sideDiffers && m.sides.map((s) => <Badge key={s} tone={s === 'server' ? 'accent' : 'neutral'}>{s === 'ingame' ? 'In a game' : s === 'server' ? 'Server' : s}</Badge>)}
          {m.asks && (
            <Badge tone="warn" title="Return false from the handler to refuse">
              Asks
            </Badge>
          )}
          {m.waits && (
            <Badge title="Call it inside a thread: a hook's handler, a command or Thread.Create">
              Waits
            </Badge>
          )}
          {m.since && <Badge>Since {m.since}</Badge>}
        </h3>
      )}
      <div className={plain ? '' : 'mt-2'}>
        <CodeBox code={m.signature} label={m.kind === 'page' ? 'JavaScript' : 'Lua'} />
      </div>
      <Prose inline html={m.summary} className="mt-3 block text-body text-fg" />
      {m.description && <Prose html={m.description} className="mt-3" />}
      {m.params.length > 0 && (
        <>
          <SubTitle>{m.kind === 'hook' ? 'Before the handler' : 'Parameters'}</SubTitle>
          <ParamTable params={m.params} kind="param" />
        </>
      )}
      {m.args.length > 0 && (
        <>
          <SubTitle>The handler gets</SubTitle>
          <ParamTable params={m.args} kind="param" />
        </>
      )}
      {m.asks && <p className="mt-3 text-secondary text-fg-3">The handler may return <code className="font-mono text-fg-2">false</code> to refuse.</p>}
      {m.returns.length > 0 && (
        <>
          <SubTitle>Returns</SubTitle>
          <Returns list={m.returns} />
        </>
      )}
      {m.reasons.length > 0 && (
        <>
          <SubTitle>Reasons with false</SubTitle>
          <div className="flex flex-wrap gap-2">
            {m.reasons.map((r) => (
              <RefLink key={r} id={`ref:reason/${r}`} />
            ))}
          </div>
        </>
      )}
      <Examples list={m.examples} small />
      <SeeAlso ids={m.see} small />
    </section>
  );
}

/** "On this page", beside the class on wide screens: its parts and their members. */
function ClassToc({ toc }: { toc: { id: string; title: string; members: Member[] }[] }) {
  if (toc.length < 2 && !toc[0]?.members.length) return null;
  return (
    <nav aria-label="On this page" className="sticky top-24 hidden max-h-[calc(100dvh-120px)] overflow-y-auto pt-[136px] pb-8 xl:block">
      <div className="text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">On this page</div>
      <ul className="mt-3 space-y-1.5 border-l border-line">
        {toc.map((part) => (
          <li key={part.id}>
            <Link to={{ hash: part.id }} className="-ml-px block border-l border-transparent py-0.5 pl-3.5 text-[13px] leading-[18px] text-fg-2 hover:text-fg">
              {part.title}
            </Link>
            {part.members.length > 0 && (
              <ul className="mt-1 space-y-0.5">
                {part.members.map((m) => (
                  <li key={m.id}>
                    <Link to={{ hash: m.anchor }} className="block truncate py-0.5 pl-6 font-mono text-[12px] leading-[17px] text-fg-3 hover:text-fg">
                      {m.name}
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </nav>
  );
}

/* /docs/reference/:kind/:name */

export function ReferenceEntry() {
  const { kind = '', name = '' } = useParams();
  // A class's members live on its page.
  if (isMemberKind(kind) || kind === 'page') return <Navigate to={refUrl(`ref:${kind}/${name}`)} replace />;
  return <EntryView kind={kind} name={name} />;
}

function EntryView({ kind, name }: { kind: string; name: string }) {
  const { data, error, isPending } = useReference();
  const entry = data?.byId.get(`ref:${kind}/${name}`);
  // A link with the wrong kind (a setting linked as a command, say) goes to the one entry of
  // that name; a class's name to its page; a native's name to its page.
  const elsewhere = useMemo(() => {
    if (!data || entry) return null;
    if (classByName(name)) return `/docs/reference/class/${name}`;
    const lower = name.toLowerCase();
    const same = [...data.byId.values()].filter((e) => e.name.toLowerCase() === lower);
    if (same.length === 1 && same[0]) return refUrl(same[0].id);
    if (same.length === 0 && (kind === 'native' || /^_?[A-Z0-9_]+$/.test(name))) return `/docs/natives/${encodeURIComponent(name)}`;
    return null;
  }, [data, entry, kind, name]);
  const info = kindInfo(kind);
  useDocMeta(entry?.name ?? name, entry ? strip(entry.summary) : '', `/docs/reference/${kind}/${name}`);

  if (isPending) return <PageSkeleton />;
  if (error) return <LoadFailed error={error} />;
  if (elsewhere) return <Navigate to={elsewhere} replace />;
  if (!entry || !info) return <DocsNotFound what="entry" />;

  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { to: `/docs/reference/${info.kind}`, label: info.title }, { label: entry.name }]} />
      <PageTitle title={entry.name} mono lead={<Prose inline html={entry.summary} />}>
        {statusBadge(entry.status)}
        {sideBadges(entry.sides)}
      </PageTitle>

      {entry.signature && <CodeBox code={entry.signature} label={kind === 'command' ? 'Usage' : kind === 'setting' ? 'server.cfg' : 'Lua'} />}
      {entry.description && <Prose html={entry.description} className="mt-6" />}

      {entry.params.length > 0 && (
        <>
          <PartTitle>{kind === 'event' ? 'Arguments' : 'Parameters'}</PartTitle>
          <ParamTable params={entry.params} kind="param" />
        </>
      )}
      {entry.fields.length > 0 && (
        <>
          <PartTitle>{kind === 'command' ? 'Options' : kind === 'event' ? 'What it carries' : 'Fields'}</PartTitle>
          <ParamTable params={entry.fields} kind={kind === 'command' ? 'option' : 'field'} />
        </>
      )}
      {entry.returns.length > 0 && (
        <>
          <PartTitle>Returns</PartTitle>
          <Returns list={entry.returns} />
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
      <Examples list={entry.examples} />
      <SeeAlso ids={entry.see} />
      <div className="mt-12 flex justify-end border-t border-line pt-4 text-caption text-fg-4">
        <Link to={`/docs/reference/${info.kind}`} className="flex items-center gap-1 hover:text-fg-2">
          All {info.title.toLowerCase()} <ArrowRight className="size-3.5" />
        </Link>
      </div>
    </div>
  );
}
