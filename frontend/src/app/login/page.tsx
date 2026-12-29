"use client";

import { useRouter } from "next/navigation";
import { useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import { AuthFrame } from "@/components/AuthFrame";
import { Button, ErrorNote, Field, TextInput } from "@/components/ui";

export default function LoginPage() {
  const router = useRouter();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.post("/auth/login", { email, password });
      router.replace("/dashboard/");
    } catch (err) {
      setError(errorMessage(err) === "authentication required" ? "Wrong email or password" : errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <AuthFrame tagline="// AUTHENTICATE TO ENTER THE GRID">
      <form onSubmit={submit} className="flex flex-col gap-5">
        <Field label="EMAIL">
          <TextInput type="email" autoComplete="username" required value={email} onChange={(e) => setEmail(e.target.value)} />
        </Field>
        <Field label="PASSWORD">
          <TextInput
            type="password"
            autoComplete="current-password"
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </Field>
        <ErrorNote message={error} />
        <Button type="submit" disabled={busy} className="py-[14px] text-[13px] tracking-[2px] shadow-[0_0_20px_rgba(255,106,31,0.5)]">
          SIGN IN
        </Button>
      </form>
    </AuthFrame>
  );
}
