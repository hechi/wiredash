"use client";

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useCallback, useEffect, useState } from "react";
import { AddSubnetModal } from "@/components/AddSubnetModal";
import { AppShell, useMe, useSetCrumb } from "@/components/AppShell";
import { NewClientModal } from "@/components/NewClientModal";
import {
  AdminBadge,
  Button,
  Card,
  Chip,
  ErrorNote,
  Label,
  Select,
  StatusText,
  Table,
  THead,
  TRow,
  Toggle,
} from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import type { ExitNode, HeadscaleConfig, NetworkDetail, NetworkSummary, Subnet } from "@/lib/types";

const COLS = [
  { label: "CLIENT", w: 190 },
  { label: "OWNER", w: 130 },
  { label: "ADDRESS", w: 110 },
  { label: "STATUS" },
];

const SUBNET_COLS = [
  { label: "SUBNET", w: 190 },
  { label: "SUBNET ROUTER", w: 240 },
  { label: "ROUTE", w: 200 },
  { label: "ACCESS", w: 330 },
];

const ROUTE: Record<Subnet["route"], { text: string; tone: string }> = {
  approved: { text: "● APPROVED", tone: "text-green" },
  waiting: { text: "● WAITING FOR APPROVAL", tone: "text-amber" },
  not_advertised: { text: "● NOT ADVERTISED", tone: "text-dim" },
};

const RULE_LABEL = { peers: "ALLOW · PEERS", subnet: "ALLOW · SUBNET", internet: "ALLOW · INTERNET" } as const;

function SyncState({ config, onResync }: { config: HeadscaleConfig; onResync: () => void }) {
  if (config.sync === "in_sync") return <span className="font-mono text-[10px] tracking-[1px] text-green">● IN SYNC</span>;
  if (config.sync === "unknown") return <span className="font-mono text-[10px] tracking-[1px] text-dim">● UNKNOWN</span>;
  return (
    <span className="flex items-center gap-3 font-mono text-[10px] tracking-[1px]">
      <span className="text-red">● OUT OF SYNC</span>
      <button onClick={onResync} className="text-amber hover:underline">
        RE-SYNC
      </button>
    </span>
  );
}

function ConfigSection({ net, onResync }: { net: NetworkDetail; onResync: () => void }) {
  const config = net.config;
  if (!config) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <Label>{"// HEADSCALE CONFIG"}</Label>
        <SyncState config={config} onResync={onResync} />
      </div>
      {config.rules.map((r) => (
        <div key={`${r.kind}-${r.to}`} className="flex flex-col gap-1 rounded border border-line bg-bg px-3 py-[10px]">
          <div className="flex items-center justify-between">
            <span className="font-mono text-[10px] tracking-[1.5px] text-cyan">{RULE_LABEL[r.kind]}</span>
            {!r.applied && <span className="font-mono text-[10px] tracking-[1px] text-red">NOT APPLIED</span>}
          </div>
          <span className="break-all font-mono text-[12px] text-ink">
            {r.from} → {r.to}
          </span>
        </div>
      ))}
      {!net.full_tunnel && (
        <div className="flex flex-col gap-1 rounded border border-line px-3 py-[10px]">
          <span className="font-mono text-[10px] tracking-[1.5px] text-dim">NO RULE · INTERNET</span>
          <span className="font-mono text-[12px] text-dim">full tunnel is off</span>
        </div>
      )}
    </div>
  );
}

