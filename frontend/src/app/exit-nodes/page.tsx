"use client";

import { useCallback, useEffect, useState } from "react";
import { AppShell } from "@/components/AppShell";
import { CommandBlock, CopyButton } from "@/components/CommandBlock";
import { Button, ErrorNote, Modal, PageHeader, Table, THead, TRow, Empty } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import type { ExitNode } from "@/lib/types";

const COLS = [
  { label: "NODE", w: 150 },
  { label: "ADDRESS", w: 100 },
  { label: "ADVERTISED ROUTES", w: 240 },
  { label: "APPROVED", w: 120 },
  { label: "NETWORKS", w: 130 },
  { label: "STATUS" },
];

const STATUS = {
  online: { text: "● ONLINE", tone: "text-green" },
  offline: { text: "● OFFLINE", tone: "text-red" },
  waiting: { text: "● WAITING", tone: "text-amber" },
} as const;

function Body() {
  const [nodes, setNodes] = useState<ExitNode[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reg, setReg] = useState<{ command: string; auth_key: string; expires_at: string } | null>(null);

  const load = useCallback(() => {
    api.get<ExitNode[]>("/exit-nodes").then(setNodes).catch((e: unknown) => setError(errorMessage(e)));
  }, []);
  useEffect(load, [load]);

  const approve = async (id: string) => {
    try {
      await api.post(`/exit-nodes/${id}/approve`);
      load();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const register = async () => {
    setError(null);
    try {
      setReg(await api.post("/exit-nodes/register"));
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <>
      <PageHeader title="EXIT NODES" subtitle="Nodes that advertise 0.0.0.0/0. Admins approve them and assign which networks may use them.">
        <Button onClick={register}>+ REGISTER EXIT NODE</Button>
      </PageHeader>
      <ErrorNote message={error} />
      <Table>
        <THead cols={COLS} />
        {nodes?.length === 0 && <Empty>No exit nodes yet. Register one to allow full tunnel.</Empty>}
        {nodes?.map((n) => (
          <TRow key={n.id}>
            <div style={{ width: 150 }} className="text-[13px] font-semibold">
              {n.name}
            </div>
            <div style={{ width: 100 }} className="font-mono text-[12px] text-cyan">
              {n.address ?? "-"}
            </div>
            <div style={{ width: 240 }} className="font-mono text-[12px] text-muted">
              {n.routes.length ? n.routes.join(", ") : "none yet"}
            </div>
            <div style={{ width: 120 }} className="font-mono text-[12px]">
              {n.approved ? (
                <span className="text-muted">yes</span>
              ) : n.status === "waiting" ? (
                <span className="text-dim">-</span>
              ) : (
                <button onClick={() => approve(n.id)} className="text-amber hover:underline">
                  approve
                </button>
              )}
            </div>
            <div style={{ width: 130 }} className="font-mono text-[12px] text-muted">
              {n.networks.length ? n.networks.join(", ") : "none"}
            </div>
            <div className={`font-mono text-[11px] tracking-[1px] ${STATUS[n.status].tone}`}>{STATUS[n.status].text}</div>
          </TRow>
        ))}
      </Table>
      {reg && (
        <Modal title="REGISTER EXIT NODE" subtitle="Run this on the machine that should carry the traffic." width={720}>
          <p className="-mt-2 text-[12px] text-amber">
            One-time key, shown once. After the node joins, approve its routes here.
          </p>
          <CommandBlock text={reg.command} />
          <div className="flex gap-3">
            <CopyButton text={reg.command} label="COPY COMMAND" variant="primary" />
            <Button
              variant="ghost"
              onClick={() => {
                setReg(null);
                load();
              }}
            >
              DONE
            </Button>
          </div>
        </Modal>
      )}
    </>
  );
}

export default function ExitNodesPage() {
  return (
    <AppShell crumb="EXIT NODES">
      <Body />
    </AppShell>
  );
}
