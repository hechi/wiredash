"use client";

import { useEffect, useState } from "react";
import { AppShell, useMe } from "@/components/AppShell";
import { Card, Label, PageHeader, Button } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { buildPolyline, clock } from "@/lib/format";
import type { Dashboard } from "@/lib/types";
import Link from "next/link";

const EVENT_TONE: Record<string, string> = {
  CLIENT_CREATED: "text-cyan",
  CLIENT_REVOKED: "text-magenta",
  NETWORK_CREATED: "text-green",
  FULL_TUNNEL_ON: "text-amber",
  FULL_TUNNEL_OFF: "text-muted",
  NODE_OFFLINE: "text-red",
};

function Stat({ label, value, sub, tone, mono }: { label: string; value: string; sub: string; tone: string; mono?: boolean }) {
  return (
    <Card className="flex flex-1 flex-col gap-2 p-5">
      <Label>{label}</Label>
      <div className={`font-heading text-[32px] font-semibold leading-tight ${tone}`}>{value}</div>
      <div className={`text-[12px] text-muted ${mono ? "font-mono" : ""}`}>{sub}</div>
    </Card>
  );
}

function Body() {
  const me = useMe();
  const [data, setData] = useState<Dashboard | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.get<Dashboard>("/dashboard").then(setData).catch((e: unknown) => setError(errorMessage(e)));
  }, []);

  if (error) return <p className="font-mono text-red">{error}</p>;
  if (!data) return null;

  const points = buildPolyline(data.online_series, 720, 130);
  return (
    <>
      <PageHeader title="OVERVIEW" subtitle="Live state of your networks and clients.">
        <Link href="/clients/?new=1">
          <Button>+ NEW CLIENT</Button>
        </Link>
      </PageHeader>
      <div className="flex gap-4">
        <Stat label="NETWORKS" value={String(data.networks.length)} sub={`${data.full_tunnel_off} with full tunnel off`} tone="text-orange" />
        <Stat
          label="CLIENTS ONLINE"
          value={`${data.clients_online} / ${data.clients_total}`}
          sub={`${data.clients_idle} idle`}
          tone="text-cyan"
        />
        <Stat
          label="PENDING KEYS"
          value={String(data.pending_keys)}
          sub="one-time keys not used yet"
          tone="text-magenta"
        />
        <Stat
          label="EXIT NODES"
          value={`${data.exit_nodes_up} UP`}
          sub={`${data.exit_nodes_total} registered`}
          tone={data.exit_nodes_up === data.exit_nodes_total ? "text-green" : "text-amber"}
          mono
        />
      </div>
      <div className="flex gap-4">
        <Card className="flex min-h-[280px] flex-1 flex-col gap-3 p-5">
          <Label>{"// ONLINE CLIENTS · LAST 24H"}</Label>
          {points ? (
            <svg viewBox="0 0 720 130" preserveAspectRatio="none" className="h-[130px] w-full" role="img" aria-label="Online clients over 24 hours">
              <defs>
                <linearGradient id="area" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stopColor="#22E4FF" stopOpacity="0.33" />
                  <stop offset="1" stopColor="#22E4FF" stopOpacity="0" />
                </linearGradient>
              </defs>
              <polygon points={`0,130 ${points} 720,130`} fill="url(#area)" />
              <polyline points={points} fill="none" stroke="#22E4FF" strokeWidth="2" vectorEffect="non-scaling-stroke" />
            </svg>
          ) : (
            <p className="font-mono text-[12px] text-dim">Collecting data. A point is added every minute.</p>
          )}
          <div className="flex justify-between font-mono text-[10px] text-dim">
            {["00:00", "04:00", "08:00", "12:00", "16:00", "20:00", "NOW"].map((t) => (
              <span key={t}>{t}</span>
            ))}
          </div>
        </Card>
        <Card className="flex w-[360px] flex-col gap-[14px] p-5">
          <Label>{"// NETWORKS"}</Label>
          {data.networks.length === 0 && <p className="text-muted">No networks yet.</p>}
          {data.networks.map((n) => (
            <div key={n.id} className="flex items-center gap-[10px]">
              <span className={`h-2 w-2 rounded-full ${n.full_tunnel ? "bg-amber" : "bg-green"}`} />
              <span className="text-[13px] font-semibold">{n.name}</span>
              <span className={`font-mono text-[11px] ${n.full_tunnel ? "text-amber" : "text-muted"}`}>
                {n.clients} clients · {n.full_tunnel ? "FULL TUNNEL" : n.tag}
              </span>
            </div>
          ))}
        </Card>
      </div>
      <Card className="flex flex-col gap-[14px] p-5">
        <Label>{me.role === "admin" ? "// RECENT ACTIVITY" : "// YOUR RECENT ACTIVITY"}</Label>
        {data.activity.length === 0 && <p className="text-muted">Nothing yet.</p>}
        {data.activity.map((a, i) => (
          <div key={i} className="flex gap-6">
            <span className="w-[72px] font-mono text-[11px] text-dim">{clock(a.ts)}</span>
            <span className={`w-[140px] font-mono text-[11px] ${EVENT_TONE[a.event] ?? "text-muted"}`}>{a.event}</span>
            <span className="text-[12px]">
              {a.details ? `${a.actor} · ${a.details}` : a.actor}
            </span>
          </div>
        ))}
      </Card>
    </>
  );
}

export default function DashboardPage() {
  return (
    <AppShell crumb="DASHBOARD">
      <Body />
    </AppShell>
  );
}