function SubnetsCard({
  net,
  onAdd,
  onChanged,
  onError,
}: {
  net: NetworkDetail;
  onAdd: () => void;
  onChanged: () => void;
  onError: (message: string) => void;
}) {
  const act = async (fn: () => Promise<unknown>) => {
    try {
      await fn();
      onChanged();
    } catch (e) {
      onError(errorMessage(e));
    }
  };
  return (
    <Card className="overflow-hidden">
      <div className="flex items-center px-5 pb-4 pt-5">
        <div className="flex flex-1 flex-col gap-1">
          <Label>{"// ADVERTISED SUBNETS"}</Label>
          <span className="text-[12px] text-muted">Real networks that this network can reach through a subnet router. Admin only.</span>
        </div>
        <Button variant="cyan" onClick={onAdd} className="px-4 py-[10px]">
          + ADD SUBNET
        </Button>
      </div>
      <THead cols={SUBNET_COLS} />
      {net.subnets.length === 0 && (
        <div className="border-t border-rowline px-5 py-6 font-mono text-[12px] text-dim">No subnets yet.</div>
      )}
      {net.subnets.map((s) => (
        <TRow key={s.id}>
          <div style={{ width: 190 }} className="font-mono text-[12px] text-cyan">
            {s.cidr}
          </div>
          <div style={{ width: 240 }} className={s.router ? "text-[13px] font-semibold" : "text-[13px] text-dim"}>
            {s.router ? `${s.router.name}  ·  ${s.router.address ?? "-"}` : "no router yet"}
          </div>
          <div style={{ width: 200 }} className={`font-mono text-[11px] tracking-[1px] ${ROUTE[s.route].tone}`}>
            {ROUTE[s.route].text}
          </div>
          <div style={{ width: 330 }} className="font-mono text-[12px]">
            {s.route === "approved" && <span className="text-muted">{s.access}</span>}
            {s.route === "waiting" && (
              <button className="text-amber hover:underline" onClick={() => act(() => api.post(`/networks/${net.id}/subnets/${s.id}/approve`))}>
                approve
              </button>
            )}
            {s.route === "not_advertised" && <span className="text-dim">create a client that advertises it</span>}
          </div>
          <button
            className="font-mono text-[11px] tracking-[1px] text-red hover:underline"
            onClick={() => {
              if (window.confirm(`Remove ${s.cidr}? The network loses access to it.`)) void act(() => api.del(`/networks/${net.id}/subnets/${s.id}`));
            }}
          >
            REMOVE
          </button>
        </TRow>
      ))}
    </Card>
  );
}

