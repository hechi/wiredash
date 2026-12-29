"use client";

import { useState, type FormEvent } from "react";
import { api, errorMessage } from "@/lib/api";
import { Button, ErrorNote, Field, Modal, TextInput } from "./ui";

export function ChangePasswordModal({ onClose }: { onClose: () => void }) {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [repeat, setRepeat] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    if (next !== repeat) {
      setError("The new passwords do not match");
      return;
    }
    try {
      await api.post("/me/password", { current, new: next });
      setDone(true);
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  if (done) {
    return (
      <Modal title="PASSWORD CHANGED" subtitle="Your other sessions were signed out." tone="green">
        <div className="flex justify-end">
          <Button onClick={onClose}>DONE</Button>
        </div>
      </Modal>
    );
  }
  return (
    <Modal title="CHANGE PASSWORD" subtitle="Other sessions are signed out after the change.">
      <form onSubmit={submit} className="flex flex-col gap-5">
        <Field label="CURRENT PASSWORD">
          <TextInput type="password" autoComplete="current-password" autoFocus required value={current} onChange={(e) => setCurrent(e.target.value)} />
        </Field>
        <Field label="NEW PASSWORD" hint="At least 10 characters.">
          <TextInput type="password" autoComplete="new-password" required minLength={10} value={next} onChange={(e) => setNext(e.target.value)} />
        </Field>
        <Field label="REPEAT NEW PASSWORD">
          <TextInput type="password" autoComplete="new-password" required value={repeat} onChange={(e) => setRepeat(e.target.value)} />
        </Field>
        <ErrorNote message={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            CANCEL
          </Button>
          <Button type="submit">CHANGE PASSWORD</Button>
        </div>
      </form>
    </Modal>
  );
}
