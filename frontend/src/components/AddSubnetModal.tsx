"use client";

import { useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import { AdminBadge, Button, ErrorNote, Field, Label, Modal, TextInput } from "./ui";

export function AddSubnetModal({
  networkId,
  networkName,
  onClose,
  onAdded,
}: {
  networkId: number;
  networkName: string;
  onClose: () => void;
  onAdded: () => void;
}) {
  const [cidr, setCidr] = useState("");
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.post(`/networks/${networkId}/subnets`, { cidr });
      onAdded();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  return (
    <Modal
      title="ADD SUBNET"
      subtitle={`Lets ${networkName} reach a real network through a subnet router.`}
      badge={<AdminBadge>ADMIN ONLY</AdminBadge>}
    >
      <form onSubmit={submit} className="flex flex-col gap-5">
        <Field
          label="SUBNET (CIDR)"
          hint="Private ranges only (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16). It must not overlap a subnet of another network."
        >
          <TextInput autoFocus required value={cidr} onChange={(e) => setCidr(e.target.value)} placeholder="192.168.10.0/24" />
        </Field>
        <div className="flex flex-col gap-2 rounded border border-line bg-bg p-[14px]">
          <Label>{"// HOW IT WORKS"}</Label>
          <p className="text-[12px] leading-5 text-muted">
            1. Wiredash allows tag:{networkName} to reach this subnet.
            <br />
            2. Create a client with &quot;Advertise subnet&quot; on a machine inside that LAN.
            <br />
            3. Approve the route here. Until then nothing is reachable.
          </p>
        </div>
        <ErrorNote message={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            CANCEL
          </Button>
          <Button type="submit">ADD SUBNET</Button>
        </div>
      </form>
    </Modal>
  );
}
