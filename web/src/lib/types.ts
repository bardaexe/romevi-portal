// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The API's shapes, as it sends them.

export type Role = 'developer' | 'support' | 'admin';

export interface User {
  id: string;
  username: string;
  email: string | null;
  email_verified_at: string | null;
  nickname: string;
  roles: Role[];
  plan_id: string;
  has_password: boolean;
  created_at: string;
  /** The profile picture, or null for none. */
  avatar_url: string | null;
  /** A few lines about themselves, on their profile. */
  about: string;
  privacy: Privacy;
}

export type Audience = 'everyone' | 'friends' | 'nobody';

/** Who sees what on someone's profile, and who may reach them. */
export interface Privacy {
  show_about: Audience;
  show_servers: Audience;
  show_assets: Audience;
  friend_requests: 'everyone' | 'nobody';
  messages: 'friends' | 'nobody';
}

/** Someone's profile as you may see it: a null part is hidden from you. */
export interface Profile {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
  joined: string;
  staff: boolean;
  about: string | null;
  servers: ProfileServer[] | null;
  assets: ProfileAsset[] | null;
  /** Null when signed out. */
  relation: Relation | null;
}

export interface ProfileServer {
  id: string;
  name: string;
  description: string;
  region: string;
  online: boolean;
  players: number | null;
  max_players: number | null;
  icon_url: string | null;
}

export interface ProfileAsset {
  id: string;
  name: string;
  description: string;
  updated_at: string;
}

export interface Relation {
  me: boolean;
  friend: 'none' | 'friends' | 'outgoing' | 'incoming';
  /** You blocked them. */
  blocked: boolean;
  can_request: boolean;
  can_message: boolean;
}

/** A conversation as the portal keeps it: who is in it, and whether you can write. */
export interface ConversationView {
  id: string;
  kind: 'direct' | 'group';
  name: string | null;
  owner_id: string | null;
  members: Person[];
  can_send: boolean;
  reason: 'not_friends' | 'cannot_message' | null;
}

export interface ChatToken {
  api_key: string;
  user_id: string;
  token: string;
  expires: number;
  channel_type: string;
}

export interface Server {
  id: string;
  name: string;
  description: string;
  tags: string[];
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
  details: Detail[];
  /** The logo, square. */
  icon_url: string | null;
  /** 5:1, across the top of the page. */
  banner_url: string | null;
  listed: boolean;
  license_prefix: string;
  license_rotated_at: string;
  upvotes: number;
  created_at: string;
  online: boolean;
  address: string | null;
  port: number | null;
  players: number | null;
  max_players: number | null;
  /** The name in the running server's server.cfg (sv_hostname): shown to the owner only. */
  hostname: string | null;
  game_mode: string | null;
  version: string | null;
  started_at: string | null;
  heartbeat_at: string | null;
  /** Online, and the portal reached it from the internet in the last three minutes: in the public list (if listed). */
  reachable: boolean;
  /** The portal's last successful check of the running server. */
  reachable_at: string | null;
  /** Why the portal's last check failed, such as `timed out`, `no answer on UDP`, `identity mismatch` or `private address`. */
  probe_error: string | null;
  /** The running server's key (64 hex), as it reported it; null while offline and for older servers. */
  key: string | null;
}

export interface WithLicense {
  server: Server;
  license_key: string;
}

export interface Listing {
  id: string;
  name: string;
  description: string;
  tags: string[];
  owner: string;
  owner_id: string;
  address: string;
  port: number;
  players: number;
  max_players: number;
  game_mode: string;
  version: string;
  /** The server key (64 hex) players connect with; null for older servers. */
  key: string | null;
  upvotes: number;
  online_since: string;
  /** The server's icon, the only picture the list carries. */
  icon_url: string | null;
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
}

export interface Detail {
  label: string;
  value: string;
}

/** A server's public page: what its owner set, and how it is doing. */
export interface ServerPage {
  id: string;
  name: string;
  owner: string;
  owner_id: string;
  description: string;
  tags: string[];
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
  details: Detail[];
  upvotes: number;
  online: boolean;
  address: string | null;
  port: number | null;
  players: number | null;
  max_players: number | null;
  version: string | null;
  /** The server key (64 hex) players connect with, while online; null for older servers. */
  key: string | null;
  online_since: string | null;
  peak_24h: number;
  icon_url: string | null;
  banner_url: string | null;
}

