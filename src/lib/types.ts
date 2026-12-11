// Mirrors the serde output of tidyx-core. Keep in sync with crates/core.
export interface Entry {
  name: string;
  size: number;
  is_dir: boolean;
  is_symlink: boolean;
  modified: number | null;
}
export interface SearchHit {
  name: string;
  path: string;
  is_dir: boolean;
  kind: "app" | "folder" | "program" | "file";
}

export interface Place {
  name: string;
  path: string;
}

export interface Volume {
  path: string;
  name: string;
  total: number;
  free: number;
}
export interface Properties {
  path: string;
  is_dir: boolean;
  size: number;
  files: number;
  folders: number;
  readonly: boolean;
}
export interface Child {
  id: number;
  name: string;
  size: number;
  alloc: number;
  is_dir: boolean;
}
export interface ScanInfo {
  id: number;
  root: number;
  size: number;
  alloc: number;
  nodes: number;
  errors: number;
  millis: number;
}
export type ExtStats = Record<string, { count: number; bytes: number }>;
export type ArchiveFormat = "Zip" | "SevenZ" | "Rar" | "Tar" | "TarGz" | "Gz" | "Iso";
export interface ArchiveItem {
  path: string;
  size: number;
  is_dir: boolean;
}
export interface ArchiveInfo {
  format: ArchiveFormat;
  items: ArchiveItem[];
  total_bytes: number;
}
export type Risk = "Safe" | "Caution" | "Advanced";
export interface Target {
  id: string;
  label: string;
  platform: "Windows" | "Android";
  risk: Risk;
  needs_admin: boolean;
  blocking_process: string | null;
  note: string | null;
  default_on: boolean;
  needs_second_confirm: boolean;
}
/** [target id, bytes, file count, blocked-by process] */
export type CleanScan = [string, number, number, string | null];
export interface CleanReport {
  deleted: number;
  bytes: number;
  skipped: number;
}
export interface RenamePlan {
  from: string;
  to: string;
  changed: boolean;
  conflict: "Duplicate" | "Exists" | "InvalidName" | null;
}
export interface DupGroup {
  size: number;
  sha256: string;
  paths: string[];
}
export interface Bench {
  seq_write_mbps: number;
  seq_read_mbps: number;
  rand4k_read_iops: number;
  rand4k_write_iops: number;
  approximate: boolean;
}
export interface DiskFacts {
  volume: string;
  kind: "hdd" | "ssd" | "nvme" | "usb" | "unknown";
  model: string | null;
  fs: string | null;
  trim: boolean | null;
  free_pct: number | null;
}
export interface DiskRec {
  id: string;
  level: "good" | "info" | "warn";
  title: string;
  detail: string;
  action: "optimize_drives" | "storage_settings" | "cleaner" | null;
}
export interface DiskReport {
  facts: DiskFacts;
  bench: Bench | null;
  recs: DiskRec[];
}
export interface RemoteEntry {
  name: string;
  is_dir: boolean;
  size: number;
  modified: number;
}
export interface Progress {
  file: string;
  bytes_done: number;
  bytes_total: number;
  bytes_per_sec: number;
}
export interface Summary {
  files: number;
  bytes: number;
  skipped: string[];
}
export interface Found {
  name: string;
  addr: string;
}
export interface AppError {
  code: string;
  message: string;
  path?: string | null;
}
export type Category = "games" | "movies" | "music" | "photos" | "archives" | "virtual_machines" | "documents" | "apps" | "system" | "other";
export interface TopFile {
  id: number;
  name: string;
  path: string;
  size: number;
  /** Allocated bytes on disk: the default display (disk-analyzer rule). */
  alloc: number;
  category: Category;
  protected: boolean;
}
export interface CategoryTotal {
  category: Category;
  bytes: number;
  count: number;
}
export interface TopReport {
  totals: CategoryTotal[];
  files: TopFile[];
}
export interface Program {
  id: string;
  name: string;
  publisher: string;
  version: string;
  install_location: string | null;
  install_date: string | null;
  size: number;
  uninstall_string: string;
  quiet_uninstall_string: string | null;
}
export type ScanMode = "safe" | "moderate" | "advanced";
export interface Leftover {
  id: string;
  kind: "file" | "folder" | "registry";
  path: string;
  size: number;
  confidence: "likely" | "check";
}
export interface LeftoverReport {
  deleted: string[];
  failed: [string, string][];
  /** Registry keys refused for lack of rights; the elevated step can delete them. */
  needs_admin: string[];
}
export interface ProgramLeftovers {
  program: string;
  name: string;
  items: Leftover[];
}
