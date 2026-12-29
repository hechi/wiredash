"use client";

import { useCallback, useEffect, useState, type FormEvent } from "react";
import { AppShell, useMe } from "@/components/AppShell";
import { LinkModal } from "@/components/LinkModal";
import { Button, Card, Chip, ErrorNote, Field, Modal, PageHeader, Select, Table, TextInput, THead, TRow } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { timeAgo, timeLeft } from "@/lib/format";
import type { Role, UserRow } from "@/lib/types";

const COLS = [
  { label: "USER", w: 200 },
  { label: "EMAIL", w: 240 },
  { label: "ROLE", w: 120 },
  { label: "CLIENTS", w: 100 },
  { label: "LAST LOGIN", w: 170 },
  { label: "" },
];

function InviteModal({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [role, setRole] = useState<Role>("member");
  const [error, setError] = useState<string | null>(null);
  const [link, setLink] = useState<string | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const res = await api.post<{ invite_token: string }>("/users/invite", { email, name, role });
      setLink(`${window.location.origin}/accept-invite/?token=${res.invite_token}`);
      onDone();
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  if (link) {
    return (
      <LinkModal
        eyebrow="INVITE CREATED"
        title={`INVITE FOR ${email.toUpperCase()}`}
        note="Send this link to the user. It works once and expires in 7 days."
        link={link}
        onClose={onClose}
      />
    );
  }
  return (
    <Modal title="INVITE USER" subtitle="The user sets a password through the invite link.">
      <form onSubmit={submit} className="flex flex-col gap-5">
        <Field label="EMAIL">
          <TextInput type="email" required autoFocus value={email} onChange={(e) => setEmail(e.target.value)} />
        </Field>
        <Field label="NAME (OPTIONAL)">
          <TextInput value={name} onChange={(e) => setName(e.target.value)} />
        </Field>
        <Field label="ROLE">
          <Select value={role} onChange={(e) => setRole(e.target.value as Role)}>
            <option value="member">member</option>
            <option value="admin">admin</option>
          </Select>
        </Field>
        <ErrorNote message={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            CANCEL
          </Button>
          <Button type="submit">CREATE INVITE</Button>
        </div>
      </form>
    </Modal>
  );
}

function Body() {
  const me = useMe();
  const [users, setUsers] = useState<UserRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [inviting, setInviting] = useState(false);
  const [shown, setShown] = useState<{ eyebrow: string; title: string; note: string; link: string } | null>(null);
  const load = useCallback(() => {
    api.get<UserRow[]>("/users").then(setUsers).catch((e: unknown) => setError(errorMessage(e)));
  }, []);
  useEffect(load, [load]);

  const act = async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
      load();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const resend = (u: UserRow) =>
    act(async () => {
      const r = await api.post<{ invite_token: string }>(`/users/${u.id}/resend-invite`);
      setShown({
        eyebrow: "NEW INVITE LINK",
        title: `INVITE FOR ${u.email.toUpperCase()}`,
        note: "The old link no longer works. This one works once and expires in 7 days.",
        link: `${window.location.origin}/accept-invite/?token=${r.invite_token}`,
      });
    });
  const reset = (u: UserRow) => {
    if (!window.confirm(`Reset the password of ${u.name}? They are signed out everywhere.`)) return;
    void act(async () => {
      const r = await api.post<{ reset_token: string }>(`/users/${u.id}/reset-password`);
      setShown({
        eyebrow: "RESET LINK CREATED",
        title: `RESET PASSWORD FOR ${u.name.toUpperCase()}`,
        note: "Send this link to the user. It works once and expires in 24 hours. Their current sessions are signed out.",
        link: `${window.location.origin}/reset-password/?token=${r.reset_token}`,
      });
    });
  };

  return (
    <>
      <PageHeader title="USERS" subtitle="Admins manage networks, exit nodes and users. Members create their own clients.">
        <Button onClick={() => setInviting(true)}>+ INVITE USER</Button>
      </PageHeader>
      <ErrorNote message={error} />
      <Table>
        <THead cols={COLS} />
        {users?.map((u) => (
          <TRow key={u.id}>
            <div style={{ width: 200 }} className="text-[13px] font-semibold">
              {u.name}
            </div>
            <div style={{ width: 240 }} className="font-mono text-[12px] text-muted">
              {u.email}
            </div>
            <div style={{ width: 120 }}>
              <Chip tone={u.role === "admin" ? "orange" : "cyan"}>{u.role.toUpperCase()}</Chip>
            </div>
            <div style={{ width: 100 }} className="font-mono text-[12px] text-muted">
              {u.clients}
            </div>
            <div style={{ width: 170 }} className="font-mono text-[12px] text-muted">
              {u.pending_invite ? (
                <span className={timeLeft(u.invite_expires_at) === "expired" ? "text-red" : "text-amber"}>
                  {timeLeft(u.invite_expires_at) === "expired" ? "invite expired" : `invited · ${timeLeft(u.invite_expires_at)}`}
                </span>
              ) : (
                timeAgo(u.last_login)
              )}
            </div>
            <div className="flex flex-1 gap-6 font-mono text-[11px] tracking-[1px]">
              {u.id !== me.id && u.pending_invite && (
                <>
                  <button className="text-cyan hover:underline" onClick={() => resend(u)}>
                    RESEND
                  </button>
                  <button
                    className="text-red hover:underline"
                    onClick={() => {
                      if (window.confirm(`Revoke the invite for ${u.email}?`)) void act(() => api.del(`/users/${u.id}`));
                    }}
                  >
                    REVOKE
                  </button>
                </>
              )}
              {u.id !== me.id && !u.pending_invite && (
                <>
                  <button className="text-amber hover:underline" onClick={() => reset(u)}>
                    RESET PW
                  </button>
                  <button
                    className="text-cyan hover:underline"
                    onClick={() => act(() => api.patch(`/users/${u.id}`, { role: u.role === "admin" ? "member" : "admin" }))}
                  >
                    {u.role === "admin" ? "MAKE MEMBER" : "MAKE ADMIN"}
                  </button>
                  <button
                    className="text-red hover:underline"
                    onClick={() => {
                      if (window.confirm(`Delete ${u.name}? Their clients are removed.`)) void act(() => api.del(`/users/${u.id}`));
                    }}
                  >
                    DELETE
                  </button>
                </>
              )}
            </div>
          </TRow>
        ))}
      </Table>
      <Card className="flex gap-6 p-6">
        <div className="flex flex-1 flex-col gap-[10px]">
          <span className="font-mono text-[10px] tracking-[1.5px] text-orange">{"// ADMIN CAN"}</span>
          <ul className="space-y-[2px] text-[13px] leading-[22px] text-muted">
            <li>• Create networks and approve exit nodes</li>
            <li>• Allow full tunnel per network</li>
            <li>• Manage users, settings, audit log</li>
            <li>• Manage every client</li>
          </ul>
        </div>
        <div className="flex flex-1 flex-col gap-[10px]">
          <span className="font-mono text-[10px] tracking-[1.5px] text-cyan">{"// MEMBER CAN"}</span>
          <ul className="space-y-[2px] text-[13px] leading-[22px] text-muted">
            <li>• Create unlimited clients in assigned networks</li>
            <li>• View and revoke own clients</li>
            <li>• Never route full tunnel</li>
            <li>• Cannot create networks</li>
          </ul>
        </div>
      </Card>
      {inviting && <InviteModal onClose={() => setInviting(false)} onDone={load} />}
      {shown && <LinkModal {...shown} onClose={() => setShown(null)} />}
    </>
  );
}

export default function UsersPage() {
  return (
    <AppShell crumb="USERS">
      <Body />
    </AppShell>
  );
}
