// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What the panel's API and the server answer (docs/api.md, "Server panel").

/** What someone may do, in the order the pages list them. */
export const RIGHTS = ['view', 'players', 'whitelist', 'resources', 'console', 'settings', 'power', 'backups', 'setup'] as const;
export type Right = (typeof RIGHTS)[number];

/** The orders the pages give. */
export type Kind =
  | `players.${'list' | 'known' | 'one' | 'warn' | 'kick' | 'ban' | 'unban' | 'note' | 'forget_note'}`
  | `resources.${'list' | 'run'}`
  | `profiler.${'start' | 'stop' | 'status' | 'read'}`
  | `console.${'lines' | 'search' | 'run'}`
  | `files.${'list' | 'read' | 'check' | 'write' | 'history' | 'old'}`
  | `secrets.${'list' | 'set'}`
  | `power.${'start' | 'restart' | 'stop' | 'cancel' | 'kill'}`
  | `backups.${'list' | 'make' | 'remove' | 'restore' | 'cancel' | 'read'}`
  | `setup.${'look' | 'upload' | 'file' | 'apply'}`;

/** One part of the server, as it says itself. */
interface Part<State> {
  /** It speaks the orders this portal does. */
  current: boolean;
  /** The rights its owner lets the portal use. */
  allowed: Right[];
  statistics: boolean;
  /** Null without the right to see it. */
  state: State | null;
}

/** A restart or a stop on its way. */
export interface Planned {
  /** Unix seconds. */
  at: number;
  again: boolean;
  reason: string;
  /** One of server.toml's times. */
  planned: boolean;
}

export interface ServerState {
  name: string;
  players: number;
  max_players: number;
  uptime_seconds: number;
  build: number | null;
  version: string;
  protocol: number;
  /** Milliseconds one answer to a game takes; null while nobody plays. */
  answer_ms: number | null;
  /** How much of one processor core the resources' scripts take, 0 to 1. */
  script_share: number | null;
  memory_bytes: number | null;
  /** The resources that run. */
  resources: number;
  /** Something runs beside it that starts it again. */
  kept: boolean;
  restart: Planned | null;
  /** The next of server.toml's restart times, in Unix seconds. */
  next_restart: number | null;
  /** The parts its build has. */
  has: ('console' | 'backups' | 'figures')[];
}

export interface KeeperState {
  phase: 'running' | 'stopped' | 'pausing' | 'given_up' | 'not_started';
  /** Unix seconds. */
  since: number;
  code: number | null;
}

export interface Overview {
  id: string;
  name: string;
  owner: boolean;
  rights: Right[];
  server: Part<ServerState> | null;
  keeper: Part<KeeperState> | null;
}

export interface Shared {
  id: string;
  name: string;
  owner: string;
  rights: Right[];
  online: boolean;
}

export interface Person {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
  rights: Right[];
  added_at: string;
}

export interface Logged {
  id: string;
  username: string | null;
  action: string;
  target: string;
  outcome: string;
  created_at: string;
}

/** The sums of an hour or a day. */
export interface Bucket {
  at: string;
  seconds: number;
  player_seconds: number;
  players_max: number;
  joined: number;
  left_quit: number;
  left_crashed: number;
  left_launcher: number;
  left_lost: number;
  answers: number;
  answer_micros: number;
  script_millis: number;
  memory_max: number;
  crashes: number;
}

/** Someone on the server now. */
export interface Playing {
  id: number;
  name: string | null;
  profile: string | null;
  account: string | null;
  admin: boolean;
  seconds: number;
  reconnecting: boolean;
  loading: boolean;
}

/** Someone the server knows. Times are Unix seconds. */
export interface Known {
  profile: string;
  name: string;
  account: string;
  first_seen: number;
  last_seen: number;
  playing: boolean;
  banned: boolean;
}

export interface OnePlayer extends Omit<Known, 'banned'> {
  ban: { given: number | null; reason: string; until: number | null } | null;
  notes: { id: number; at: number; by: string; text: string }[];
  actions: { at: number; by: string; action: string; reason: string }[];
}

/** The whitelist, with a page of its players. */
export interface Whitelist {
  enabled: boolean;
  /** What a refused player reads; empty for the general words. */
  message: string;
  /** The server's server.toml keeps it from being changed here. */
  locked: boolean;
  /** The server has this very list. */
  taken: boolean;
  /** The server took a list at some time. */
  known: boolean;
  total: number;
  players: Whitelisted[];
}

export interface Whitelisted {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
  note: string;
  ends_at: string | null;
  added_by: string | null;
  by_console: boolean;
  added_at: string;
}

export interface Resource {
  name: string;
  state: 'running' | 'stopped' | 'failed';
  error: string | null;
  from_portal: boolean;
  category: string | null;
  script_micros_per_second: number | null;
}

/** What one running resource takes, as the server's profiler has it. */
export interface Load {
  name: string;
  scriptMicrosPerSecond: number;
  turnAverageMicros: number;
  turnLongestMicros: number;
  memoryBytes: number;
  memoryLimitBytes: number;
  eventsInPerSecond: number;
  eventsOutPerSecond: number;
  sentBytesPerSecond: number;
  receivedBytesPerSecond: number;
  databaseCallsPerSecond: number;
  databaseMicrosPerSecond: number;
  /** Since the resource started. */
  total: { scriptMicros: number; eventsIn: number; eventsOut: number; sentBytes: number; receivedBytes: number; databaseCalls: number; databaseMicros: number };
}

export interface Resources {
  resources: Resource[];
  /** Null on a build without the profiler. */
  figures: { seconds: number; resources: Load[] } | null;
}

/** The recording under way, or the last one. */
export interface Recording {
  running: boolean;
  /** Null: every resource. */
  resource: string | null;
  seconds: number;
  file: string | null;
  summary: { resource: string; function: string; file: string; line: number; calls: number; ownMicros: number }[];
  error: string | null;
}

export interface Line {
  at: string;
  level: string;
  topic: string;
  message: string;
}

export interface ListedFile {
  path: string;
  bytes: number;
}

export interface Secret {
  table: string;
  key: string;
  set: boolean;
  locked: boolean;
}

export interface Backup {
  name: string;
  made: number;
  kind: 'scheduled' | 'manual' | 'before-restore';
  note: string;
  bytes: number;
}

export interface Backups {
  backups: Backup[];
  state: {
    running: { step: string } | null;
    /** The backup being read whole; with `restore`, the next start puts it back once it is found whole. */
    reading: { name: string; restore: boolean } | null;
    /** How the last reading went. */
    read: { at: number; name: string | null; error: string | null } | null;
    last: { at: number; name: string | null; error: string | null } | null;
    next: number | null;
    /** The backup the next start puts back. */
    restore: string | null;
  };
}

export interface Template {
  id: string;
  name: string;
  description: string;
  author: string;
  built_in: boolean;
  files: { path: string; bytes: number; code: boolean }[];
  checksum: string;
  /** Resources it brings that are here already: those here stay. */
  here: string[];
  /** Resources it needs that are nowhere. */
  missing: string[];
}
