// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { dateTime } from '@/lib/format';
import type { ReactNode } from 'react';
import { ids, shown, words } from '../words';
import { useNames, type Fact } from '../api';

/** What stands in every row for the page itself, not for people. */
const HIDDEN = ['id', 'link'];

/**
 * Rows the service sends, as a table with whatever columns they have. Nothing here says what they
 * mean: the names of the columns are the service's.
 */
export function Facts({ rows, lead }: { rows: Fact[]; lead?: { title: string; cell: (row: Fact) => ReactNode } }) {
  const found = ids(rows);
  const names = useNames(found, found);
  const columns = [...new Set(rows.flatMap((row) => Object.keys(row)))].filter((column) => !HIDDEN.includes(column));
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-secondary">
        <thead className="border-b border-line text-fg-3">
          <tr>
            {lead && <th className="px-5 py-2.5 font-medium">{lead.title}</th>}
            {columns.map((column) => (
              <th key={column} className="px-5 py-2.5 font-medium whitespace-nowrap">
                {words(column)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-line text-fg-2">
          {rows.map((row, index) => (
            <tr key={String(row.id ?? index)}>
              {lead && <td className="px-5 py-2.5">{lead.cell(row)}</td>}
              {columns.map((column) => (
                <td key={column} className="max-w-64 truncate px-5 py-2.5 whitespace-nowrap" title={String(row[column] ?? '')}>
                  {shown(row[column], names, dateTime)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
