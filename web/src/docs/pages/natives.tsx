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
import { nativeName } from '../names';
import type { Native } from '../types';

/*
 * The natives database: 6,829 entries. The list loads one compact index (name, domain, hash,
 * confidence, flags) and draws only the rows on screen; a native's own page loads its domain's
 * file. Filters live in the address, so a filtered list can be shared.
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
  const domain = params.get('domain') ?? '';
  const documented = params.get('documented') === '1';
  const deferred = useDeferredValue(query);
  useDocMeta(
    'Game natives',
    `All ${manifest.natives.count.toLocaleString('en')} GTA VI natives ROME VI knows (game build ${manifest.natives.gameBuild}): search by name or hash, filter by domain, with how sure each name is and how to call each one.`,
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
    const q = nativeName(deferred).toLowerCase();
    const hash = /^0x[0-9a-f]+$/.test(q) ? q : null;
    const loose = q.split(/\s+/).filter(Boolean).map((w) => w.replace(/_/g, ''));
    return natives.data.rows.filter((r) => (!domain || r.domain === domain) && (!documented || r.documented) && (!q || matches(r, q, hash, loose)));
  }, [natives.data, deferred, domain, documented]);

  return (
    <div className="mx-auto w-full max-w-[1120px]">
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/reference', label: 'Reference' }, { label: 'Game natives' }]} />
      <PageTitle
        title="Game natives"
        lead={
          <>
            GTA VI’s own script functions (game build {manifest.natives.gameBuild}), in {manifest.natives.domains} domains. In an in-game function, call one as{' '}
            <code className="font-mono text-[0.9em] text-fg">Native.&lt;Domain&gt;.&lt;NAME&gt;(…)</code>; from the server it runs in one player’s game, as{' '}
            <code className="font-mono text-[0.9em] text-fg">player.Native.&lt;Domain&gt;.&lt;NAME&gt;(…)</code>, or with <code className="font-mono text-[0.9em] text-fg">player.Native.Await…</code> to wait for its result.{' '}
            <Link to="/docs/developers/natives" className="text-accent-fg hover:underline">
              The guide
            </Link>{' '}
            explains how.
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
            placeholder="Name, words or hash: GET_ENTITY_COORDS, entity health, 0x…"
            aria-label="Search natives"
            className="pl-9"
          />
        </div>
        <div className="flex items-center gap-3">
          <select
            value={domain}
            onChange={(e) => set('domain', e.target.value)}
            aria-label="Domain"
            className="h-9 min-w-0 flex-1 cursor-pointer rounded-md border border-line bg-fill-1 px-2.5 text-body text-fg hover:border-line-2 sm:w-[200px] sm:flex-none"
          >
            <option value="">All domains</option>
            {natives.data?.domains.map((n) => (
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
                      {r.domain} · {r.hash}
                    </span>
                  </span>
                  <span className="hidden truncate text-secondary text-fg-3 sm:block">{r.domain}</span>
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
          <Badge>Proposed</Badge> suggested without proof; the name starts with <code className="font-mono">_</code> and still runs. When a name is proven it changes, and the old one stops working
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

/** What `Native.Out` is given for a pointer parameter, by the pointer's type. */
const OUT: Record<string, string> = {
  'int*': "'int'",
  'Hash*': "'int'",
  'Hash32*': "'int'",
  'BOOL*': "'bool'",
  'float*': "'float'",
  'Vector3*': "'vector3'",
  'Entity*': "'entity'",
  'Ped*': "'entity'",
  'Vehicle*': "'entity'",
  'Object*': "'entity'",
  'Pickup*': "'entity'",
  'InventoryGuid*': "'entity'",
};

const isOut = (type: string) => type.endsWith('*') && type !== 'const char*' && type !== 'char*';

/** One call, its arguments on one line, or one a line when that is long. */
function call(head: string, args: string[]) {
  const flat = `${head}(${args.join(', ')})`;
  return flat.length <= 76 ? flat : `${head}(\n${args.map((a) => `    ${a}`).join(',\n')}\n)`;
}

/** The three ways to call a native: in a game, and from the server sending or waiting. */
export function callForms(n: Native) {
  const args = n.params.map((p) => (isOut(p.type) ? `Native.Out(${OUT[p.type] ?? ''})` : p.name));
  const results = [...(n.returns !== 'void' ? ['result'] : []), ...n.params.filter((p) => isOut(p.type)).map((p) => p.name)];
  const take = results.length ? `local ${results.join(', ')} = ` : '';
  const path = `${n.domain}.${n.name}`;
  return [
    { label: 'In an in-game function', note: 'Runs in that game, in the frame, and returns at once.', code: take + call(`Native.${path}`, args) },
    { label: 'From the server, sending', note: 'Runs in that player’s game; the script goes on and nothing comes back. No thread needed.', code: call(`player.Native.${path}`, args) },
    {
      label: 'From the server, waiting',
      note: results.length ? 'Waits in this thread for the player’s game to answer.' : 'Waits in this thread until the player’s game has run it.',
      code: take + call(`player.Native.Await.${path}`, args),
    },
  ];
}

