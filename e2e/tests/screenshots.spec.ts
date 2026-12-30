import { expect, request, test, type APIRequestContext, type Page } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { ADMIN_EMAIL, ADMIN_PASSWORD, SHOTS_DIR, STATE_FILE, type SeedState } from "./env";

/**
 * Drives the real UI against the running stack and writes one PNG per designed screen.
 * File names start with the screen number from AGENTS.md (01 = Login, ... 21 = Set new password).
 */
test.describe.configure({ mode: "serial" });

let state: SeedState;
let admin: APIRequestContext;
let hqId: number;
let resetLink = "";

async function shot(page: Page, name: string, fullPage = false) {
  await page.waitForLoadState("networkidle");
  // Let fonts and the glow transitions settle so the image is stable.
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  fs.mkdirSync(SHOTS_DIR, { recursive: true });
  await page.screenshot({ path: path.join(SHOTS_DIR, `${name}.png`), fullPage });
}

async function poll<T>(what: string, fn: () => Promise<T | null>, timeoutMs = 120_000): Promise<T> {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    const v = await fn();
    if (v) return v;
    await new Promise((r) => setTimeout(r, 2000));
  }
  throw new Error(`timed out waiting for ${what}`);
}

async function json<T>(res: Awaited<ReturnType<APIRequestContext["get"]>>): Promise<T> {
  expect(res.ok(), `${res.url()}: ${res.status()} ${await res.text()}`).toBeTruthy();
  return (await res.json()) as T;
}

test.beforeAll(async ({ baseURL }) => {
  state = JSON.parse(fs.readFileSync(STATE_FILE, "utf8")) as SeedState;
  admin = await request.newContext({ baseURL });
  await json(await admin.post("/api/auth/login", { data: { email: ADMIN_EMAIL, password: ADMIN_PASSWORD } }));

  // Wait until every Tailscale container has joined (only the two unused keys stay pending).
  await poll("devices to join", async () => {
    const clients = await json<{ status: string }[]>(await admin.get("/api/clients?all=true"));
    const joined = clients.filter((c) => c.status !== "pending").length;
    return joined >= state.joined.length - 1 ? true : null; // the exit node is not a client
  });

  // Approve the exit node, then let wallace-hq use it as a full tunnel.
  const exit = await poll("exit node to advertise", async () => {
    const nodes = await json<{ id: string; name: string; status: string }[]>(await admin.get("/api/exit-nodes"));
    return nodes.find((n) => n.name === state.exitNodeName && n.status !== "waiting") ?? null;
  });
  await json(await admin.post(`/api/exit-nodes/${exit.id}/approve`));

  const networks = await json<{ id: number; name: string }[]>(await admin.get("/api/networks"));
  hqId = networks.find((n) => n.name === "wallace-hq")!.id;
  await json(await admin.patch(`/api/networks/${hqId}`, { data: { exit_node: exit.id, full_tunnel: true } }));

  // Approve the subnet route once the router advertises it.
  const subnetId = await poll("subnet route to be advertised", async () => {
    const d = await json<{ subnets: { id: number; route: string }[] }>(await admin.get(`/api/networks/${hqId}`));
    return d.subnets.find((s) => s.route === "waiting")?.id ?? null;
  });
  await json(await admin.post(`/api/networks/${hqId}/subnets/${subnetId}/approve`));
  await poll("subnet route to be approved", async () => {
    const d = await json<{ subnets: { route: string }[] }>(await admin.get(`/api/networks/${hqId}`));
    return d.subnets.every((s) => s.route === "approved") ? true : null;
  });
});

test("01 login", async ({ page }) => {
  await page.goto("/login/");
  await expect(page.getByRole("button", { name: "SIGN IN" })).toBeVisible();
  await shot(page, "01-login");
});

test("02 accept invite", async ({ page }) => {
  await page.goto(`/accept-invite/?token=${state.pendingInviteToken}`);
  await expect(page.getByRole("button", { name: "CREATE ACCOUNT" })).toBeVisible();
  await shot(page, "02-accept-invite");
});

