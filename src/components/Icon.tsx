import {
  Archive, ArrowLeft, ArrowRight, ArrowUp, Brush, Check, ChevronRight, ClipboardPaste, Code, Columns2, Copy, Eye, File as FileIcon,
  FileText, Folder, Gauge, Hash, HardDrive, Image as ImageIcon, Info, MonitorSmartphone, Music, PieChart, Pencil, Plus, Scissors,
  Bookmark, Clock, LayoutGrid, Link2, GitCompare, FolderPlus, Minus, PackageX, RefreshCw, Search, Settings, Square, Smartphone, Trash2, TriangleAlert, Tv, Wrench, X, Film, FileX,
} from "lucide-react";
import type { LucideProps } from "lucide-react";

const ICONS = {
  grid: LayoutGrid, link: Link2, compare: GitCompare,  folderplus: FolderPlus, bookmark: Bookmark, clock: Clock, archive: Archive, back: ArrowLeft, fwd: ArrowRight, up: ArrowUp, cleaner: Brush, check: Check, chev: ChevronRight, paste: ClipboardPaste,
  code: Code, split: Columns2, copy: Copy, eye: Eye, file: FileIcon, text: FileText, folder: Folder, gauge: Gauge, hash: Hash, drive: HardDrive,
  image: ImageIcon, info: Info, remote: MonitorSmartphone, music: Music, disk: PieChart, edit: Pencil, plus: Plus, cut: Scissors, search: Search, refresh: RefreshCw, min: Minus, max: Square,
  settings: Settings, phone: Smartphone, trash: Trash2, alert: TriangleAlert, tv: Tv, tools: Wrench, uninstall: PackageX, x: X, video: Film, shred: FileX,
} as const;

export type IconName = keyof typeof ICONS;

/** One icon set, one size, one stroke (SPEC §2.2). */
export function Icon({ name, size = 18, ...rest }: { name: IconName; size?: number } & Omit<LucideProps, "size">) {
  const C = ICONS[name];
  return <C size={size} strokeWidth={1.5} aria-hidden {...rest} />;
}

const ARCH = ["zip", "7z", "rar", "tar", "gz", "tgz", "iso"];
const IMG = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];
const CODE = ["rs", "ts", "tsx", "js", "jsx", "json", "toml", "py", "c", "cpp", "h", "css", "html", "kt", "java", "go", "yml", "yaml"];
const VID = ["mp4", "mkv", "webm", "mov", "avi"];
const AUD = ["mp3", "wav", "flac", "ogg", "m4a"];

export const extOf = (name: string): string => (name.includes(".") ? name.split(".").pop()!.toLowerCase() : "");
export const isArchive = (name: string) => ARCH.includes(extOf(name)) || /\.tar\.(gz|bz2|xz)$/i.test(name);
export const isImage = (name: string) => IMG.includes(extOf(name));
export const isVideo = (name: string) => VID.includes(extOf(name));
export const isAudio = (name: string) => AUD.includes(extOf(name));
export const isCode = (name: string) => CODE.includes(extOf(name));
export const isText = (name: string) => isCode(name) || ["txt", "md", "log", "csv", "ini", "cfg"].includes(extOf(name));

export function FileTypeIcon({ name, dir }: { name: string; dir: boolean }) {
  if (dir) return <Icon name="folder" className="ic-folder" />;
  if (isArchive(name)) return <Icon name="archive" className="ic-arch" />;
  if (isImage(name)) return <Icon name="image" className="ic-img" />;
  if (isCode(name)) return <Icon name="code" className="ic-code" />;
  if (isVideo(name)) return <Icon name="video" className="ic-file" />;
  if (isAudio(name)) return <Icon name="music" className="ic-file" />;
  return <Icon name="file" className="ic-file" />;
}

export function kindOf(name: string, dir: boolean): string {
  if (dir) return "Folder";
  const e = extOf(name);
  return e ? `${e.toUpperCase()} file` : "File";
}

const EXE = ["exe", "msi", "lnk", "bat", "cmd", "ps1", "apk", "dll"];
const DOC = ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "rtf"];

/** Colour group for the Type column; classes are `.k-*` in app.css. */
export function kindClass(name: string, dir: boolean): string {
  if (dir) return "k-dir";
  const e = extOf(name);
  if (e === "torrent") return "k-tor";
  if (EXE.includes(e)) return "k-exe";
  if (isArchive(name)) return "k-arc";
  if (isVideo(name)) return "k-vid";
  if (isAudio(name)) return "k-aud";
  if (isImage(name)) return "k-img";
  if (DOC.includes(e)) return "k-doc";
  if (isCode(name)) return "k-code";
  return "";
}
