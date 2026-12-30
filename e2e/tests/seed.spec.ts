import { expect, request, test, type APIRequestContext } from "@playwright/test";
import fs from "node:fs";
import { ADMIN_EMAIL, ADMIN_PASSWORD, DEVICES_FILE, MEMBER_PASSWORD, STATE_FILE, TMP_DIR, type SeedState } from "./env";

async function post<T>(ctx: APIRequestContext, path: string, data: unknown = {}): Promise<T> {
  const res = await ctx.post(`/api${path}`, { data });
  expect(res.ok(), `POST ${path}: ${res.status()} ${await res.text()}`).toBeTruthy();
  return (await res.json()) as T;
}

async function login(baseURL: string, email: string, password: string): Promise<APIRequestContext> {
  const ctx = await request.newContext({ baseURL });
  await post(ctx, "/auth/login", { email, password });
  return ctx;
}

interface Created {
  auth_key: string;
  command: string;
  advertise_routes: string | null;
}

test("seed users, networks and clients", async ({ baseURL }) => {
  const url = baseURL ?? "http://localhost:4817";
  fs.rmSync(TMP_DIR, { recursive: true, force: true });
  fs.mkdirSync(TMP_DIR, { recursive: true });

  const admin = await login(url, ADMIN_EMAIL, ADMIN_PASSWORD);

  // Users: two members who accepted their invite, one who has not.
  const invites: Record<string, string> = {};
  for (const [email, name] of [
    ["holden@example.com", "Jim Holden"],
    ["naomi@example.com", "Naomi Nagata"],
    ["amos@example.com", "Amos Burton"],
  ]) {
    const r = await post<{ invite_token: string }>(admin, "/users/invite", { email, name, role: "member" });
    invites[email] = r.invite_token;
  }
  for (const email of ["holden@example.com", "naomi@example.com"]) {
    await post(admin, "/auth/accept-invite", { token: invites[email], password: MEMBER_PASSWORD });
  }

  const users = await (await admin.get("/api/users")).json();
  const idOf = (email: string): number => users.find((u: { email: string }) => u.email === email).id;

  // Networks and one advertised subnet.
  const hq = await post<{ id: number }>(admin, "/networks", {
    name: "wallace-hq",
    member_ids: [idOf("holden@example.com"), idOf("naomi@example.com")],
  });
  const ops = await post<{ id: number }>(admin, "/networks", { name: "field-ops", member_ids: [idOf("naomi@example.com")] });
  const subnet = await post<{ id: number }>(admin, `/networks/${hq.id}/subnets`, { cidr: "192.168.10.0/24" });

  const holden = await login(url, "holden@example.com", MEMBER_PASSWORD);
  const naomi = await login(url, "naomi@example.com", MEMBER_PASSWORD);

  const devices: { name: string; created: Created; extra: string[] }[] = [];
  const join = async (ctx: APIRequestContext, name: string, networkId: number, advertiseSubnetId?: number) => {
    const created = await post<Created>(ctx, "/clients", {
      name,
      network_id: networkId,
      ...(advertiseSubnetId ? { advertise_subnet_id: advertiseSubnetId } : {}),
    });
    devices.push({ name, created, extra: created.advertise_routes ? [`--advertise-routes=${created.advertise_routes}`] : [] });
  };
  await join(admin, "office-gateway", hq.id, subnet.id);
  await join(holden, "holden-laptop", hq.id);
  await join(naomi, "naomi-laptop", hq.id);
  await join(admin, "rocinante", ops.id);
  await join(naomi, "naomi-phone", ops.id);
  // Created but never joined: they show as PENDING.
  await post(holden, "/clients", { name: "holden-phone", network_id: hq.id });
  await post(naomi, "/clients", { name: "naomi-tablet", network_id: ops.id });

  const exit = await post<{ auth_key: string }>(admin, "/exit-nodes/register");

  // name <TAB> auth key <TAB> extra tailscale flags, read by run.sh.
  const lines = devices.map((d) => [d.name, d.created.auth_key, d.extra.join(" ")].join("\t"));
  lines.push(["exit-berlin", exit.auth_key, "--advertise-exit-node"].join("\t"));
  fs.writeFileSync(DEVICES_FILE, lines.join("\n") + "\n");

  const state: SeedState = {
    pendingInviteToken: invites["amos@example.com"],
    joined: [...devices.map((d) => d.name), "exit-berlin"],
    exitNodeName: "exit-berlin",
  };
  fs.writeFileSync(STATE_FILE, JSON.stringify(state, null, 2));
});