test("pages and dialogs as admin", async ({ page }) => {
  // Real sign in through the form.
  await page.goto("/login/");
  await page.getByLabel("EMAIL").fill(ADMIN_EMAIL);
  await page.getByLabel("PASSWORD").fill(ADMIN_PASSWORD);
  await page.getByRole("button", { name: "SIGN IN" }).click();
  await expect(page.getByRole("heading", { name: "OVERVIEW" })).toBeVisible();
  await expect(page.getByText("wallace-hq").first()).toBeVisible();
  await shot(page, "03-dashboard");

  await page.goto("/clients/");
  await expect(page.getByRole("heading", { name: "MY CLIENTS" })).toBeVisible();
  await expect(page.getByText("office-gateway")).toBeVisible();
  await shot(page, "04-my-clients");

  await page.goto("/networks/");
  await expect(page.getByRole("heading", { name: "NETWORKS", exact: true })).toBeVisible();
  await expect(page.getByText("field-ops").first()).toBeVisible();
  await shot(page, "05-networks");

  await page.goto(`/networks/detail/?id=${hqId}`);
  await expect(page.getByRole("heading", { name: "WALLACE-HQ" })).toBeVisible();
  await expect(page.getByText("192.168.10.0/24").first()).toBeVisible();
  await expect(page.getByText("holden-laptop").first()).toBeVisible();
  await shot(page, "06-network-detail", true);

  await page.goto("/exit-nodes/");
  await expect(page.getByText("exit-berlin").first()).toBeVisible();
  await shot(page, "07-exit-nodes");

  await page.goto("/users/");
  await expect(page.getByText("naomi@example.com")).toBeVisible();
  await shot(page, "08-users");

  await page.goto("/audit/");
  await expect(page.getByRole("heading", { name: "AUDIT LOG" })).toBeVisible();
  await shot(page, "09-audit-log");

  await page.goto("/settings/");
  await expect(page.getByRole("heading", { name: "SETTINGS" })).toBeVisible();
  await shot(page, "10-settings");

  // 11 + 12: new client dialog, then the one-time command.
  await page.goto("/clients/");
  await page.getByRole("button", { name: "+ NEW CLIENT" }).click();
  await page.getByPlaceholder("holden-phone").fill("amos-workstation");
  await shot(page, "11-new-client");
  await page.getByRole("button", { name: "CREATE CLIENT" }).click();
  await expect(page.getByText("tailscale up").first()).toBeVisible();
  await shot(page, "12-client-created");
  await page.getByRole("button", { name: "DONE" }).click();

  // 20: client detail.
  await page.getByRole("button", { name: "office-gateway" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await shot(page, "20-client-detail");

  // 13: new network dialog (not submitted).
  await page.goto("/networks/");
  await page.getByRole("button", { name: "+ NEW NETWORK" }).click();
  await page.getByPlaceholder("wallace-hq").fill("lab-network");
  await shot(page, "13-new-network");

  // 14: add subnet dialog (not submitted).
  await page.goto(`/networks/detail/?id=${hqId}`);
  await page.getByRole("button", { name: "+ ADD SUBNET" }).click();
  await page.getByPlaceholder("192.168.10.0/24").fill("192.168.20.0/24");
  await shot(page, "14-add-subnet");

  // 15: register exit node dialog.
  await page.goto("/exit-nodes/");
  await page.getByRole("button", { name: "+ REGISTER EXIT NODE" }).click();
  await expect(page.getByText("--advertise-exit-node").first()).toBeVisible();
  await shot(page, "15-register-exit-node");

  // 16: invite user dialog (not submitted).
  await page.goto("/users/");
  await page.getByRole("button", { name: "+ INVITE USER" }).click();
  await page.getByLabel("EMAIL").fill("bobbie@example.com");
  await page.getByLabel("NAME (OPTIONAL)").fill("Bobbie Draper");
  await shot(page, "16-invite-user");

  // 19: password reset link for Jim Holden.
  await page.goto("/users/");
  page.once("dialog", (d) => void d.accept());
  await page.locator("div.border-t").filter({ hasText: "holden@example.com" }).getByRole("button", { name: "RESET PW" }).click();
  await expect(page.getByText("/reset-password/?token=")).toBeVisible();
  resetLink = (await page.locator("pre").first().innerText()).trim();
  await shot(page, "19-password-reset-link");
  await page.getByRole("button", { name: "DONE" }).click();

  // 17 + 18: user menu, then change password dialog.
  await page.goto("/dashboard/");
  await page.locator('button[aria-haspopup="menu"]').click();
  await expect(page.getByRole("menu", { name: "User menu" })).toBeVisible();
  await shot(page, "17-user-menu");
  await page.getByRole("menuitem", { name: "Change password" }).click();
  await shot(page, "18-change-password");
});

test("21 set new password", async ({ page }) => {
  expect(resetLink).toContain("/reset-password/?token=");
  await page.goto(resetLink);
  await expect(page.getByRole("button", { name: "SET PASSWORD" })).toBeVisible();
  await shot(page, "21-set-new-password");
});
