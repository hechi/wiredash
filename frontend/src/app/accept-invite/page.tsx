"use client";

import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import { AuthFrame } from "@/components/AuthFrame";
import { Button, ErrorNote, Field, TextInput } from "@/components/ui";

function AcceptInvite() {
  const router = useRouter();
  const token = useSearchParams().get("token") ?? "";
  const [info, setInfo] = useState<{ email: string; name: string } | null>(null);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .get<{ email: string; name: string }>(`/auth/invite?token=${encodeURIComponent(token)}`)
      .then(setInfo)
      .catch((e: unknown) => setError(errorMessage(e)));
  }, [token]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.post("/auth/accept-invite", { token, password });
      router.replace("/login/");
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  return (
    <AuthFrame tagline="// YOU HAVE BEEN INVITED">
      {info ? (
        <form onSubmit={submit} className="flex flex-col gap-5">
          <Field label="EMAIL">
            <TextInput value={info.email} readOnly />
          </Field>
          <Field label="CHOOSE A PASSWORD" hint="At least 10 characters.">
            <TextInput
              type="password"
              autoComplete="new-password"
              required
              minLength={10}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </Field>
          <ErrorNote message={error} />
          <Button type="submit" className="py-[14px] text-[13px] tracking-[2px]">
            CREATE ACCOUNT
          </Button>
        </form>
      ) : (
        <ErrorNote message={error ?? "Checking invite..."} />
      )}
    </AuthFrame>
  );
}

export default function Page() {
  return (
    <Suspense>
      <AcceptInvite />
    </Suspense>
  );
}
