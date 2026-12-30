import path from "node:path";

export const ADMIN_EMAIL = process.env.WIREDASH_ADMIN_EMAIL ?? "admin@example.com";
export const ADMIN_PASSWORD = process.env.WIREDASH_ADMIN_PASSWORD ?? "e2e-admin-password-1";
export const MEMBER_PASSWORD = "e2e-member-password-1";

export const TMP_DIR = path.resolve(__dirname, "../.tmp");
export const STATE_FILE = path.join(TMP_DIR, "state.json");
export const DEVICES_FILE = path.join(TMP_DIR, "devices.tsv");
export const SHOTS_DIR = process.env.E2E_SHOTS_DIR ?? path.resolve(__dirname, "../../reference");

export interface SeedState {
  /** Invite token of a user who has not accepted yet (screen 02). */
  pendingInviteToken: string;
  /** Names of the clients that join with a real Tailscale container. */
  joined: string[];
  exitNodeName: string;
}
