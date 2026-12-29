"use client";

import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { Me } from "@/lib/types";
import { ChangePasswordModal } from "./ChangePasswordModal";

/** The user card at the bottom of the sidebar. Opens a menu with the sign-out action. */
export function UserMenu({ me }: { me: Me }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [changing, setChanging] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const firstItem = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    firstItem.current?.focus();
    const onDown = (e: MouseEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
        trigger.current?.focus();
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const signOut = async () => {
    await api.post("/auth/logout");
    router.replace("/login/");
  };

  return (
    <div ref={root} className="relative">
      {changing && <ChangePasswordModal onClose={() => setChanging(false)} />}
      {open && (
        <div
          role="menu"
          aria-label="User menu"
          className="absolute bottom-[calc(100%+8px)] left-0 right-0 z-40 flex flex-col gap-1 rounded-md border border-cyan bg-panel2 p-[6px] shadow-[0_8px_24px_rgba(0,0,0,0.6)]"
        >
          <div className="flex flex-col gap-1 px-[10px] pb-[10px] pt-2">
            <span className="font-mono text-[10px] tracking-[1.5px] text-dim">SIGNED IN AS</span>
            <span className="break-all font-mono text-[12px] text-ink">{me.email}</span>
          </div>
          <div className="h-px bg-line" />
          <button
            ref={firstItem}
            role="menuitem"
            onClick={() => {
              setOpen(false);
              setChanging(true);
            }}
            className="flex h-9 items-center gap-[10px] rounded px-[10px] text-left text-[13px] font-semibold text-ink outline-none hover:bg-line focus-visible:ring-1 focus-visible:ring-cyan"
          >
            <span className="text-[14px] text-muted">⚿</span>
            Change password
          </button>
          <button
            role="menuitem"
            onClick={signOut}
            className="flex h-9 items-center gap-[10px] rounded bg-red/10 px-[10px] text-left text-[13px] font-semibold text-red outline-none hover:bg-red/20 focus-visible:ring-1 focus-visible:ring-red"
          >
            <span className="text-[14px]">⏻</span>
            Sign out
          </button>
        </div>
      )}
      <button
        ref={trigger}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center gap-[10px] rounded-md border border-line bg-panel2 p-3 text-left outline-none hover:border-dim focus-visible:border-cyan"
      >
        <span className="h-8 w-8 shrink-0 rounded-full bg-gradient-to-br from-magenta to-orange" />
        <span className="flex flex-1 flex-col gap-[2px]">
          <span className="text-[13px] font-semibold">{me.name}</span>
          <span className="font-mono text-[10px] tracking-[1.5px] text-orange">{me.role.toUpperCase()}</span>
        </span>
        <span aria-hidden className="font-body text-[12px] leading-none text-dim">
          ▲
        </span>
      </button>
    </div>
  );
}
