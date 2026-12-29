"use client";

import { useEffect, useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import type { CreatedClient, NetworkDetail, NetworkSummary } from "@/lib/types";
import { useMe } from "./AppShell";
import { AdminBadge, Button, ErrorNote, Field, Modal, Select, TextInput, Toggle } from "./ui";
import { CommandBlock, CopyButton } from "./CommandBlock";

export function NewClientModal({
  networks,
  initialNetworkId,
  onClose,
  onCreated,
}: {
  networks: NetworkSummary[];
  initialNetworkId?: number;
  onClose: () => void;
  onCreated: () => void;
}) {
  const [name, setName] = useState("");
  const [networkId, setNetworkId] = useState<number | undefined>(initialNetworkId ?? networks[0]?.id);
  const [error, setError] = useState<string | null>(null);
  const [created, setCreated] = useState<CreatedClient | null>(null);
  const me = useMe();
  const [subnets, setSubnets] = useState<NetworkDetail["subnets"]>([]);
  const [subnetId, setSubnetId] = useState<string>("");

  useEffect(() => {
    if (networkId === undefined && networks[0]) setNetworkId(networks[0].id);
  }, [networks, networkId]);

  // Admins can make the new client the subnet router of one of the network's subnets.
  useEffect(() => {
    setSubnetId("");
    if (me.role !== "admin" || networkId === undefined) {
      setSubnets([]);
      return;
    }
    api
      .get<NetworkDetail>(`/networks/${networkId}`)
      .then((d) => setSubnets(d.subnets))
      .catch(() => setSubnets([]));
  }, [me.role, networkId]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const res = await api.post<CreatedClient>("/clients", {
        name,
        network_id: networkId,
        advertise_subnet_id: subnetId ? Number(subnetId) : undefined,
      });
      setCreated(res);
      onCreated();
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  if (created) {
    const lines = `# 1. Install the Tailscale app (tailscale.com/download)\n# 2. Run this on the device:\n\ntailscale up \\\n  --login-server ${created.login_server} \\\n  --authkey ${created.auth_key} \\\n  --hostname ${created.name} \\\n  --accept-routes${created.advertise_routes ? ` \\\n  --advertise-routes=${created.advertise_routes}` : ""}\n\n# single-use key for ${created.tag}, expires ${new Date(created.expires_at).toLocaleString()}`;
    return (
      <Modal
        title={created.name.toUpperCase()}
        eyebrow={<span className="font-mono text-[11px] tracking-[1.5px] text-green">● CLIENT CREATED</span>}
        width={720}
        tone="green"
        top={130}
      >
        <span className="-mt-3 text-[12px] text-amber">This one-time key is shown only once. Use it on the device before it expires.</span>
        <CommandBlock text={lines} />
        <div className="flex gap-3">
          <CopyButton text={created.command} label="COPY COMMAND" variant="primary" />
          <CopyButton text={created.auth_key} label="COPY KEY" />
          <Button variant="ghost" onClick={onClose}>
            DONE
          </Button>
        </div>
      </Modal>
    );
  }

  const net = networks.find((n) => n.id === networkId);
  return (
    <Modal title="NEW CLIENT" subtitle="Creates a one-time key to join one device to this network.">
      <form onSubmit={submit} className="flex flex-col gap-[22px]">
        <Field label="CLIENT NAME">
          <TextInput
            autoFocus
            required
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="holden-phone"
            pattern="[a-z0-9]([a-z0-9\-]{0,61}[a-z0-9])?"
            title="Lowercase letters, digits and dashes. Starts and ends with a letter or digit."
          />
        </Field>
        <Field label="NETWORK" hint="Peers in this network can reach each other. Internet traffic is not tunneled.">
          <Select value={networkId ?? ""} onChange={(e) => setNetworkId(Number(e.target.value))} required>
            {networks.map((n) => (
              <option key={n.id} value={n.id}>
                {n.name} · {n.tag}
              </option>
            ))}
          </Select>
        </Field>
        <div className="flex items-center rounded border border-line bg-panel p-[14px]">
          <div className="flex flex-1 flex-col gap-1">
            <span className="text-[13px] font-semibold text-muted">Route all traffic (full tunnel)</span>
            <span className="font-mono text-[11px] text-amber">
              🔒 ADMIN ONLY · {net?.full_tunnel ? "ON FOR THIS NETWORK" : "OFF FOR THIS NETWORK"}
            </span>
          </div>
          <Toggle on={Boolean(net?.full_tunnel)} disabled label="Full tunnel" />
        </div>
        {me.role === "admin" && (
          <div className="flex items-center rounded border border-line bg-panel p-[14px]">
            <div className="flex flex-1 flex-col gap-[6px]">
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-semibold">Advertise subnet (subnet router)</span>
                <AdminBadge />
              </div>
              <select
                aria-label="Advertise subnet"
                value={subnetId}
                onChange={(e) => setSubnetId(e.target.value)}
                disabled={subnets.length === 0}
                className="w-[260px] appearance-none bg-transparent font-mono text-[12px] text-muted outline-none disabled:opacity-60"
              >
                <option value="">{subnets.length === 0 ? "no subnets in this network" : "none"}</option>
                {subnets.map((sn) => (
                  <option key={sn.id} value={sn.id}>
                    {sn.cidr}
                  </option>
                ))}
              </select>
            </div>
            <span className="font-mono text-[13px] text-muted">▾</span>
          </div>
        )}
        <ErrorNote message={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            CANCEL
          </Button>
          <Button type="submit" disabled={!networkId}>
            CREATE CLIENT
          </Button>
        </div>
      </form>
    </Modal>
  );
}
