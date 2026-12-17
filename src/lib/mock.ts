// Browser-only stand-in for the Rust commands. Never bundled into Tauri runs (dynamic import in ipc.ts).
import type { Entry } from "./types";

type Node = { dir: true; kids: Record<string, Node> } | { dir: false; size: number; mtime: number };
const f = (size: number, d = 0): Node => ({ dir: false, size, mtime: 1765350000 - d * 86400 });
const d = (kids: Record<string, Node> = {}): Node => ({ dir: true, kids });

const root: Record<string, Node> = {
  "C:\\": d({
    Users: d({
      fitz: d({
        Downloads: d({
          "platform-tools": d({ "adb.exe": f(6.4e6, 4) }),
          "tidyx-assets.7z": f(248119202),
          "Ubuntu-24.04-desktop-amd64.iso": f(6114656256, 12),
          "kodi-21.1-arm64.apk": f(81503910, 2),
          "invoice-2026-11.pdf": f(184211, 6),
          "photos-oct.zip": f(1832401221, 8),
          "setup-notes.md": f(4120, 1),
          "wallpaper-dune.jpg": f(6821044, 3),
          "ProjectFiles.rar": f(512033116, 20),
          "meeting.mp4": f(903114220, 5),
        }),
        Documents: d({ "README.md": f(2011, 7), "budget.json": f(8112, 2) }),
        Pictures: d({ "aurora.png": f(4120433, 14), "dune.jpg": f(6821044, 3) }),
        Videos: d(),
        Desktop: d(),
      }),
    }),
    dev: d({
      tidyx: d({
        src: d({ "main.tsx": f(1200), "App.tsx": f(5400) }),
        "package.json": f(1422),
        "SPEC.md": f(11920),
      }),
    }),
    Windows: d({ System32: d(), Temp: d() }),
    "Program Files": d(),
  }),
  "D:\\": d({ Media: d(), Backups: d() }),
};

const BIG = "C:\\dev\\tidyx\\node_modules";
const BIG_N = 100_000;

function find(path: string): Node | null {
  const parts = path.split("\\").filter(Boolean);
  const drive = parts.shift();
  let n: Node | undefined = root[`${drive}\\`] ?? undefined;
  for (const p of parts) {
    if (!n || !n.dir) return null;
    n = n.kids[p];
  }
  return n ?? null;
}

function listLocal(path: string): Entry[] {
  if (path === BIG) {
    return Array.from({ length: BIG_N }, (_, i) => ({
      name: `module-${(i * 7919 % 99991).toString(36)}-${i}.js`,
      size: 120 + ((i * 2654435761) % 240000),
      is_dir: false,
      is_symlink: false,
      modified: 1765350000 - (i % 60) * 86400,
    }));
  }
  if (path === "C:\\dev\\tidyx") {
    const base = listKids(find(path));
    return [{ name: "node_modules", size: 0, is_dir: true, is_symlink: false, modified: 1765350000 }, ...base];
  }
  const n = find(path);
  if (!n || !n.dir) throw { code: "io", message: `cannot open ${path}` };
  return listKids(n);
}

