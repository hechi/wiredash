"use client";

import { useState } from "react";
import { Button } from "./ui";

export function CopyButton({ text, label, variant = "cyan" }: { text: string; label: string; variant?: "primary" | "cyan" }) {
  const [done, setDone] = useState(false);
  return (
    <Button
      variant={variant}
      onClick={async () => {
        await navigator.clipboard.writeText(text);
        setDone(true);
        setTimeout(() => setDone(false), 1500);
      }}
    >
      {done ? "COPIED" : label}
    </Button>
  );
}

export function CommandBlock({ text }: { text: string }) {
  return (
    <pre className="overflow-x-auto whitespace-pre-wrap break-all font-mono text-[12px] leading-5 text-muted">{text}</pre>
  );
}
