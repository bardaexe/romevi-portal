import { Check, Search } from 'lucide-react';
import { useDeferredValue, useMemo, type ReactNode } from 'react';
import { Link, useParams, useSearchParams } from 'react-router';
import { Virtuoso } from 'react-virtuoso';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { cn } from '@/lib/cn';
import { CodeBox, CopyValue, Crumbs, DOC_COLUMN, DocsNotFound, LoadFailed, PageSkeleton, PageTitle, PartTitle, Prose } from '../components';
import { confidenceTone, findNative, manifest, useDocFile, useNatives, type NativeRow } from '../data';
import { useDocMeta } from '../meta';
import type { Native } from '../types';

/*
 * The natives database, like FiveM's: 6,829 entries. The list loads one compact index
 * (name, namespace, hash, confidence, flags) and draws only the rows on screen; a native's own
 * page loads its namespace's file. Filters live in the address, so a filtered list can be shared.
 */

export function ConfidenceBadge({ confidence }: { confidence: string }) {
  const { tone, label } = confidenceTone(confidence);
  return (
    <Badge tone={tone} title={`How the name is known: ${confidence}`}>
      {label}
    </Badge>
  );
}

function matches(row: NativeRow, q: string, hash: string | null, loose: string[]) {
  if (hash) return row.hash.toLowerCase().startsWith(hash);
  if (row.key.includes(q)) return true;
  const name = row.name.toLowerCase().replace(/_/g, '');
  return loose.every((w) => row.key.includes(w) || name.includes(w));
}

export function NativesPage() {
  const natives = useNatives();
  const [params, setParams] = useSearchParams();
  const query = params.get('q') ?? '';
  const namespace = params.get('ns') ?? '';
  const documented = params.get('documented') === '1';
  const deferred = useDeferredValue(query);
  useDocMeta(
    'Game natives',
    `All ${manifest.natives.count.toLocaleString('en')} GTA VI natives ROME VI knows (game build ${manifest.natives.gameBuild}): search by name or hash, filter by namespace, with how sure each name is.`,
    '/docs/natives',
  );

  const set = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next, { replace: true });
  };

  const rows = useMemo(() => {
    if (!natives.data) return [];
    const q = deferred.trim().toLowerCase();
    const hash = /^0x[0-9a-f]+$/.test(q) ? q : null;
    const loose = q.split(/\s+/).filter(Boolean).map((w) => w.replace(/_/g, ''));
    return natives.data.rows.filter((r) => (!namespace || r.namespace === namespace) && (!documented || r.documented) && (!q || matches(r, q, hash, loose)));
  }, [natives.data, deferred, namespace, documented]);

  return (
    <div className="mx-auto w-full max-w-[1120px]">
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { label: 'Game natives' }]} />
      <PageTitle
        title="Game natives"
        lead={
          <>
            GTA VI’s script functions (game build {manifest.natives.gameBuild}). A server script runs them in a player’s game with{' '}
            <Link to="/docs/reference/function/InvokeNative" className="text-accent-fg hover:underline">
              InvokeNative
            </Link>{' '}
            and{' '}
            <Link to="/docs/reference/function/AwaitNative" className="text-accent-fg hover:underline">
              AwaitNative
            </Link>
            ; <Link to="/docs/developers/natives" className="text-accent-fg hover:underline">the guide</Link> explains how.
          </>
        }
      />
      <div className="mb-4 flex flex-wrap gap-x-6 gap-y-1 text-secondary text-fg-3">
        <span>
          <b className="font-semibold text-fg tabular-nums">{manifest.natives.count.toLocaleString('en')}</b> natives
        </span>
        <span>
          <b className="font-semibold text-fg tabular-nums">{manifest.natives.callable.toLocaleString('en')}</b> run
        </span>
        <span>
          <b className="font-semibold text-fg tabular-nums">{manifest.natives.documented.toLocaleString('en')}</b> fully documented
        </span>
      </div>

      <div className="sticky top-14 z-10 -mx-5 flex flex-col gap-3 border-b border-line bg-page/90 px-5 py-3 backdrop-blur-md sm:-mx-10 sm:flex-row sm:items-center sm:px-10 lg:top-16">
        <div className="relative min-w-0 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input
            type="search"
            value={query}
            onChange={(e) => set('q', e.target.value)}
            placeholder="Name, FiveM spelling or hash: GET_ENTITY_COORDS, SetEntityHealth, 0x…"
            aria-label="Search natives"
            className="pl-9"
          />
        </div>
        <div className="flex items-center gap-3">
          <select
            value={namespace}
            onChange={(e) => set('ns', e.target.value)}
            aria-label="Namespace"
            className="h-9 min-w-0 flex-1 cursor-pointer rounded-md border border-line bg-fill-1 px-2.5 text-body text-fg hover:border-line-2 sm:w-[200px] sm:flex-none"
          >
            <option value="">All namespaces</option>
            {natives.data?.namespaces.map((n) => (
              <option key={n.name} value={n.name}>
                {n.name} ({n.count})
              </option>
            ))}
          </select>
          <label className="flex shrink-0 cursor-pointer items-center gap-2 text-secondary text-fg-2">
            <Switch checked={documented} onCheckedChange={(v) => set('documented', v ? '1' : '')} label="Fully documented only" />
            Documented
          </label>
        </div>
      </div>

      {natives.isPending ? (
        <PageSkeleton />
      ) : natives.error ? (
        <LoadFailed error={natives.error} />
      ) : (
        <>
          <p className="py-3 text-caption text-fg-4" aria-live="polite">
            {rows.length === natives.data!.rows.length ? `${rows.length.toLocaleString('en')} natives` : `${rows.length.toLocaleString('en')} of ${natives.data!.rows.length.toLocaleString('en')}`}
          </p>
          {rows.length === 0 ? (
            <p className="py-10 text-center text-body text-fg-3">No native matches.</p>
          ) : (
            <Virtuoso
              useWindowScroll
              data={rows}
              increaseViewportBy={400}
              computeItemKey={(_, r) => r.name}
              itemContent={(_, r) => (
                <Link
                  to={`/docs/natives/${r.name}`}
                  className="group grid grid-cols-[1fr_auto] items-center gap-x-4 gap-y-0.5 border-b border-line px-1 py-2.5 transition-colors hover:bg-fill-1 sm:grid-cols-[minmax(0,1fr)_120px_170px_96px]"
                >
                  <span className="min-w-0">
                    <code className={cn('block truncate font-mono text-[13px] group-hover:text-accent-fg', r.refused ? 'text-fg-4 line-through' : 'text-fg')}>{r.name}</code>
                    <span className="block truncate font-mono text-[11px] text-fg-4 sm:hidden">
                      {r.namespace} · {r.hash}
                    </span>
                  </span>
                  <span className="hidden truncate text-secondary text-fg-3 sm:block">{r.namespace}</span>
                  <code className="hidden font-mono text-[12px] text-fg-4 sm:block">{r.hash}</code>
                  <span className="flex items-center justify-end gap-1.5">
                    {r.documented && <Check className="size-3.5 text-ok" aria-label="Fully documented" />}
                    <ConfidenceBadge confidence={r.confidence} />
                  </span>
                </Link>
              )}
            />
          )}
        </>
      )}
      <Legend />
    </div>
  );
}

