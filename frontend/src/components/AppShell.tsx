"use client";

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { api, ApiError } from "@/lib/api";
import { UserMenu } from "./UserMenu";
import type { Me } from "@/lib/types";

const MeContext = createContext<Me | null>(null);
const CrumbContext = createContext<(crumb: string) => void>(() => {});
/** Lets a page extend the breadcrumb, e.g. with the name of the network it shows. */
export const useSetCrumb = () => useContext(CrumbContext);
export const useMe = () => {
  const me = useContext(MeContext);
  if (!me) throw new Error("useMe outside AppShell");
  return me;
};

const WORKSPACE = [
  { href: "/dashboard/", label: "Dashboard", icon: "◈" },
  { href: "/clients/", label: "My Clients", icon: "⬡" },
  { href: "/networks/", label: "Networks", icon: "⌘" },
];
const ADMIN = [
  { href: "/exit-nodes/", label: "Exit Nodes", icon: "⏚" },
  { href: "/users/", label: "Users", icon: "☍" },
  { href: "/audit/", label: "Audit Log", icon: "≣" },
  { href: "/settings/", label: "Settings", icon: "⚙" },
];

function NavItem({ href, label, icon, active }: { href: string; label: string; icon: string; active: boolean }) {
  return (
    <Link
      href={href}
      className={`flex h-10 items-center gap-3 rounded px-[14px] text-[13px] tracking-[0.4px] ${
        active
          ? "border border-orange bg-gradient-to-r from-orange/15 to-orange/0 text-[#FFD9C2]"
          : "text-muted hover:text-ink"
      }`}
    >
      <span className={`text-[14px] ${active ? "text-orange" : "text-dim"}`}>{icon}</span>
      {label}
    </Link>
  );
}

function SectionLabel({ children }: { children: ReactNode }) {
  return <div className="font-mono text-[10px] tracking-[1.5px] text-dim">{children}</div>;
}

function Sidebar({ me, versions }: { me: Me; versions: Status | null }) {
  const path = usePathname();
  const isActive = (href: string) => path === href || path === href.slice(0, -1);
  return (
    <aside className="flex w-[248px] shrink-0 flex-col border border-line bg-sidebar px-3 pb-5">
      <div className="flex items-center gap-3 px-3 py-7">
        <span className="h-3 w-3 rotate-45 bg-orange shadow-[0_0_12px_rgba(255,106,31,0.7)]" />
        <span className="font-heading text-[16px] font-semibold leading-5 tracking-[3px]">WIREDASH</span>
      </div>
      <div className="flex flex-col gap-1">
        <SectionLabel>{"// WORKSPACE"}</SectionLabel>
        {WORKSPACE.map((i) => (
          <NavItem key={i.href} {...i} active={isActive(i.href)} />
        ))}
      </div>
      {me.role === "admin" && (
        <div className="mt-5 flex flex-col gap-1">
          <SectionLabel>{"// ADMIN"}</SectionLabel>
          {ADMIN.map((i) => (
            <NavItem key={i.href} {...i} active={isActive(i.href)} />
          ))}
        </div>
      )}
      <div className="flex-1" />
      <UserMenu me={me} />
      <div className="flex flex-col gap-[2px] px-3 pt-3 font-mono text-[10px] tracking-[1px] text-dim">
        <span>WIREDASH {versions?.wiredash_version ? `v${versions.wiredash_version}` : ""}</span>
        <span>HEADSCALE {versions?.headscale_version ?? "unknown"}</span>
      </div>
    </aside>
  );
}

interface Status {
  headscale: boolean;
  exit_nodes_up: number;
  exit_nodes_total: number;
  wiredash_version?: string;
  headscale_version?: string | null;
}

export function statusText(s: Status | null): { text: string; ok: boolean } {
  if (!s) return { text: "", ok: true };
  if (!s.headscale) return { text: "HEADSCALE OFFLINE", ok: false };
  return { text: `HEADSCALE ONLINE · ${s.exit_nodes_up} OF ${s.exit_nodes_total} EXIT NODES UP`, ok: true };
}

export function AppShell({ crumb, children }: { crumb: string; children: ReactNode }) {
  const router = useRouter();
  const [me, setMe] = useState<Me | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [crumbOverride, setCrumb] = useState<string | null>(null);

  useEffect(() => {
    api
      .get<Me>("/me")
      .then(setMe)
      .catch((e: unknown) => {
        if (e instanceof ApiError && e.status === 401) router.replace("/login/");
      });
    api.get<Status>("/status").then(setStatus).catch(() => setStatus(null));
  }, [router]);

  const st = statusText(status);
  if (!me) return <div className="min-h-screen bg-bg" />;
  return (
    <MeContext.Provider value={me}>
      <CrumbContext.Provider value={setCrumb}>
      <div className="flex min-h-screen">
        <Sidebar me={me} versions={status} />
        <main className="flex min-w-0 flex-1 flex-col">
          <header className="flex h-16 items-center border-b border-line px-8 font-mono text-[11px] tracking-[1px]">
            <div className="flex-1 text-dim">
              WIREDASH / <span className="text-ink">{crumbOverride ?? crumb}</span>
            </div>
            {st.text && (
              <div className="flex items-center gap-2 text-muted">
                <span
                  className={`h-2 w-2 rounded-full ${st.ok ? "bg-green shadow-[0_0_8px_#3DFFB0]" : "bg-red shadow-[0_0_8px_#FF3B4E]"}`}
                />
                {st.text}
              </div>
            )}
          </header>
          <div className="flex flex-col gap-6 p-8">{children}</div>
        </main>
      </div>
      </CrumbContext.Provider>
    </MeContext.Provider>
  );
}
