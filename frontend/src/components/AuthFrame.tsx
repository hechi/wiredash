import type { ReactNode } from "react";
export function AuthFrame({ children, tagline }: { children: ReactNode; tagline: string }) {
  return (
    <div className="relative flex min-h-screen items-center justify-center overflow-hidden bg-bg">
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-magenta/35 to-transparent" />
      <div className="pointer-events-none absolute left-[100px] top-[-100px] h-[500px] w-[700px] rounded-full bg-[radial-gradient(closest-side,rgba(34,228,255,0.2),transparent)]" />
      <div className="relative flex w-[428px] flex-col gap-5 rounded-lg border border-line bg-panel p-8 shadow-[0_0_40px_rgba(34,228,255,0.13)]">
        <div className="flex items-center justify-center gap-[14px]">
          <span className="h-[14px] w-[14px] rotate-45 bg-orange shadow-[0_0_14px_rgba(255,106,31,0.7)]" />
          <span className="font-heading text-[20px] font-semibold tracking-[4px]">WIREDASH</span>
        </div>
        <p className="text-center font-mono text-[11px] tracking-[1.5px] text-muted">{tagline}</p>
        {children}
      </div>
    </div>
  );
}

