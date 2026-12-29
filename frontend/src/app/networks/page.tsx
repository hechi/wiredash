"use client";

import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { AppShell, useMe } from "@/components/AppShell";
import { NewNetworkModal } from "@/components/NewNetworkModal";
import { AdminBadge, Button, Card, Chip, Label, PageHeader } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import type { NetworkSummary } from "@/lib/types";

function NetworkCard({ n }: { n: NetworkSummary }) {
  const down = n.health === "exit_node_down";
  const dot = down ? "bg-red" : n.full_tunnel ? "bg-amber shadow-[0_0_8px_#FFC145]" : "bg-green shadow-[0_0_8px_#3DFFB0]";
  return (
    <Card className="flex flex-1 flex-col gap-4 p-6">
      <div className="flex items-center gap-[10px]">
        <span className={`h-2 w-2 rounded-full ${dot}`} />
        <span className="flex-1 font-heading text-[16px] font-semibold tracking-[1px]">{n.name}</span>
        {down ? <Chip tone="red">EXIT NODE DOWN</Chip> : n.full_tunnel ? <Chip tone="amber">FULL TUNNEL</Chip> : <Chip tone="cyan">ISOLATED</Chip>}
      </div>
      <div className="font-mono text-[12px] text-muted">
        {n.tag} · {n.clients} nodes
      </div>
      <div className="flex gap-4">
        <div className="flex flex-1 flex-col gap-1">
          <Label>CLIENTS</Label>
          <span className="font-heading text-[20px] font-semibold">{n.clients}</span>
        </div>
        <div className="flex flex-1 flex-col gap-1">
          <Label>ONLINE</Label>
          <span className={`font-heading text-[20px] font-semibold ${n.online > 0 ? "text-green" : "text-dim"}`}>{n.online}</span>
        </div>
        <div className="flex flex-1 flex-col gap-1">
          <Label>FULL TUNNEL</Label>
          <span className={`font-heading text-[20px] font-semibold ${n.full_tunnel ? "text-amber" : "text-dim"}`}>
            {n.full_tunnel ? "ON" : "OFF"}
          </span>
        </div>
      </div>
      <Link href={`/networks/detail/?id=${n.id}`} className="font-mono text-[11px] tracking-[1px] text-orange">
        MANAGE ▸
      </Link>
    </Card>
  );
}

function Body() {
  const me = useMe();
  const [nets, setNets] = useState<NetworkSummary[] | null>(null);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    api.get<NetworkSummary[]>("/networks").then(setNets).catch((e: unknown) => setError(errorMessage(e)));
  }, []);
  useEffect(load, [load]);

  const rows: NetworkSummary[][] = [];
  (nets ?? []).forEach((n, i) => {
    if (i % 2 === 0) rows.push([]);
    rows[rows.length - 1]?.push(n);
  });

  return (
    <>
      <PageHeader title="NETWORKS" subtitle="Isolated networks. Clients only reach peers in the same network.">
        {me.role === "admin" && (
          <>
            <AdminBadge>ADMIN</AdminBadge>
            <Button onClick={() => setCreating(true)}>+ NEW NETWORK</Button>
          </>
        )}
      </PageHeader>
      {error && <p className="font-mono text-red">{error}</p>}
      {nets?.length === 0 && <p className="text-muted">No networks yet.</p>}
      {rows.map((row, i) => (
        <div key={i} className="flex gap-4">
          {row.map((n) => (
            <NetworkCard key={n.id} n={n} />
          ))}
          {row.length === 1 && <div className="flex-1" />}
        </div>
      ))}
      {creating && <NewNetworkModal onClose={() => setCreating(false)} onCreated={load} />}
    </>
  );
}

export default function NetworksPage() {
  return (
    <AppShell crumb="NETWORKS">
      <Body />
    </AppShell>
  );
}
