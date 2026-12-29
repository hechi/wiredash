export type Role = "admin" | "member";

export interface Me {
  id: number;
  email: string;
  name: string;
  role: Role;
}

export type ClientStatus = "online" | "idle" | "offline" | "pending";

export interface NetworkSummary {
  id: number;
  name: string;
  tag: string;
  full_tunnel: boolean;
  exit_node: string | null;
  clients: number;
  online: number;
  health: "ok" | "exit_node_down";
}

export interface NetworkClient {
  id: number;
  name: string;
  owner: string;
  address: string | null;
  status: ClientStatus;
}

export interface Subnet {
  id: number;
  cidr: string;
  router: { node_id: string; name: string; address: string | null } | null;
  route: "approved" | "waiting" | "not_advertised";
  access: string;
}

export interface HeadscaleRule {
  kind: "peers" | "subnet" | "internet";
  from: string;
  to: string;
  applied: boolean;
}

export interface HeadscaleConfig {
  sync: "in_sync" | "out_of_sync" | "unknown";
  rules: HeadscaleRule[];
}

export interface NetworkDetail {
  id: number;
  name: string;
  tag: string;
  full_tunnel: boolean;
  exit_node: string | null;
  exit_node_name: string | null;
  health: "ok" | "exit_node_down";
  created_at: number;
  created_by: string | null;
  magic_dns: string;
  members: { id: number; name: string; email: string }[];
  clients: NetworkClient[];
  subnets: Subnet[];
  config: HeadscaleConfig | null;
}

export interface Client {
  id: number;
  name: string;
  network: string;
  network_id: number;
  full_tunnel: boolean;
  owner: string;
  address: string | null;
  status: ClientStatus;
  last_seen: string | null;
}

export interface CreatedClient {
  id: number;
  name: string;
  network: string;
  tag: string;
  auth_key: string;
  login_server: string;
  command: string;
  advertise_routes: string | null;
  expires_at: string;
}

export interface ExitNode {
  id: string;
  name: string;
  address: string | null;
  approved: boolean;
  online: boolean;
  last_seen: string | null;
  routes: string[];
  networks: string[];
  status: "online" | "offline" | "waiting";
}

export interface UserRow {
  id: number;
  email: string;
  name: string;
  role: Role;
  last_login: number | null;
  pending_invite: boolean;
  invite_expires_at: number | null;
  clients: number;
}

export interface AuditRow {
  id: number;
  ts: number;
  actor: string;
  event: string;
  details: string;
}

export interface Dashboard {
  headscale_ok: boolean;
  networks: { id: number; name: string; tag: string; full_tunnel: boolean; clients: number }[];
  full_tunnel_off: number;
  clients_total: number;
  clients_online: number;
  clients_idle: number;
  pending_keys: number;
  exit_nodes_total: number;
  exit_nodes_up: number;
  online_series: { ts: number; online: number }[];
  activity: { ts: number; actor: string; event: string; details: string }[];
}

export interface Settings {
  headscale_url: string;
  api_key_hint: string;
  base_domain: string;
  preauth_expiry_hours: number;
  registration_open: boolean;
  full_tunnel_default: boolean;
  oidc_configured: boolean;
}

export interface ClientDetail {
  id: number;
  name: string;
  owner: string;
  network: string;
  network_id: number;
  tag: string;
  status: ClientStatus;
  ipv4: string | null;
  ipv6: string | null;
  magic_dns: string | null;
  last_seen: string | null;
  key_expiry: string | null;
  joined_at: string | null;
  created_at: number;
}
