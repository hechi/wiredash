"use client";

import { Suspense, useCallback, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { AppShell } from "@/components/AppShell";
import { ClientDetailModal } from "@/components/ClientDetailModal";
import { NewClientModal } from "@/components/NewClientModal";
import { Button, Empty, FilterChip, PageHeader, StatusText, Table, THead, TRow } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { timeAgo } from "@/lib/format";
import type { Client, NetworkSummary } from "@/lib/types";

const COLS = [
  { label: "NAME", w: 220 },
  { label: "NETWORK", w: 170 },
  { label: "ADDRESS", w: 150 },
  { label: "STATUS", w: 140 },
  { label: "LAST SEEN", w: 160 },
  { label: "" },
];

function Body() {
  const [clients, setClients] = useState<Client[] | null>(null);
  const [networks, setNetworks] = useState<NetworkSummary[]>([]);
  const [filter, setFilter] = useState<number | null>(null);
  const [query, setQuery] = useState("");
  const [creating, setCreating] = useState(useSearchParams().get("new") === "1");
  const [error, setError] = useState<string | null>(null);
  const [openId, setOpenId] = useState<number | null>(null);

  const load = useCallback(() => {
    api.get<Client[]>("/clients").then(setClients).catch((e: unknown) => setError(errorMessage(e)));
    api.get<NetworkSummary[]>("/networks").then(setNetworks).catch(() => setNetworks([]));
  }, []);
  useEffect(load, [load]);

  const revoke = async (c: Client) => {
    if (!window.confirm(`Revoke ${c.name}? The device will lose access.`)) return;
    try {
      await api.del(`/clients/${c.id}`);
      load();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const visible = (clients ?? []).filter(
    (c) => (filter === null || c.network_id === filter) && c.name.toLowerCase().includes(query.toLowerCase()),
  );

  return (
    <>
      <PageHeader title="MY CLIENTS" subtitle="Devices you created. Create as many as you need.">
        <Button onClick={() => setCreating(true)} disabled={networks.length === 0}>
          + NEW CLIENT
        </Button>
      </PageHeader>
      <div className="flex items-center gap-3">
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="⌕  Search clients..."
          aria-label="Search clients"
          className="w-80 rounded border border-line bg-panel px-[14px] py-[10px] font-mono text-[12px] text-ink outline-none placeholder:text-dim focus:border-cyan"
        />
        <FilterChip active={filter === null} onClick={() => setFilter(null)}>
          ALL NETWORKS
        </FilterChip>
        {networks.map((n) => (
          <FilterChip key={n.id} active={filter === n.id} onClick={() => setFilter(n.id)}>
            {n.name.toUpperCase()}
          </FilterChip>
        ))}
      </div>
      {error && <p className="font-mono text-red">{error}</p>}
      <Table>
        <THead cols={COLS} />
        {clients && visible.length === 0 && (
          <Empty>{networks.length === 0 ? "No networks assigned to you yet. Ask an admin." : "No clients yet."}</Empty>
        )}
        {visible.map((c) => (
          <TRow key={c.id}>
            <button
              style={{ width: 220 }}
              className="text-left text-[13px] font-semibold hover:text-cyan hover:underline"
              onClick={() => setOpenId(c.id)}
            >
              {c.name}
            </button>
            <div style={{ width: 170 }} className={`font-mono text-[12px] ${c.full_tunnel ? "text-amber" : "text-muted"}`}>
              {c.network}
              {c.full_tunnel ? " · FULL" : ""}
            </div>
            <div style={{ width: 150 }} className="font-mono text-[12px] text-cyan">
              {c.address ?? "-"}
            </div>
            <div style={{ width: 140 }}>
              <StatusText status={c.status} />
            </div>
            <div style={{ width: 160 }} className="font-mono text-[12px] text-muted">
              {c.status === "pending" ? "waiting to join" : timeAgo(c.last_seen)}
            </div>
            <div className="flex-1">
              <button onClick={() => revoke(c)} className="font-mono text-[11px] tracking-[1px] text-red hover:underline">
                REVOKE
              </button>
            </div>
          </TRow>
        ))}
      </Table>
      {openId !== null && <ClientDetailModal clientId={openId} onClose={() => setOpenId(null)} onChanged={load} />}
      {creating && (
        <NewClientModal
          networks={networks}
          onClose={() => setCreating(false)}
          onCreated={load}
        />
      )}
    </>
  );
}

export default function ClientsPage() {
  return (
    <AppShell crumb="MY CLIENTS">
      <Suspense>
        <Body />
      </Suspense>
    </AppShell>
  );
}
