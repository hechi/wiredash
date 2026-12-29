"use client";

import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode } from "react";
import type { ClientStatus } from "@/lib/types";

type Variant = "primary" | "ghost" | "cyan" | "danger";

const buttonStyles: Record<Variant, string> = {
  primary: "bg-orange text-bg shadow-orange hover:brightness-110",
  ghost: "border border-line text-muted hover:text-ink",
  cyan: "border border-cyan text-cyan hover:bg-cyan/10",
  danger: "border border-red text-red hover:bg-red/10",
};

export function Button({
  variant = "primary",
  className = "",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  return (
    <button
      {...props}
      className={`rounded px-5 py-3 font-heading text-[12px] font-semibold tracking-[1.5px] transition disabled:cursor-not-allowed disabled:opacity-50 ${buttonStyles[variant]} ${className}`}
    />
  );
}

export function PageHeader({ title, subtitle, children }: { title: string; subtitle?: string; children?: ReactNode }) {
  return (
    <div className="flex items-center gap-3">
      <div className="flex flex-1 flex-col gap-1">
        <h1 className="font-heading text-[24px] font-semibold tracking-[2px]">{title}</h1>
        {subtitle && <p className="text-[13px] text-muted">{subtitle}</p>}
      </div>
      {children}
    </div>
  );
}

export function Label({ children }: { children: ReactNode }) {
  return <div className="font-mono text-[10px] tracking-[1.5px] text-dim">{children}</div>;
}

export function Card({ children, className = "" }: { children: ReactNode; className?: string }) {
  return <div className={`rounded-md border border-line bg-panel ${className}`}>{children}</div>;
}

type ChipTone = "cyan" | "amber" | "red" | "orange" | "green";
const chipStyles: Record<ChipTone, string> = {
  cyan: "border-cyan bg-cyan/10 text-cyan",
  amber: "border-amber bg-amber/10 text-amber",
  red: "border-red bg-red/10 text-red",
  orange: "border-orange bg-orange/10 text-orange",
  green: "border-green bg-green/10 text-green",
};

export function Chip({ tone, children }: { tone: ChipTone; children: ReactNode }) {
  return (
    <span className={`inline-block rounded-[3px] border px-2 py-1 font-mono text-[10px] tracking-[1.5px] ${chipStyles[tone]}`}>
      {children}
    </span>
  );
}

export function FilterChip({ active, onClick, children }: { active: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      onClick={onClick}
      className={`rounded border px-3 py-[9px] font-mono text-[11px] tracking-[1px] ${
        active ? "border-cyan bg-cyan/10 text-cyan" : "border-line text-muted hover:text-ink"
      }`}
    >
      {children}
    </button>
  );
}

const statusStyle: Record<ClientStatus, { color: string; text: string }> = {
  online: { color: "text-green", text: "ONLINE" },
  idle: { color: "text-amber", text: "IDLE" },
  offline: { color: "text-dim", text: "OFFLINE" },
  pending: { color: "text-amber", text: "PENDING" },
};

export function StatusText({ status }: { status: ClientStatus }) {
  const s = statusStyle[status];
  return <span className={`font-mono text-[11px] tracking-[1px] ${s.color}`}>● {s.text}</span>;
}

export function Toggle({
  on,
  disabled,
  onChange,
  label,
}: {
  on: boolean;
  disabled?: boolean;
  onChange?: (value: boolean) => void;
  label: string;
}) {
  return (
    <button
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange?.(!on)}
      className={`flex h-[22px] w-10 shrink-0 items-center rounded-xl border p-[3px] transition disabled:cursor-not-allowed disabled:opacity-50 ${
        on ? "justify-end border-cyan bg-cyan" : "justify-start border-line bg-rowline"
      }`}
    >
      <span className={`h-4 w-4 rounded-full ${on ? "bg-bg" : "bg-dim"}`} />
    </button>
  );
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <label className="flex flex-col gap-2">
      <Label>{label}</Label>
      {children}
      {hint && <span className="text-[12px] text-dim">{hint}</span>}
    </label>
  );
}

export function TextInput({ className = "", ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <input
      {...props}
      className={`rounded border border-line bg-bg px-[14px] py-3 font-mono text-[13px] text-ink outline-none placeholder:text-dim focus:border-cyan ${className}`}
    />
  );
}

export function Select({ className = "", ...props }: React.SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <div className="relative">
      <select
        {...props}
        className={`w-full appearance-none rounded border border-line bg-bg px-[14px] py-3 pr-9 font-mono text-[13px] text-ink outline-none focus:border-cyan ${className}`}
      />
      <span className="pointer-events-none absolute right-[14px] top-1/2 -translate-y-1/2 font-mono text-[13px] text-muted">▾</span>
    </div>
  );
}

export function Modal({
  title,
  subtitle,
  tone = "cyan",
  width = 560,
  top = 200,
  eyebrow,
  children,
  badge,
}: {
  title: string;
  subtitle?: string;
  tone?: "cyan" | "green";
  width?: number;
  top?: number;
  eyebrow?: ReactNode;
  children: ReactNode;
  badge?: ReactNode;
}) {
  const glow = tone === "green" ? "border-green shadow-greenGlow" : "border-cyan shadow-cyanGlow";
  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center overflow-auto bg-black/70 p-8">
      <div role="dialog" aria-label={title} style={{ width, marginTop: top - 32 }} className={`flex flex-col gap-5 rounded-lg border bg-panel p-7 ${glow}`}>
        <div className="flex items-start">
          <div className="flex flex-1 flex-col gap-1">
            {eyebrow}
            <h2 className="font-heading text-[18px] font-semibold tracking-[2px]">{title}</h2>
            {subtitle && <p className="text-[13px] text-muted">{subtitle}</p>}
          </div>
          {badge}
        </div>
        {children}
      </div>
    </div>
  );
}

export function ErrorNote({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <div role="alert" className="rounded border border-red bg-red/10 px-3 py-2 font-mono text-[12px] text-red">
      {message}
    </div>
  );
}

export function AdminBadge({ children = "ADMIN" }: { children?: ReactNode }) {
  return <Chip tone="orange">{children}</Chip>;
}

export function Table({ children }: { children: ReactNode }) {
  return <div className="overflow-hidden rounded-md border border-line bg-panel">{children}</div>;
}

export function THead({ cols }: { cols: { label: string; w?: number }[] }) {
  return (
    <div className="flex bg-thead px-5 py-[14px]">
      {cols.map((c) => (
        <div key={c.label} style={c.w ? { width: c.w } : { flex: 1 }} className="font-mono text-[10px] tracking-[1.5px] text-dim">
          {c.label}
        </div>
      ))}
    </div>
  );
}

export function TRow({ children }: { children: ReactNode }) {
  return <div className="flex items-center border-t border-rowline px-5 py-4 first:border-t-0">{children}</div>;
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="border-t border-rowline px-5 py-8 text-center font-mono text-[12px] text-dim">{children}</div>;
}