function LuaHighlighted({ code }: { code: string }) {
  // Strings and comments set apart, the rest plain.
  const parts: ReactNode[] = [];
  const re = /('[^']*'|--[^\n]*)/g;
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
  const file = useDocFile<Native[]>(row ? `natives/${row.domain}.json` : null);
  const native = file.data?.find((n) => n.name === row?.name);
  useDocMeta(
    row?.name ?? name,
    row ? `${row.name} (${row.hash}), a GTA VI native of the ${row.domain} domain: its parameters, result, and how to call it in a player’s game and from a ROME VI server script.` : '',
    `/docs/natives/${row?.name ?? name}`,
  );

  if (natives.isPending || (row && file.isPending)) return <PageSkeleton />;
  if (natives.error || file.error) return <LoadFailed error={natives.error ?? file.error} />;
  if (!row || !native) return <DocsNotFound what="native" />;

  const declaration = `${native.returns} ${native.name}(${native.params.map((p) => `${p.type} ${p.name}`).join(', ')});`;
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/natives', label: 'Game natives' }, { to: `/docs/natives?domain=${native.domain}`, label: native.domain }, { label: native.name }]} />
      <PageTitle title={native.name} mono>
        <ConfidenceBadge confidence={native.confidence} />
        {native.documented && <Badge tone="ok">Fully documented</Badge>}
        {native.refused && <Badge tone="danger">Cannot be called: {native.refused === 'crash' ? 'it crashes the game' : 'it has no name'}</Badge>}
        {native.examples.length > 0 && <Badge>Example</Badge>}
      </PageTitle>

      <div className="flex flex-wrap gap-2">
        <CopyValue value={`Native.${native.domain}`} label="Domain" />
        <CopyValue value={native.hash} label="Hash" />
      </div>

      {native.refused ? (
        <p className="mt-6 text-body text-fg-2">
          ROME VI refuses this native: {native.refused === 'crash' ? 'it crashes the game on purpose' : 'nobody has named it yet, and a native without a name cannot be called'}. It is listed so that its hash can be looked up.
        </p>
      ) : (
        <>
          <PartTitle>How to call it</PartTitle>
          <div className="space-y-5">
            {callForms(native).map((f) => (
              <div key={f.label}>
                <CodeBox code={f.code} label={f.label}>
                  <LuaHighlighted code={f.code} />
                </CodeBox>
                <p className="mt-1.5 text-secondary text-fg-3">{f.note}</p>
              </div>
            ))}
          </div>
          <p className="mt-4 text-secondary text-fg-3">
            From the server, <code className="font-mono text-fg-2">player</code> is a{' '}
            <Link to="/docs/reference/class/Player" className="font-mono text-accent-fg hover:underline">
              Player
            </Link>
            , and the native runs in that player’s game. A <code className="font-mono text-fg-2">Player</code>, <code className="font-mono text-fg-2">Vehicle</code>, <code className="font-mono text-fg-2">Ped</code> or{' '}
            <code className="font-mono text-fg-2">Object</code> may be given where the native takes an entity. To do something to every player, loop over{' '}
            <Link to="/docs/reference/class/Player#function-All" className="font-mono text-accent-fg hover:underline">
              Player.All()
            </Link>
            .
          </p>
        </>
      )}
      <div className="mt-6">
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
                <th>Type</th>
                <th className="w-full">Give it</th>
              </tr>
            </thead>
            <tbody>
              {native.params.map((p, i) => (
                <tr key={i}>
                  <td>
                    <code className="font-mono text-[13px] text-fg">{p.name}</code>
                  </td>
                  <td>
                    <code className="font-mono text-[13px] whitespace-nowrap text-accent-fg">{p.type}</code>
                  </td>
                  <td className="text-fg-2">{giveIt(p)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <PartTitle>Returns</PartTitle>
      <code className="font-mono text-[13px] text-accent-fg">{native.returns}</code>
      {native.returns !== 'void' && <span className="ml-3 text-body text-fg-2">{giveIt({ name: '', type: native.returns }, true)}</span>}

      <dl className="mt-8 grid grid-cols-[minmax(110px,max-content)_1fr] gap-x-6 gap-y-2 rounded-lg border border-line p-4 text-body">
        <dt className="text-fg-3">Domain</dt>
        <dd>
          <Link to={`/docs/natives?domain=${native.domain}`} className="font-mono text-accent-fg hover:underline">
            Native.{native.domain}
          </Link>
        </dd>
        <dt className="text-fg-3">Name known by</dt>
        <dd className="font-mono text-[13px] text-fg-2">{native.confidence}</dd>
        {native.aliases.length > 0 && (
          <>
            <dt className="text-fg-3">Older names</dt>
            <dd className="text-fg-2">
              <span className="font-mono text-[13px]">{native.aliases.join(', ')}</span>
              <span className="block text-secondary text-fg-3">Search finds it by these; only {native.name} can be called.</span>
            </dd>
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
        Arguments are checked against this signature before anything runs or is sent: a wrong count or type raises at once. Where a class does the same thing (health, armour, weapons,
        positions, seats), use the class: a native changes one game, the class changes what the server keeps and every game agrees.
      </p>
    </div>
  );
}

/** What a script gives for a parameter of this type, or gets back for a result. */
function giveIt(p: { name: string; type: string }, result = false): string {
  const t = p.type;
  if (isOut(t)) return 'Native.Out: what the native writes comes back after its result.';
  if (t === 'BOOL') return 'A boolean.';
  if (t === 'int' || t === 'float') return 'A number.';
  if (t === 'Hash' || t === 'Hash32') return result ? 'The 32-bit hash.' : 'The 32-bit hash, or the name (hashed as Hash.Of).';
  if (t === 'Hash64') return p.name === 'modelKey' ? 'The model’s 64-bit key, or its name (as Hash.Model).' : 'The 64-bit number.';
  if (t === 'const char*' || t === 'char*') return 'A string.';
  if (t.startsWith('Vector3')) return result ? 'A Vector3.' : 'A Vector3, or three numbers in a row.';
  if (['Entity', 'Ped', 'Vehicle', 'Object', 'Pickup'].includes(t)) return result ? 'A handle of that game: it means something only there.' : 'A handle of that game, or a Player, Ped, Vehicle, Object or Pickup.';
  if (t.startsWith('Any')) return result ? 'A number.' : 'A number, a boolean or a handle.';
  return result ? 'The handle.' : 'What an earlier native returned.';
}