function listKids(n: Node | null): Entry[] {
  if (!n || !n.dir) return [];
  return Object.entries(n.kids)
    .map(([name, k]) => ({ name, size: k.dir ? 0 : k.size, is_dir: k.dir, is_symlink: false, modified: k.dir ? 1765350000 : k.mtime }))
    .sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

const remote: Record<string, Node> = {
  "/sdcard": d({
    Download: d({ "kodi-21.1-arm64.apk": f(81503910) }),
    DCIM: d({ Camera: d({ "IMG_0412.jpg": f(3.1e6), "VID_0007.mp4": f(412e6) }) }),
    Movies: d({ "trip-2026.mp4": f(2147483648) }),
    Music: d(),
    Android: d(),
  }),
};

const listeners = new Map<string, Set<(p: unknown) => void>>();
export async function mockListen(name: string, fn: (p: unknown) => void) {
  if (!listeners.has(name)) listeners.set(name, new Set());
  listeners.get(name)!.add(fn);
  return () => listeners.get(name)!.delete(fn);
}
const emit = (name: string, p: unknown) => listeners.get(name)?.forEach((fn) => fn(p));

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
let scanId = 0;
const sizes: Record<string, number> = {
  Users: 109e9, "Program Files": 115e9, Windows: 24e9, dev: 23e9, "pagefile.sys": 17e9, "hiberfil.sys": 11e9,
};
const cleaner = [
  { id: "win.temp", label: "Temporary files", platform: "Windows", risk: "Safe", needs_admin: false, blocking_process: null, note: null, default_on: true, needs_second_confirm: false, bytes: 2788411392, files: 4120 },
  { id: "win.thumbs", label: "Thumbnail cache", platform: "Windows", risk: "Caution", needs_admin: false, blocking_process: "explorer.exe", note: "Explorer restarts afterwards", default_on: true, needs_second_confirm: false, bytes: 412090368, files: 8 },
  { id: "browser.chrome", label: "Chrome cache", platform: "Windows", risk: "Safe", needs_admin: false, blocking_process: "chrome.exe", note: null, default_on: true, needs_second_confirm: false, bytes: 1288490189, files: 9100 },
  { id: "browser.firefox", label: "Firefox cache", platform: "Windows", risk: "Safe", needs_admin: false, blocking_process: "firefox.exe", note: null, default_on: true, needs_second_confirm: false, bytes: 388972544, files: 2200, blocked: "firefox.exe" },
  { id: "win.update", label: "Windows Update downloads", platform: "Windows", risk: "Advanced", needs_admin: true, blocking_process: null, note: "Needs administrator. Stop the Windows Update service first", default_on: false, needs_second_confirm: true, bytes: 3435973837, files: 311 },
] as const;

let sizeEpoch = 0;
export async function mockCall(cmd: string, a: Record<string, unknown>): Promise<unknown> {
  await wait(5);
  switch (cmd) {
    case "search_start": return null;
    case "file_icons": return (a.paths as string[]).map(() => MOCK_ICON);
    case "search_status": return { indexed: MOCK_HITS.length, running: false };
    case "search_query": {
      const t = String(a.q).toLowerCase().split(/\s+/).filter(Boolean);
      return t.length ? MOCK_HITS.filter((h) => t.every((w) => h.name.toLowerCase().includes(w))).slice(0, Number(a.limit)) : [];
    }
    case "known_folders": return ["Desktop", "Downloads", "Documents", "Music", "Pictures", "Videos"].map((n) => ({ name: n, path: `C:\\Users\\fitz\\${n}` }));
    case "home_dir": return "C:\\Users\\fitz";
    case "volumes": return [
      { path: "C:\\", name: "System", total: 931.5 * 2 ** 30, free: 455.3 * 2 ** 30 },
      { path: "D:\\", name: "Data", total: 1863 * 2 ** 30, free: 660 * 2 ** 30 },
    ];
    case "list_dir": return listLocal(String(a.path));
    case "fs_copy": case "fs_move": return (a.srcs as string[]).map((s) => [s, `${a.dst}\\${s.split("\\").pop()}`]);
    case "fs_undo_move": return null;
    case "dir_sizes_reset": return ++sizeEpoch;
    case "dir_size": { await wait(120); const s = String(a.path); let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return (h % 900) * 2 ** 20; }
    case "open_path": return null;
    case "fs_create": {
      const n = find(String(a.dir));
      if (!n || !n.dir) throw { code: "io", message: "cannot open folder" };
      if (n.kids[String(a.name)]) throw { code: "exists", message: "an item with that name already exists" };
      n.kids[String(a.name)] = a.isDir ? d() : f(0);
      return `${a.dir}\\${a.name}`;
    }
    case "fs_rename": return String(a.path).replace(/[^\\]+$/, String(a.newName));
    case "fs_trash": case "fs_delete": case "shred_files": return null;
    case "show_properties": return false;
    case "fs_properties": { const n = find(String(a.path)); return { path: a.path, is_dir: !!n?.dir, size: n && !n.dir ? n.size : 0, files: 1, folders: 0, readonly: false }; }
    case "disk_scan": await wait(250); return { id: ++scanId, root: 0, size: 476.2 * 2 ** 30, alloc: 476.9 * 2 ** 30, nodes: 1284551, errors: 0, millis: 840 };
    case "disk_children": {
      const names = ["Program Files", "Users", "Windows", "dev", "pagefile.sys", "hiberfil.sys", "Documents"];
      const node = Number(a.node);
      return names.map((n, i) => ({ id: node * 10 + i + 1, name: node === 0 ? n : `${n}-${node}`, size: (sizes[n] ?? 2e9) / (node + 1) * (1 - i * 0.04), alloc: 0, is_dir: !n.includes(".") })).slice(0, Number(a.limit));
    }
    case "disk_top": return mockTop();
    case "programs_list": await wait(150); return [...MOCK_PROGRAMS, ...MOCK_FILLER];
    case "program_uninstall": await wait(500); return 0;
    case "leftovers_scan": {
      await wait(400);
      const all = [...MOCK_PROGRAMS, ...MOCK_FILLER];
      return (a.ids as string[]).map((pid, n) => ({ program: pid, name: all.find((p) => p.id === pid)?.name ?? pid, items: mockLeftovers(String(a.mode)).map((l) => ({ ...l, id: `${n}:${l.id}` })) }));
    }
    case "leftovers_delete": { await wait(200); const ids = a.ids as string[]; return { deleted: ids.filter((i) => !i.endsWith("r1")), failed: [], needs_admin: ids.filter((i) => i.endsWith("r1")) }; }
    case "leftovers_delete_elevated": await wait(300); return { deleted: a.ids, failed: [], needs_admin: [] };
    case "disk_ext": return { mp4: { count: 410, bytes: 65e9 }, exe: { count: 12000, bytes: 115e9 }, dll: { count: 80000, bytes: 51e9 }, jpg: { count: 21000, bytes: 25e9 }, zip: { count: 90, bytes: 7e9 } };
    case "archive_list": return { format: "SevenZ", items: ["DCIM/a.jpg", "DCIM/b.jpg", "notes.txt"].map((p, i) => ({ path: p, size: 2e6 + i, is_dir: false })), total_bytes: 4e6 };
    case "archive_extract": emit("transfer://progress", { file: String(a.path), bytes_done: 1, bytes_total: 1, bytes_per_sec: 1e8 }); return { dest: `${a.base}\\out`, report: { files: 3, bytes: 4e6, skipped_links: 0 } };
    case "archive_compress": return { dest: `${a.dest}\\${a.name}.zip`, report: { files: 3, bytes: 4e6, skipped_links: 0 } };
    case "fs_conflicts": return [];
    case "watch_dir": return null;
    case "fs_restore": return 1;
    case "recent_dests": return ["C:\\Users\\fitz\\Downloads", "D:\\Media\\Movies", "D:\\Backups\\2026"];
    case "cleaner_targets": return cleaner.map(({ bytes: _b, files: _f, ...t }) => t);
    case "cleaner_scan": return cleaner.filter((c) => (a.ids as string[]).includes(c.id)).map((c) => [c.id, "blocked" in c ? 0 : c.bytes, c.files, "blocked" in c ? c.blocked : null]);
    case "cleaner_clean_elevated": await wait(200); return { deleted: 9031, bytes: 3.2e9, skipped: 0 };
    case "cleaner_clean": return { deleted: 12000, bytes: 4.6e9, skipped: 3 };
    case "rename_plan": {
      const files = a.files as string[];
      let n = 0;
      const rx = a.find ? new RegExp(String(a.find), "i") : null;
      return files.map((p) => {
        const name = p.split("\\").pop()!;
        if (rx && !rx.test(name)) return { from: p, to: p, changed: false, conflict: null };
        n++;
        const nn = (rx ? name.replace(rx, String(a.replace)) : String(a.replace)).replace(/\{n:(\d+)\}/g, (_, w) => String(n).padStart(+w, "0")).replace("{name}", name);
        return { from: p, to: p.replace(/[^\\]+$/, nn), changed: nn !== name, conflict: null };
      });
    }
    case "rename_apply": return (a.plans as { changed: boolean }[]).filter((p) => p.changed).length;
    case "find_dupes": await wait(200); return [
      { size: 3.8e9, sha256: "9f2c41ab77d0e5c1", paths: ["C:\\Users\\fitz\\Videos\\wedding-4k.mp4", "D:\\Backups\\2026\\Videos\\wedding-4k.mp4"] },
      { size: 6.8e6, sha256: "13aa0c9e5b22f7d4", paths: ["C:\\Users\\fitz\\Pictures\\dune.jpg", "C:\\Users\\fitz\\Downloads\\wallpaper-dune.jpg"] },
    ];
    case "open_tool": return null;
    case "disk_report": {
      const nv = String(a.volume).startsWith("C");
      const facts = { volume: a.volume, kind: nv ? "nvme" : "hdd", model: nv ? "Acme NVMe 1TB" : "Acme 2TB 5400rpm", fs: "NTFS", trim: true, free_pct: a.free_pct ?? null };
      const bench = a.run_test ? (nv ? { seq_write_mbps: 410, seq_read_mbps: 2900, rand4k_read_iops: 88400, rand4k_write_iops: 24100, approximate: true } : { seq_write_mbps: 48, seq_read_mbps: 120, rand4k_read_iops: 300, rand4k_write_iops: 200, approximate: true }) : null;
      const recs = nv
        ? [{ id: "slow-write", level: "warn", title: "Sequential write 410 MB/s is low for this drive", detail: "Below typical NVMe speed.", action: null }]
        : [{ id: "hdd-defrag", level: "info", title: "Optimise this hard drive now and then", detail: "Spinning drives slow down as files fragment.", action: "optimize_drives" }, { id: "low-free", level: "warn", title: "Only 8% free", detail: "Nearly full drives fragment faster.", action: "cleaner" }];
      return { facts, bench, recs };
    }
    case "speed_bench": await wait(400); return { seq_write_mbps: 2410, seq_read_mbps: 6921, rand4k_read_iops: 88400, rand4k_write_iops: 24100, approximate: true };
    case "remote_discover": await wait(300); return [{ name: "adb-PIXEL9-x4k2._adb-tls-connect._tcp.local.", addr: "192.168.1.42:37115" }, { name: "adb-BRAVIA-q9._adb-tls-connect._tcp.local.", addr: "192.168.1.57:5555" }];
    case "remote_pair": await wait(300); if (a.code !== "482916") throw { code: "adb", message: "Wrong pairing code" }; return null;
    case "remote_connect": await wait(200); return null;
    case "remote_list": {
      const parts = String(a.path).split("/").filter(Boolean);
      let n: Node | undefined = remote[`/${parts[0]}`];
      for (const p of parts.slice(1)) n = n && n.dir ? n.kids[p] : undefined;
      if (!n || !n.dir) throw { code: "adb", message: "no such folder" };
      return Object.entries(n.kids).map(([name, k]) => ({ name, is_dir: k.dir, size: k.dir ? 0 : k.size, modified: k.dir ? 1765350000 : k.mtime }));
    }
    case "remote_pull": case "remote_push": {
      const total = 81503910;
      for (let i = 1; i <= 10; i++) { await wait(60); emit("transfer://progress", { file: String(a.remotePath ?? a.local), bytes_done: (total * i) / 10, bytes_total: total, bytes_per_sec: 38.2e6 }); }
      return { files: 1, bytes: total, skipped: [] };
    }
    case "transfer_cancel": return null;
    case "preview_allow": return null;
    case "preview_text": return `// ${a.path}\nuse std::fs;\n\npub fn list_dir(path: &str) -> std::io::Result<Vec<String>> {\n    Ok(fs::read_dir(path)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())\n}\n`;
    case "diag_set": return null;
    case "diag_get": return false;
    case "diag_export": return "C:\\Users\\you\\Downloads\\tidyx-diagnostics-0.txt";
    case "reveal_path": return null;
    default: throw { code: "mock", message: `mock: unknown command ${cmd}` };
  }
}

const GB = 2 ** 30;
function mockTop() {
  const F: [string, string, number, string][] = [
    ["Textures_1.pak", "D:\\Games\\Baldurs Gate 3\\Data", 61.8, "games"], ["Dune.Part.Two.2024.2160p.REMUX.mkv", "D:\\Media\\Movies\\Dune Part Two (2024)", 38.4, "movies"],
    ["basegame_1_engine.archive", "D:\\Games\\Cyberpunk 2077\\archive\\pc\\content", 24.6, "games"], ["Ubuntu-24.04-dev.vhdx", "D:\\VMs\\Ubuntu", 22.3, "virtual_machines"],
    ["Oppenheimer.2023.1080p.BluRay.mkv", "D:\\Media\\Movies\\Oppenheimer (2023)", 14.2, "movies"], ["hiberfil.sys", "D:", 12.8, "system"],
    ["backup-2024-03.zip", "D:\\Backups", 9.1, "archives"], ["pagefile.sys", "D:", 8.0, "system"], ["Win11_23H2_English_x64.iso", "D:\\Downloads", 6.7, "archives"],
    ["Lossless-Library-2019.zip", "D:\\Music", 5.4, "archives"], ["IMG_RAW_Iceland-trip.png", "D:\\Photos\\2023", 4.9, "photos"], ["thesis-recordings.wav", "D:\\Documents\\Uni", 3.2, "music"],
  ];
  const files = F.map(([name, dir, gb, category], id) => ({ id: id + 1, name, path: `${dir}\\${name}`, size: gb * GB, alloc: gb * GB, category, protected: category === "system" }));
  const totals: Record<string, { category: string; bytes: number; count: number }> = {};
  for (const f of files) { const t = (totals[f.category] ??= { category: f.category, bytes: 0, count: 0 }); t.bytes += f.alloc; t.count++; }
  return { totals: Object.values(totals).sort((a, b) => b.bytes - a.bytes), files };
}

const MOCK_ICON = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const MOCK_HITS: { name: string; path: string; is_dir: boolean; kind: "app" | "folder" | "program" | "file" }[] = [
  { name: "Steam", path: "C:\\Program Files (x86)\\Steam", is_dir: true, kind: "folder" },
  { name: "steam.exe", path: "C:\\Program Files (x86)\\Steam\\steam.exe", is_dir: false, kind: "program" },
  { name: "Steam.lnk", path: "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\Steam\\Steam.lnk", is_dir: false, kind: "app" },
  { name: "steamapps", path: "D:\\Games\\Steam\\steamapps", is_dir: true, kind: "folder" },
  { name: "invoice-2026-11.pdf", path: "C:\\Users\\fitz\\Downloads\\invoice-2026-11.pdf", is_dir: false, kind: "file" },
  { name: "Invoices", path: "C:\\Users\\fitz\\Documents\\Invoices", is_dir: true, kind: "folder" },
  { name: "platform-tools", path: "C:\\Users\\fitz\\Downloads\\platform-tools", is_dir: true, kind: "folder" },
  { name: "meeting.mp4", path: "C:\\Users\\fitz\\Downloads\\meeting.mp4", is_dir: false, kind: "file" },
  { name: "Discord.exe", path: "C:\\Users\\fitz\\AppData\\Local\\Discord\\app-1.0.9\\Discord.exe", is_dir: false, kind: "program" },
];

const MOCK_PROGRAMS = [
  ["Adobe Creative Cloud", "Adobe Inc.", 4.82, "2024-02-11"], ["Steam", "Valve Corporation", 2.1, "2023-08-30"], ["Visual Studio Build Tools 2022", "Microsoft", 9.4, "2024-01-17"],
  ["Epic Games Launcher", "Epic Games", 1.15, "2024-05-03"], ["7-Zip 23.01", "Igor Pavlov", 0.006, "2023-12-01"], ["Spotify", "Spotify AB", 0.34, "2024-06-21"],
  ["Discord", "Discord Inc.", 0.41, "2024-06-24"], ["VLC media player", "VideoLAN", 0.18, "2023-09-14"], ["Old Toolbar Helper", "Unknown", 0.02, "2019-04-02"],
].map(([name, publisher, gb, date], i) => ({ id: `HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\P${i}`, name, publisher, version: "1.0", install_location: `C:\\Program Files\\${name}`, install_date: date, size: Number(gb) * 2 ** 30, uninstall_string: "u", quiet_uninstall_string: null }));
function mockLeftovers(mode: string) {
  const base = [
    { id: "f0", kind: "folder", path: "C:\\Users\\fitz\\.nuget\\packages", size: 3.2 * GB, confidence: "check" },
    { id: "f1", kind: "folder", path: "C:\\Users\\fitz\\AppData\\Local\\VisualStudio\\17.0_5f1c", size: 2.1 * GB, confidence: "likely" },
    { id: "f2", kind: "folder", path: "C:\\ProgramData\\VisualStudio\\Packages", size: 1.8 * GB, confidence: "likely" },
    { id: "r0", kind: "registry", path: "HKCU\\Software\\VisualStudio\\17.0_5f1c", size: 0, confidence: "likely" },
    { id: "r1", kind: "registry", path: "HKLM\\SOFTWARE\\WOW6432Node\\VisualStudio\\Setup", size: 0, confidence: "likely" },
    { id: "r2", kind: "registry", path: "HKLM\\SOFTWARE\\WOW6432Node\\VisualStudio\\Licenses", size: 0, confidence: "check" },
  ];
  return mode === "safe" ? base.filter((x) => x.confidence === "likely") : base;
}
const MOCK_FILLER = Array.from({ length: 120 }, (_, i) => ({ id: `HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\F${i}`, name: `Sample app ${String(i + 1).padStart(3, "0")}`, publisher: i % 3 ? "Sample Co" : "", version: "1.0", install_location: null, install_date: i % 5 ? `2024-0${(i % 9) + 1}-1${i % 9}` : null, size: (i + 1) * 3 * 2 ** 20, uninstall_string: "u", quiet_uninstall_string: null }));