function Body() {
  const me = useMe();
  const setCrumb = useSetCrumb();
  const router = useRouter();
  const id = Number(useSearchParams().get("id"));
  const [net, setNet] = useState<NetworkDetail | null>(null);
  const [exits, setExits] = useState<ExitNode[]>([]);
  const [pickedExit, setPickedExit] = useState<string>("");
  const [summary, setSummary] = useState<NetworkSummary[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [addingSubnet, setAddingSubnet] = useState(false);

  const load = useCallback(() => {
    api.get<NetworkDetail>(`/networks/${id}`).then(setNet).catch((e: unknown) => setError(errorMessage(e)));
    api.get<NetworkSummary[]>("/networks").then(setSummary).catch(() => setSummary([]));
    if (me.role === "admin") api.get<ExitNode[]>("/exit-nodes").then(setExits).catch(() => setExits([]));
  }, [id, me.role]);
  useEffect(load, [load]);
  useEffect(() => {
    if (net) setCrumb(`NETWORKS / ${net.name.toUpperCase()}`);
  }, [net, setCrumb]);

  if (error && !net) return <p className="font-mono text-red">{error}</p>;
  if (!net) return null;

  const approved = exits.filter((e) => e.approved && e.status !== "waiting");
  const exitChoice = pickedExit || net.exit_node || approved[0]?.id || "";
  const exitName = net.exit_node_name ?? exits.find((e) => e.id === net.exit_node)?.name;

  const guard = async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
      load();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const setFullTunnel = (on: boolean) =>
    guard(() => api.patch(`/networks/${id}`, on ? { full_tunnel: true, exit_node: exitChoice } : { full_tunnel: false }));
  const resync = () => guard(() => api.post("/policy/resync"));
  const remove = async () => {
    if (!window.confirm(`Delete network ${net.name}? All its clients are removed.`)) return;
    try {
      await api.del(`/networks/${id}`);
      router.replace("/networks/");
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const details = [
    ["TAG", net.tag],
    ["EXIT NODE", exitName ?? (net.exit_node ? net.exit_node : "none")],
    ["MAGICDNS", net.magic_dns],
    ["CREATED", `${new Date(net.created_at * 1000).toISOString().slice(0, 10)} by ${net.created_by ?? "unknown"}`],
  ];

  return (
    <>
      <div className="flex items-end gap-3">
        <div className="flex flex-1 flex-col gap-2">
          <Link href="/networks/" className="font-mono text-[11px] tracking-[1px] text-dim">
            ◂ ALL NETWORKS
          </Link>
          <div className="flex items-center gap-[14px]">
            <h1 className="font-heading text-[24px] font-semibold tracking-[2px]">{net.name.toUpperCase()}</h1>
            {net.health === "exit_node_down" ? (
              <Chip tone="red">EXIT NODE DOWN</Chip>
            ) : net.full_tunnel ? (
              <Chip tone="amber">FULL TUNNEL</Chip>
            ) : (
              <Chip tone="cyan">ISOLATED</Chip>
            )}
          </div>
        </div>
        {me.role === "admin" && (
          <Button variant="danger" onClick={remove}>
            DELETE
          </Button>
        )}
        <Button onClick={() => setAdding(true)}>+ ADD CLIENT</Button>
      </div>
      <ErrorNote message={error} />
      <div className="flex items-start gap-4">
        <div className="flex-1">
          <Table>
            <THead cols={COLS} />
            {net.clients.map((c) => (
              <TRow key={c.id}>
                <div style={{ width: 190 }} className="text-[13px] font-semibold">
                  {c.name}
                </div>
                <div style={{ width: 130 }} className="font-mono text-[12px] text-muted">
                  {c.owner}
                </div>
                <div style={{ width: 110 }} className="font-mono text-[12px] text-cyan">
                  {c.address ?? "-"}
                </div>
                <StatusText status={c.status} />
              </TRow>
            ))}
            {net.clients.length === 0 && <div className="px-5 py-6 font-mono text-[12px] text-dim">No clients in this network yet.</div>}
          </Table>
        </div>
        <Card className="flex w-[380px] flex-col gap-[14px] p-6">
          <Label>{"// TRAFFIC POLICY"}</Label>
          <div className="flex items-center gap-3 rounded border border-line bg-bg p-[14px]">
            <div className="flex flex-1 flex-col gap-1">
              <span className="text-[13px] font-semibold">Peer-to-peer in network</span>
              <span className="text-[12px] text-muted">Clients reach each other only. No internet, no other networks.</span>
            </div>
            <Toggle on disabled label="Peer-to-peer" />
          </div>
          <div className="flex items-center gap-3 rounded border border-line bg-bg p-[14px]">
            <div className="flex flex-1 flex-col gap-1">
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-semibold">Full tunnel</span>
                <AdminBadge />
              </div>
              <span className="text-[12px] text-muted">Route all client traffic through an approved exit node. Off by default.</span>
            </div>
            <Toggle
              on={net.full_tunnel}
              disabled={me.role !== "admin" || (!net.full_tunnel && !exitChoice)}
              onChange={setFullTunnel}
              label="Full tunnel"
            />
          </div>
          {me.role === "admin" && !net.full_tunnel && (
            <div className="flex flex-col gap-2">
              <Label>EXIT NODE</Label>
              {approved.length === 0 ? (
                <span className="text-[12px] text-amber">No approved exit node. Register and approve one first.</span>
              ) : (
                <Select value={exitChoice} onChange={(e) => setPickedExit(e.target.value)}>
                  {approved.map((x) => (
                    <option key={x.id} value={x.id}>
                      {x.name}
                    </option>
                  ))}
                </Select>
              )}
            </div>
          )}
          <ConfigSection net={net} onResync={resync} />
          <Label>{"// DETAILS"}</Label>
          <dl className="grid grid-cols-[88px_1fr] gap-y-[6px] font-mono text-[12px] leading-[22px]">
            {details.map(([k, v]) => (
              <div key={k} className="contents">
                <dt className="text-muted">{k}</dt>
                <dd className="break-all text-muted">{v}</dd>
              </div>
            ))}
          </dl>
        </Card>
      </div>
      {me.role === "admin" && (
        <SubnetsCard net={net} onAdd={() => setAddingSubnet(true)} onChanged={load} onError={setError} />
      )}
      {adding && <NewClientModal networks={summary} initialNetworkId={id} onClose={() => setAdding(false)} onCreated={load} />}
      {addingSubnet && (
        <AddSubnetModal networkId={id} networkName={net.name} onClose={() => setAddingSubnet(false)} onAdded={load} />
      )}
    </>
  );
}

export default function NetworkDetailPage() {
  return (
    <AppShell crumb="NETWORKS">
      <Suspense>
        <Body />
      </Suspense>
    </AppShell>
  );
}
