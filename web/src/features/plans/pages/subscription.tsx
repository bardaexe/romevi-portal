// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check } from 'lucide-react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Meter } from '@/ui/meter';
import { Skeleton } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { bytes, limit, price } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { classNames } from '@/lib/class-names';
import { usePlans, useSubscription, type Plan } from '../api';

function features(plan: Plan): string[] {
  return [
    limit(plan.max_servers, 'servers'),
    plan.max_slots === null ? 'Unlimited player slots' : `${plan.max_slots} player slots per server`,
    limit(plan.max_assets, 'protected assets'),
    plan.max_asset_bytes === null ? 'Any upload size' : `Uploads up to ${bytes(plan.max_asset_bytes)}`,
    plan.monthly_upvotes ? `${plan.monthly_upvotes} server list boosts a month` : 'Listed in the server list',
  ];
}

export function SubscriptionPage() {
  useTitle('Subscription');
  const subscription = useSubscription();
  const plans = usePlans();
  if (subscription.isPending) return <Skeleton className="h-80 w-full" />;
  if (!subscription.data) return null;
  const { plan, usage } = subscription.data;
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
        {(plans.data ?? []).map((offer) => {
          const current = offer.id === plan.id;
          return (
            <Card key={offer.id} className={classNames('flex flex-col p-5', current && 'border-accent/40')}>
              <div className="flex items-center justify-between">
                <h3 className="font-semibold">{offer.name}</h3>
                {current && <Badge tone="accent">Current</Badge>}
              </div>
              <div className="mt-3 text-2xl font-semibold tracking-tight">
                {price(offer.price_cents)}
                {offer.price_cents > 0 && <span className="text-body font-normal text-fg-3"> / month</span>}
              </div>
              <ul className="mt-5 flex flex-1 flex-col gap-2.5">
                {features(offer).map((feature) => (
                  <li key={feature} className="flex gap-2 text-secondary text-fg/85">
                    <Check className="mt-0.5 size-3.5 shrink-0 text-ok" /> {feature}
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
