// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardBody, CardHeader } from '@/components/ui/card';
import { Meter } from '@/components/ui/meter';
import { Skeleton } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { bytes, limit, price } from '@/lib/format';
import { usePlans, useSubscription } from '@/lib/queries';
import type { Plan } from '@/lib/types';
import { useTitle } from '@/lib/use-title';
import { cn } from '@/lib/cn';

function features(p: Plan): string[] {
  return [
    limit(p.max_servers, 'servers'),
    p.max_slots === null ? 'Unlimited player slots' : `${p.max_slots} player slots per server`,
    limit(p.max_assets, 'protected assets'),
    p.max_asset_bytes === null ? 'Any upload size' : `Uploads up to ${bytes(p.max_asset_bytes)}`,
    p.monthly_upvotes ? `${p.monthly_upvotes} server list boosts a month` : 'Listed in the server list',
  ];
}

export function SubscriptionPage() {
  useTitle('Subscription');
  const sub = useSubscription();
  const plans = usePlans();
  if (sub.isPending) return <Skeleton className="h-80 w-full" />;
  if (!sub.data) return null;
  const { plan, usage } = sub.data;
  return (
    <>
      <PageHeader title="Subscription" description="Your plan sets how many servers, slots and assets you can run." />
      <Card className="mb-10">
        <CardHeader title={<span className="flex items-center gap-2">{plan.name} <Badge tone="accent">Current plan</Badge></span>} description={plan.price_cents ? `${price(plan.price_cents)} a month` : 'Free forever'} />
        <CardBody className="grid grid-cols-1 gap-6 sm:grid-cols-3">
          <Meter label="Servers" used={usage.servers} max={plan.max_servers} />
          <Meter label="Assets" used={usage.assets} max={plan.max_assets} />
          <div>
            <div className="mb-2 flex items-baseline justify-between text-body">
              <span className="text-fg-3">Player slots</span>
              <span className="tabular-nums">{plan.max_slots ?? '∞'} <span className="text-fg-4">per server</span></span>
            </div>
            <p className="text-caption text-fg-3">{usage.online_servers} of your servers online now · {bytes(usage.asset_bytes)} of assets stored</p>
          </div>
        </CardBody>
      </Card>

      <h2 className="mb-4 text-lead font-semibold">Plans</h2>
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {(plans.data ?? []).map((p) => {
          const current = p.id === plan.id;
          return (
            <Card key={p.id} className={cn('flex flex-col p-5', current && 'border-accent/40')}>
              <div className="flex items-center justify-between">
                <h3 className="font-semibold">{p.name}</h3>
                {current && <Badge tone="accent">Current</Badge>}
              </div>
              <div className="mt-3 text-2xl font-semibold tracking-tight">
                {price(p.price_cents)}
                {p.price_cents > 0 && <span className="text-body font-normal text-fg-3"> / month</span>}
              </div>
              <ul className="mt-5 flex flex-1 flex-col gap-2.5">
                {features(p).map((f) => (
                  <li key={f} className="flex gap-2 text-secondary text-fg/85">
                    <Check className="mt-0.5 size-3.5 shrink-0 text-ok" /> {f}
                  </li>
                ))}
              </ul>
              <Button className="mt-6" disabled>
                {current ? 'Your plan' : 'Coming soon'}
              </Button>
            </Card>
          );
        })}
      </div>
      <p className="mt-6 text-secondary text-fg-3">Paid plans open soon. Until then, support can move you to another plan.</p>
    </>
  );
}
