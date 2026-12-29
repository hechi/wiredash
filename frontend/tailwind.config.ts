import type { Config } from "tailwindcss";

// Tokens come from the Figcraft design (figcraft/wiredash/wiredash.figcraft).
const config: Config = {
  content: ["./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: "#05060B",
        sidebar: "#080A12",
        panel: "#0B0E17",
        panel2: "#10131F",
        thead: "#0E111C",
        line: "#1C2133",
        rowline: "#151A2A",
        ink: "#E6E9F5",
        muted: "#8D94B0",
        dim: "#5A6180",
        orange: "#FF6A1F",
        cyan: "#22E4FF",
        magenta: "#FF2E88",
        green: "#3DFFB0",
        red: "#FF3B4E",
        amber: "#FFC145",
      },
      fontFamily: {
        heading: ["var(--font-montserrat)", "sans-serif"],
        body: ["var(--font-inter)", "sans-serif"],
        mono: ["var(--font-ptmono)", "monospace"],
      },
      boxShadow: {
        orange: "0 0 16px rgba(255,106,31,0.4)",
        cyanGlow: "0 0 40px rgba(34,228,255,0.2)",
        greenGlow: "0 0 40px rgba(61,255,176,0.2)",
      },
    },
  },
  plugins: [],
};

export default config;
