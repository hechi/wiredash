"use client";

import { useEffect, useState } from "react";
import { AppShell } from "@/components/AppShell";
import { Empty, FilterChip, PageHeader, Table, THead, TRow } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { timestamp } from "@/lib/format";
import type { AuditRow } from "@/lib/types";

const FILTERS = [
  { key: "", label: "ALL EVENTS" },
  { key: "clients", label: "CLIENTS" },
  { key: "networks", label: "NETWORKS" },
  { key: "policy", label: "POLICY" },
  { key: "auth", label: "AUTH" },
];

const TONE: Record<string, string> = {
  CLIENT_CREATED: "text-cyan",
  CLIENT_REVOKED: "text-magenta",
  NETWORK_CREATED: "text-green",
  NETWORK_DELETED: "text-red",
  FULL_TUNNEL_ON: "text-amber",
  EXIT_NODE_APPROVED: "text-green",
  SUBNET_ADDED: "text-green",
  SUBNET_REMOVED: "text-magenta",
  SUBNET_ROUTE_APPROVED: "text-green",
  POLICY_RESYNCED: "text-amber",
};

const COLS = [{ label: "TIME", w: 190 }, { label: "EVENT", w: 210 }, { label: "ACTOR", w: 190 }, { label: "DETAILS" }];

function toCsv(rows: AuditRow[]): string {
  const esc = (v: string) => `"${v.replace(/"/g, '""')}"`;
  return ["time,event,actor,details", ...rows.map((r) => [timestamp(r.ts), r.event, r.actor, r.details].map(esc).join(","))].join("\n");
}

function Body() {
  const [kind, setKind] = useState("");
  const [rows, setRows] = useState<AuditRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api.get<AuditRow[]>(`/audit?kind=${kind}`).then(setRows).catch((e: unknown) => setError(errorMessage(e)));
  }, [kind]);

  const exportCsv = () => {
    const url = URL.createObjectURL(new Blob([toCsv(rows ?? [])], { type: "text/csv" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "wiredash-audit.csv";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <>
      <PageHeader title="AUDIT LOG" subtitle="Every change to networks, clients, users and policies.">
        <button onClick={exportCsv} className="rounded border border-cyan px-5 py-3 font-heading text-[12px] font-semibold tracking-[1.5px] text-cyan">
          EXPORT CSV
        </button>
      </PageHeader>
      <div className="flex gap-3">
        {FILTERS.map((f) => (
          <FilterChip key={f.key} active={kind === f.key} onClick={() => setKind(f.key)}>
            {f.label}
          </FilterChip>
        ))}
      </div>
      {error && <p className="font-mono text-red">{error}</p>}
      <Table>
        <THead cols={COLS} />
        {rows?.length === 0 && <Empty>No events.</Empty>}
        {rows?.map((r) => (
          <TRow key={r.id}>
            <div style={{ width: 190 }} className="font-mono text-[12px] text-dim">
              {timestamp(r.ts)}
            </div>
            <div style={{ width: 210 }} className={`font-mono text-[11px] ${TONE[r.event] ?? "text-muted"}`}>
              {r.event}
            </div>
            <div style={{ width: 190 }} className="text-[13px]">
              {r.actor}
            </div>
            <div className="flex-1 text-[13px] text-muted">{r.details}</div>
          </TRow>
        ))}
      </Table>
    </>
  );
}

export default function AuditPage() {
  return (
    <AppShell crumb="AUDIT LOG">
      <Body />
    </AppShell>
  );
}