export interface Person {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
}

export interface Friend extends Person {
  /** Has the portal or the launcher open, or plays. */
  online: boolean;
  /** On a server now. */
  playing: boolean;
  /** Which one, when it is listed; an unlisted server stays private. */
  server: { id: string; name: string; icon_url: string | null } | null;
}

export interface Friends {
  friends: Friend[];
  incoming: Person[];
  outgoing: Person[];
  blocked: Person[];
}

export interface StaffReport {
  id: string;
  reason: string;
  details: string;
  reporter: string;
  kind: 'player' | 'server';
  target_id: string;
  target_name: string;
  created_at: string;
  closed_at: string | null;
}

export interface ListingPage {
  total: number;
  servers: Listing[];
}

export interface Asset {
  id: string;
  name: string;
  description: string;
  created_at: string;
  updated_at: string;
  latest_version: number | null;
  server_ids: string[];
}

export interface AssetFile {
  path: string;
  size: number;
}

export interface AssetVersion {
  id: string;
  version: number;
  /** The owner's name for it ("1.2.0"); null: shown as v<version>. */
  label: string | null;
  notes: string;
  /** Withdrawn versions are not sent to servers. */
  withdrawn_at: string | null;
  size: number;
  sha256: string;
  files: AssetFile[];
  created_at: string;
}

export interface AssetDetail extends Asset {
  versions: AssetVersion[];
}

export interface Plan {
  id: string;
  name: string;
  max_servers: number | null;
  max_assets: number | null;
  max_asset_bytes: number | null;
  max_slots: number | null;
  monthly_upvotes: number;
  price_cents: number;
}

export interface Subscription {
  plan: Plan;
  usage: { servers: number; assets: number; asset_bytes: number; online_servers: number };
}

export interface Release {
  id: string;
  product: 'launcher' | 'build' | 'client' | 'server';
  channel: 'release' | 'beta' | 'alpha' | 'dev';
  platform: 'windows' | 'linux' | 'macos' | 'any';
  version: string;
  file_name: string;
  size: number;
  sha256: string;
  notes: string;
  published_at: string;
}

export interface Ticket {
  id: string;
  number: number;
  subject: string;
  category: string;
  status: 'open' | 'answered' | 'closed';
  username: string;
  created_at: string;
  updated_at: string;
}

export interface TicketMessage {
  id: string;
  staff: boolean;
  author: string | null;
  body: string;
  created_at: string;
}

export interface TicketDetail extends Ticket {
  messages: TicketMessage[];
}

export interface SessionInfo {
  id: string;
  created_at: string;
  last_seen_at: string;
  ip: string | null;
  user_agent: string | null;
  current: boolean;
}

/** A launcher signed in to the account. */
export interface LauncherSignIn {
  id: string;
  device: string | null;
  created_at: string;
  last_seen_at: string;
}

/** A benchmark session the account shared from the launcher. */
export interface BenchSession {
  id: string;
  channel: string;
  build: string;
  version: string | null;
  gpu: string | null;
  seconds: number | null;
  created_at: string;
}

export interface AdminUser {
  id: string;
  username: string;
  email: string | null;
  nickname: string;
  roles: Role[];
  plan_id: string;
  disabled: boolean;
  servers: number;
  avatar_url: string | null;
  created_at: string;
}


/** A profile field a game server may ask for. */
export type ProfileField = 'avatar' | 'username' | 'nickname' | 'email' | 'about';

/** Your decision for one field on one server: `never` is "Don't ask again". */
export type ShareDecision = 'shared' | 'refused' | 'never';

/** A server you decided something for, and each field's decision (a field left out is undecided). */
export interface ProfileShares {
  server_id: string;
  /** The server's name as the portal lists it. */
  name: string;
  fields: Partial<Record<ProfileField, ShareDecision>>;
  updated_at: string;
}
