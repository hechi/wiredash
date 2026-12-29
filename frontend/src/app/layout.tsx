import type { Metadata } from "next";
import { Inter, Montserrat, PT_Mono } from "next/font/google";
import "./globals.css";

const inter = Inter({ subsets: ["latin"], weight: ["400", "600", "700"], variable: "--font-inter" });
const montserrat = Montserrat({ subsets: ["latin"], weight: ["600"], variable: "--font-montserrat" });
const ptMono = PT_Mono({ subsets: ["latin"], weight: "400", variable: "--font-ptmono" });

export const metadata: Metadata = { title: "WireDash", description: "Manage private networks on Headscale" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${inter.variable} ${montserrat.variable} ${ptMono.variable}`}>
      <body className="min-h-screen bg-bg font-body text-ink antialiased">{children}</body>
    </html>
  );
}
