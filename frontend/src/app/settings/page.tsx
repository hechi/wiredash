"use client";

import { useEffect, useState } from "react";
import { AppShell } from "@/components/AppShell";
import { Button, Card, ErrorNote, Field, Label, PageHeader, TextInput, Toggle } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import type { Settings } from "@/lib/types";

function Row({ title, text, on, label }: { title: string; text: string; on: boolean; label: string }) {
  return (
    <div className="flex items-center gap-3 rounded border border-line bg-bg p-[14px]">
      <div className="flex flex-1 flex-col gap-1">
        <span className="text-[13px] font-semibold">{title}</span>
        <span className="text-[12px] text-muted">{text}</span>
      </div>
      <Toggle on={on} disabled label={label} />
    </div>
  );
}

function Body() {
  const [s, setS] = useState<Settings | null>(null);
  const [hours, setHours] = useState("1");
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api
      .get<Settings>("/settings")
      .then((v) => {
        setS(v);
        setHours(String(v.preauth_expiry_hours));
      })
      .catch((e: unknown) => setError(errorMessage(e)));
  }, []);

  const save = async () => {
    setError(null);
    setSaved(false);
    try {
      await api.put("/settings", { preauth_expiry_hours: Number(hours) });
      setSaved(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <>
      <PageHeader title="SETTINGS" subtitle="Server defaults applied to new networks and clients.">
        <Button onClick={save}>{saved ? "SAVED" : "SAVE CHANGES"}</Button>
      </PageHeader>
      <ErrorNote message={error} />
      {s && (
        <div className="flex gap-4">
          <Card className="flex flex-1 flex-col gap-4 p-6">
            <Label>{"// SERVER"}</Label>
            <Field label="HEADSCALE URL">
              <TextInput value={s.headscale_url} readOnly />
            </Field>
            <Field label="HEADSCALE API KEY">
              <TextInput value={s.api_key_hint} readOnly />
            </Field>
            <Field label="MAGICDNS BASE DOMAIN">
              <TextInput value={s.base_domain} readOnly />
            </Field>
            <Field label="PRE-AUTH KEY EXPIRY (HOURS)">
              <TextInput type="number" min={1} max={168} value={hours} onChange={(e) => setHours(e.target.value)} />
            </Field>
          </Card>
          <Card className="flex flex-1 flex-col gap-4 self-start p-6">
            <Label>{"// ACCESS & POLICY"}</Label>
            <Row title="Open registration" text="Anyone can sign up as member. Off: invite only (default)." on={s.registration_open} label="Open registration" />
            <Row title="Full tunnel default for new networks" text="Locked off. Only an admin can enable it per network." on={s.full_tunnel_default} label="Full tunnel default" />
            <Row title="Single sign-on (OIDC)" text="Prepared, not configured. Email and password are used." on={s.oidc_configured} label="OIDC" />
          </Card>
        </div>
      )}
    </>
  );
}

export default function SettingsPage() {
  return (
    <AppShell crumb="SETTINGS">
      <Body />
    </AppShell>
  );
}