function Legend() {
  return (
    <section className="mt-10 rounded-lg border border-line p-4 text-secondary text-fg-3">
      <h2 className="mb-2 font-display text-body font-semibold text-fg">How sure the names are</h2>
      <ul className="grid gap-2 sm:grid-cols-2">
        <li className="flex items-start gap-2">
          <Badge tone="ok">Confirmed</Badge> traced in the game, corroborated, or verified
        </li>
        <li className="flex items-start gap-2">
          <Badge tone="accent">Likely</Badge> inferred, from a guide, or reviewed on another build
        </li>
        <li className="flex items-start gap-2">
          <Badge>Proposed</Badge> suggested without proof; the name starts with <code className="font-mono">_</code> and still runs
        </li>
        <li className="flex items-start gap-2">
          <Badge tone="danger">Unnamed</Badge> nobody has named it: refused
        </li>
      </ul>
      <p className="mt-3">
        <Check className="inline size-3.5 text-ok" /> Fully documented: <Prose inline html={manifest.natives.rule} />
      </p>
    </section>
  );
}

/* /docs/natives/:name */

const LUA_TYPE: Record<string, string> = { BOOL: 'boolean', int: 'integer', float: 'number', 'char*': 'string', 'const char*': 'string', Vector3: 'vector3', void: '' };

/** How a server script calls it, with the types in comments as FiveM's pages write them. */
function luaCall(n: Native) {
  const args = [`'${n.name}'`, ...n.params.map((p) => `${p.name} --[[ ${p.type} ]]`)];
  const head = n.returns === 'void' ? 'InvokeNative(' : `local result --[[ ${LUA_TYPE[n.returns] ?? n.returns} ]] = AwaitNative(`;
  const flat = `${head}player, ${args.join(', ')})`;
  // Long calls one argument a line, so a phone does not scroll sideways.
  return flat.length <= 72 ? flat : `${head}\n    player,\n${args.map((a) => `    ${a}`).join(',\n')}\n)`;
}

function LuaHighlighted({ code }: { code: string }) {
  // Strings and comments set apart, the rest plain.
  const parts: ReactNode[] = [];
  const re = /('[^']*'|--\[\[.*?\]\])/g;
  let last = 0;
  for (const m of code.matchAll(re)) {
    parts.push(code.slice(last, m.index));
    parts.push(
      <span key={m.index} className={m[0].startsWith("'") ? 'hljs-string' : 'hljs-comment'}>
        {m[0]}
      </span>,
    );
    last = m.index! + m[0].length;
  }
  parts.push(code.slice(last));
  return <>{parts}</>;
}

