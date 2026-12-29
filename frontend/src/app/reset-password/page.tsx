"use client";

import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState, type FormEvent } from "react";
import { AuthFrame } from "@/components/AuthFrame";
import { Button, ErrorNote, Field, TextInput } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

function ResetPassword() {
  const router = useRouter();
  const token = useSearchParams().get("token") ?? "";
  const [info, setInfo] = useState<{ email: string } | null>(null);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .get<{ email: string }>(`/auth/reset?token=${encodeURIComponent(token)}`)
      .then(setInfo)
      .catch((e: unknown) => setError(errorMessage(e)));
  }, [token]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.post("/auth/reset", { token, password });
      router.replace("/login/");
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  return (
    <AuthFrame tagline="// SET A NEW PASSWORD">
      {info ? (
        <form onSubmit={submit} className="flex flex-col gap-5">
          <Field label="EMAIL">
            <TextInput value={info.email} readOnly />
          </Field>
          <Field label="NEW PASSWORD" hint="At least 10 characters.">
            <TextInput type="password" autoComplete="new-password" required minLength={10} value={password} onChange={(e) => setPassword(e.target.value)} />
          </Field>
          <ErrorNote message={error} />
          <Button type="submit" className="py-[14px] text-[13px] tracking-[2px]">
            SET PASSWORD
          </Button>
        </form>
      ) : (
        <ErrorNote message={error ?? "Checking link..."} />
      )}
    </AuthFrame>
  );
}

export default function Page() {
  return (
    <Suspense>
      <ResetPassword />
    </Suspense>
  );
}
