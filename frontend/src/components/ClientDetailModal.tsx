"use client";

import { useEffect, useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import { timeAgo, timestamp } from "@/lib/format";
import type { ClientDetail, ClientStatus } from "@/lib/types";
import { Button, ErrorNote, Label, Modal, TextInput } from "./ui";

const STATUS: Record<ClientStatus, { text: string; tone: string }> = {
  online: { text: "● ONLINE", tone: "text-green" },
  idle: { text: "● IDLE", tone: "text-amber" },
  offline: { text: "● OFFLINE", tone: "text-dim" },
  pending: { text: "● WAITING TO JOIN", tone: "text-amber" },
};

function iso(value: string | null, empty: string): string {
  if (!value) return empty;
  const t = Date.parse(value);
  return Number.isNaN(t) ? empty : timestamp(Math.floor(t / 1000)).slice(0, 16);
}

export function ClientDetailModal({
  clientId,
  onClose,
  onChanged,
}: {
  clientId: number;
  onClose: () => void;
  onChanged: () => void;
}) {
  const [client, setClient] = useState<ClientDetail | null>(null);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const load = () =>
    api
      .get<ClientDetail>(`/clients/${clientId}`)
      .then((c) => {
        setClient(c);
        setName(c.name);
      })
      .catch((e: unknown) => setError(errorMessage(e)));
  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- load once per client
  }, [clientId]);

  const rename = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.patch(`/clients/${clientId}`, { name });
      await load();
      onChanged();
    } catch (err) {
      setError(errorMessage(err));
    }
  };
  const revoke = async () => {
    if (!client || !window.confirm(`Revoke ${client.name}? The device loses access.`)) return;
    try {
      await api.del(`/clients/${clientId}`);
      onChanged();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  if (!client) {
    return (
      <Modal title="CLIENT" width={680} top={130}>
        <ErrorNote message={error ?? "Loading..."} />
      </Modal>
    );
  }
  const details: [string, string][] = [
    ["NETWORK", `${client.network} (${client.tag})`],
    ["IPV4", client.ipv4 ?? "-"],
    ["IPV6", client.ipv6 ?? "-"],
    ["MAGICDNS", client.magic_dns ?? "-"],
    ["LAST SEEN", client.status === "pending" ? "never" : timeAgo(client.last_seen)],
    ["KEY EXPIRY", client.status === "pending" ? "-" : iso(client.key_expiry, "never")],
    ["JOINED", iso(client.joined_at, "not yet")],
    ["CREATED", `${timestamp(client.created_at).slice(0, 16)} by ${client.owner}`],
  ];
  return (
    <Modal
      title={client.name.toUpperCase()}
      subtitle={`Client in ${client.network}, owned by ${client.owner}.`}
      eyebrow={<span className={`font-mono text-[11px] tracking-[1.5px] ${STATUS[client.status].tone}`}>{STATUS[client.status].text}</span>}
      width={680}
      top={130}
    >
      <form onSubmit={rename} className="flex flex-col gap-2">
        <Label>NAME</Label>
        <div className="flex items-center gap-3">
          <TextInput aria-label="Client name" className="flex-1" required value={name} onChange={(e) => setName(e.target.value)} />
          <Button type="submit" variant="cyan" disabled={name.trim() === client.name}>
            RENAME
          </Button>
        </div>
        <span className="text-[12px] text-dim">Also renames the device in Headscale, so its MagicDNS name changes.</span>
      </form>
      <div className="flex flex-col gap-[10px] rounded border border-line bg-bg p-4">
        <Label>{"// DETAILS"}</Label>
        <dl className="grid grid-cols-[104px_1fr] font-mono text-[12px] leading-[22px] text-muted">
          {details.map(([k, v]) => (
            <div key={k} className="contents">
              <dt>{k}</dt>
              <dd className="break-all">{v}</dd>
            </div>
          ))}
        </dl>
      </div>
      <ErrorNote message={error} />
      <div className="flex">
        <Button variant="danger" onClick={revoke}>
          REVOKE
        </Button>
        <div className="flex-1" />
        <Button variant="ghost" onClick={onClose}>
          DONE
        </Button>
      </div>
    </Modal>
  );
}