export function NativePage() {
  const { name = '' } = useParams();
  const natives = useNatives();
  const row = natives.data ? findNative(natives.data, name) : undefined;
  const ns = useDocFile<Native[]>(row ? `natives/${row.namespace}.json` : null);
  const native = ns.data?.find((n) => n.name === row?.name);
  useDocMeta(row?.name ?? name, row ? `${row.name} (${row.hash}), a GTA VI native of the ${row.namespace} namespace: its parameters, result and how to call it from a ROME VI server script.` : '', `/docs/natives/${row?.name ?? name}`);

  if (natives.isPending || (row && ns.isPending)) return <PageSkeleton />;
  if (natives.error || ns.error) return <LoadFailed error={natives.error ?? ns.error} />;
  if (!row || !native) return <DocsNotFound what="native" />;

  const declaration = `${native.returns} ${native.name}(${native.params.map((p) => `${p.type} ${p.name}`).join(', ')});`;
  const call = luaCall(native);
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/natives', label: 'Game natives' }, { to: `/docs/natives?ns=${native.namespace}`, label: native.namespace }, { label: native.name }]} />
      <PageTitle title={native.name} mono>
        <ConfidenceBadge confidence={native.confidence} />
        {native.documented && <Badge tone="ok">Fully documented</Badge>}
        {native.refused && <Badge tone="danger">Refused: {native.refused === 'crash' ? 'crashes the game' : 'has no name'}</Badge>}
        {native.examples.length > 0 && <Badge>Example</Badge>}
      </PageTitle>

      <div className="flex flex-wrap gap-2">
        <CopyValue value={native.hash} label="Hash" />
        {native.pascal && <CopyValue value={native.pascal} label="FiveM spelling" />}
      </div>

      <PartTitle>From a server script</PartTitle>
      <CodeBox code={call} label="Lua">
        <LuaHighlighted code={call} />
      </CodeBox>
      <p className="mt-2 text-secondary text-fg-3">
        {native.returns === 'void' ? 'Runs in that player’s game; nothing comes back. ' : 'AwaitNative waits for the answer, so call it inside CreateThread. '}
        <code className="font-mono text-fg-2">-1</code> as the player runs it in every player’s game.
      </p>
      <div className="mt-4">
        <CodeBox code={declaration} label="Declaration" />
      </div>

      <PartTitle>Parameters</PartTitle>
      {native.params.length === 0 ? (
        <p className="text-body text-fg-3">None.</p>
      ) : (
        <div className="doc-table">
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th className="w-full">Type</th>
              </tr>
            </thead>
            <tbody>
              {native.params.map((p, i) => (
                <tr key={i}>
                  <td>
                    <code className="font-mono text-[13px] text-fg">{p.name}</code>
                  </td>
                  <td>
                    <code className="font-mono text-[13px] text-accent-fg">{p.type}</code>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <PartTitle>Returns</PartTitle>
      <code className="font-mono text-[13px] text-accent-fg">{native.returns}</code>

      <dl className="mt-8 grid grid-cols-[minmax(110px,max-content)_1fr] gap-x-6 gap-y-2 rounded-lg border border-line p-4 text-body">
        <dt className="text-fg-3">Namespace</dt>
        <dd>
          <Link to={`/docs/natives?ns=${native.namespace}`} className="text-accent-fg hover:underline">
            {native.namespace}
          </Link>
        </dd>
        <dt className="text-fg-3">Name known by</dt>
        <dd className="font-mono text-[13px] text-fg-2">{native.confidence}</dd>
        {native.aliases.length > 0 && (
          <>
            <dt className="text-fg-3">Also named</dt>
            <dd className="font-mono text-[13px] text-fg-2">{native.aliases.join(', ')}</dd>
          </>
        )}
        <dt className="text-fg-3">Runs</dt>
        <dd className="text-fg-2">{native.refused ? 'No: ROME VI refuses it' : 'Yes'}</dd>
      </dl>

      {native.examples.length > 0 && (
        <>
          <PartTitle>{native.examples.length > 1 ? 'Examples' : 'Example'}</PartTitle>
          <div className="space-y-5">
            {native.examples.map((ex, i) => (
              <div key={i}>
                <h3 className="mb-2 text-body font-medium text-fg-2">{ex.title}</h3>
                <Prose html={ex.html} />
              </div>
            ))}
          </div>
        </>
      )}
      <p className="mt-12 border-t border-line pt-4 text-caption text-fg-4">
        These are GTA VI’s natives: a GTA V native of the same name may take other arguments. Arguments are checked against this page before anything is sent.
      </p>
    </div>
  );
}
