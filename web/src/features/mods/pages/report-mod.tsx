// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useState, type FormEvent } from 'react';
import { useSearchParams } from 'react-router';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Field, Input, Textarea } from '@/ui/input';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { reportMod, type NewModReport, type Reason } from '../api';
import { Reasons } from '../components/reasons';

/** The most characters of each field (the API checks them). */
const NAME_MAX = 100;
const SERVER_MAX = 200;
const DETAILS_MAX = 1000;

/** Reports a mod a server uses. The launcher opens it with what it knows (`name`, `sha256`, `page`, `server`). */
export function ReportModPage() {
  useTitle('Report a mod');
  const [given] = useSearchParams();
  const [name, setName] = useState(given.get('name') ?? '');
  const [page, setPage] = useState(given.get('page') ?? '');
  const [server, setServer] = useState(given.get('server') ?? '');
  const [reason, setReason] = useState<Reason | null>(null);
  const [details, setDetails] = useState('');
  const sha256 = given.get('sha256');
  const send = useMutation({ mutationFn: (report: NewModReport) => reportMod(report) });
  const complete = name.trim() && reason;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (complete) send.mutate({ name: name.trim(), ...(page.trim() ? { page: page.trim() } : {}), ...(sha256 ? { sha256 } : {}), server: server.trim(), reason, details });
  };
  return (
    <>
      <PageHeader title="Report a mod" description="For a mod a server uses that harms players, uses your work without permission or breaks the law. Our staff reads every report and can stop a mod on every server." />
      <Card className="max-w-[640px]">
        {send.isSuccess ? (
          <p role="status" className="px-5 py-4 text-body">Thank you. Our staff will look at it.</p>
        ) : (
          <form onSubmit={submit} className="flex flex-col gap-4 px-5 py-4">
            <Field label="Name of the mod">{(props) => <Input {...props} value={name} maxLength={NAME_MAX} onChange={(event) => setName(event.target.value)} />}</Field>
            <Field label="Where it comes from" hint="The address of its page, if you know it.">
              {(props) => <Input {...props} value={page} onChange={(event) => setPage(event.target.value)} />}
            </Field>
            <Field label="Server" hint="Where you met it.">
              {(props) => <Input {...props} value={server} maxLength={SERVER_MAX} onChange={(event) => setServer(event.target.value)} />}
            </Field>
            <Reasons value={reason} onChange={setReason} />
            <Field label="What happened" hint="If it is your work, say where you published it.">
              {(props) => <Textarea {...props} value={details} maxLength={DETAILS_MAX} onChange={(event) => setDetails(event.target.value)} />}
            </Field>
            <Button type="submit" variant="primary" className="self-start" disabled={!complete} loading={send.isPending}>
              Send the report
            </Button>
          </form>
        )}
      </Card>
    </>
  );
}
