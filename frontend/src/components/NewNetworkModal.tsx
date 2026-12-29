"use client";

import { useEffect, useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import type { UserRow } from "@/lib/types";
import { AdminBadge, Button, ErrorNote, Field, Modal, TextInput, Toggle } from "./ui";

export function NewNetworkModal({ onClose, onCreated }: { onClose: () => void; onCreated: () => void }) {
  const [name, setName] = useState("");
  const [users, setUsers] = useState<UserRow[]>([]);
  const [members, setMembers] = useState<number[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.get<UserRow[]>("/users").then((u) => setUsers(u.filter((x) => x.role === "member"))).catch(() => setUsers([]));
  }, []);

  const tag = `tag:${name.trim().toLowerCase() || "name"}`;
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.post("/networks", { name, member_ids: members });
      onCreated();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  return (
    <Modal
      title="NEW NETWORK"
      subtitle="Creates an isolated network (ACL group) in Headscale."
      width={600}
      top={160}
      badge={<AdminBadge>ADMIN ONLY</AdminBadge>}
    >
      <form onSubmit={submit} className="flex flex-col gap-5">
        <div className="flex gap-4">
          <div className="flex-1">
            <Field label="NAME">
              <TextInput
                autoFocus
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="wallace-hq"
                pattern="[a-z0-9][a-z0-9\-]{1,30}"
                title="2-31 characters: lowercase letters, digits and dashes"
              />
            </Field>
          </div>
          <div className="flex-1">
            <Field label="ACL TAG (AUTO)">
              <TextInput value={tag} readOnly className="text-muted" />
            </Field>
          </div>
        </div>
        <Field label="MEMBERS" hint={users.length === 0 ? "No members yet. Invite users first, then assign them here." : undefined}>
          <div className="flex flex-wrap gap-2">
            {users.map((u) => {
              const on = members.includes(u.id);
              return (
                <button
                  type="button"
                  key={u.id}
                  onClick={() => setMembers(on ? members.filter((m) => m !== u.id) : [...members, u.id])}
                  className={`rounded border px-3 py-2 font-mono text-[12px] ${on ? "border-cyan bg-cyan/10 text-cyan" : "border-line text-muted"}`}
                >
                  {u.name}
                </button>
              );
            })}
          </div>
        </Field>
        <div className="flex items-center rounded border border-line bg-panel p-[14px]">
          <div className="flex flex-1 flex-col gap-1">
            <span className="text-[13px] font-semibold">Peer-to-peer in network</span>
            <span className="text-[12px] text-muted">Always on. Clients only reach peers in this network.</span>
          </div>
          <Toggle on disabled label="Peer-to-peer" />
        </div>
        <div className="flex items-center rounded border border-line bg-panel p-[14px]">
          <div className="flex flex-1 flex-col gap-1">
            <span className="text-[13px] font-semibold">Allow full tunnel</span>
            <span className="text-[12px] text-muted">Off by default. Enable it later on the network page, with an approved exit node.</span>
          </div>
          <Toggle on={false} disabled label="Full tunnel" />
        </div>
        <ErrorNote message={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            CANCEL
          </Button>
          <Button type="submit">CREATE NETWORK</Button>
        </div>
      </form>
    </Modal>
  );
}
