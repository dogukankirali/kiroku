// The user's own manga / comics library (outside Kiroku). Chapters/issues registered in Kiroku carry a file
// path relative to the library root: '<Series Name>/<Issue 1>.cbr'. The browser opens the file directly from:
//   http   — a plain HTTP file server with Caddy `file_server browse` JSON listings (GET dir with
//            Accept: application/json → [{ name, is_dir, ... }]); files are read with GET like WebDAV.
//   webdav — a WebDAV base URL (+ optional Basic auth user/password), configured per browser in localStorage.
//            The server must allow CORS from the Kiroku origin (Authorization header, GET).
//   local  — development / offline: a folder picked with the File System Access API (kept for this tab only),
//            or a single file picked with <input type=file> in the reader.
// Credentials never leave the browser and are never sent to the Kiroku Worker.

export type LibraryKind = "manga" | "comics";
export type LibraryConfig = { kind: "webdav" | "http" | "local"; url: string; username: string; password: string };

const KEYS: Record<LibraryKind, string> = {
  manga: "kirokuMangaLibrary",
  comics: "kirokuComicLibrary",
};
const PICKER_IDS: Record<LibraryKind, string> = {
  manga: "kiroku-manga",
  comics: "kiroku-comics",
};
export const COMIC_EXT_RE = /\.(cbz|cbr|cb7|cbt|zip|rar|7z|tar|pdf)$/i;
const EXT_RE: Record<LibraryKind, RegExp> = {
  manga: /\.cbz$/i,
  comics: COMIC_EXT_RE,
};

const DEFAULT: LibraryConfig = { kind: "webdav", url: "", username: "", password: "" };

export function loadLibrary(lib: LibraryKind = "manga"): LibraryConfig {
  try {
    return { ...DEFAULT, ...JSON.parse(localStorage.getItem(KEYS[lib]) ?? "{}") };
  } catch {
    return DEFAULT;
  }
}

export function saveLibrary(cfg: LibraryConfig, lib: LibraryKind = "manga") {
  try {
    localStorage.setItem(KEYS[lib], JSON.stringify(cfg));
  } catch {}
}

/** '<Series>/<Chapter N - Title>.cbz' with characters that are unsafe in file names replaced */
export function libraryPath(series: string, number: number, title?: string, ext = "cbz", prefix = "Chapter") {
  const seg = (s: string) =>
    s.normalize("NFC").replace(/[\u0000-\u001f<>:"/\\|?*]+/g, " ").replace(/\s+/g, " ").trim().replace(/^\.+/, "").replace(/[. ]+$/, "").slice(0, 120) || "untitled";
  return `${seg(series)}/${seg(`${prefix} ${number}${title ? ` - ${title}` : ""}`)}.${ext.replace(/^\./, "")}`;
}

// ---- Local folder (File System Access API) ----

type DirHandle = FileSystemDirectoryHandle & { getDirectoryHandle(n: string): Promise<DirHandle> };
const localRoots: Record<LibraryKind, DirHandle | null> = { manga: null, comics: null };

export const canPickFolder = () => typeof window !== "undefined" && "showDirectoryPicker" in window;
export const localFolderName = (lib: LibraryKind = "manga") => localRoots[lib]?.name ?? "";

export async function pickLocalFolder(lib: LibraryKind = "manga") {
  const picker = (window as unknown as { showDirectoryPicker: (o?: object) => Promise<DirHandle> }).showDirectoryPicker;
  localRoots[lib] = await picker({ id: PICKER_IDS[lib], mode: "read" });
  return localRoots[lib]!.name;
}

async function readLocal(path: string, lib: LibraryKind): Promise<ArrayBuffer> {
  const root = localRoots[lib];
  if (!root) throw new LibraryError("Yerel kütüphane klasörü seçilmedi", "pick");
  const parts = path.split("/");
  let dir = root;
  try {
    for (const p of parts.slice(0, -1)) dir = await dir.getDirectoryHandle(p);
    const file = await (await dir.getFileHandle(parts[parts.length - 1])).getFile();
    return await file.arrayBuffer();
  } catch {
    throw new LibraryError(`Dosya seçilen klasörde bulunamadı: ${path}`, "missing");
  }
}

// ---- WebDAV / HTTP ----

const davUrl = (cfg: LibraryConfig, path: string) =>
  `${cfg.url.replace(/\/+$/, "")}/${path.split("/").filter(Boolean).map(encodeURIComponent).join("/")}`;

function davHeaders(cfg: LibraryConfig): Record<string, string> {
  return cfg.username ? { Authorization: `Basic ${btoa(unescape(encodeURIComponent(`${cfg.username}:${cfg.password}`)))}` } : {};
}

async function readWebdav(cfg: LibraryConfig, path: string): Promise<ArrayBuffer> {
  if (!cfg.url) throw new LibraryError("Kütüphane adresi ayarlanmadı", "config");
  let res: Response;
  try {
    res = await fetch(davUrl(cfg, path), { headers: davHeaders(cfg), credentials: "omit" });
  } catch {
    throw new LibraryError("Kütüphane sunucusuna ulaşılamadı (adres ya da CORS ayarı)", "config");
  }
  if (res.status === 401 || res.status === 403) throw new LibraryError("Kütüphane sunucusu girişi reddetti", "config");
  if (res.status === 404) throw new LibraryError(`Dosya bulunamadı: ${path}`, "missing");
  if (!res.ok) throw new LibraryError(`Kütüphane sunucusu hatası (${res.status})`, "config");
  return res.arrayBuffer();
}

export class LibraryError extends Error {
  constructor(message: string, readonly kind: "config" | "pick" | "missing") {
    super(message);
  }
}

/** Reads a library file: from the folder picked in this tab if any, else per the browser's library settings */
export function readLibraryFile(path: string, lib: LibraryKind = "manga"): Promise<ArrayBuffer> {
  const cfg = loadLibrary(lib);
  return cfg.kind === "local" || localRoots[lib] ? readLocal(path, lib) : readWebdav(cfg, path);
}

// ---- Listing (library sync) ----

export type LibraryEntry = { name: string; isDir: boolean };
export type LibrarySeries = { series: string; files: string[]; meta: SeriesMeta };
/** IDs/metadata from a folder's series.json */
export type SeriesMeta = { anilistId?: number; malId?: number; name?: string; publisher?: string; writer?: string; year?: number };

export function parseSeriesJson(text: string): SeriesMeta {
  try {
    const j = JSON.parse(text) as Record<string, unknown>;
    const id = (...keys: string[]) => {
      for (const k of keys) {
        const n = Number(j[k]);
        if (Number.isInteger(n) && n > 0) return n;
      }
      return undefined;
    };
    const strVal = (...keys: string[]) => {
      for (const k of keys) {
        if (typeof j[k] === "string" && (j[k] as string).trim()) return (j[k] as string).trim();
      }
      return undefined;
    };
    return {
      anilistId: id("anilist_id", "al_id", "anilistId"),
      malId: id("mal_id", "malId"),
      name: strVal("name", "title"),
      publisher: strVal("publisher"),
      writer: strVal("writer", "author"),
      year: id("year"),
    };
  } catch {
    return {};
  }
}

/** PROPFIND Depth: 1 on a folder (path relative to the library root) */
async function listWebdav(cfg: LibraryConfig, path: string): Promise<LibraryEntry[]> {
  if (!cfg.url) throw new LibraryError("Kütüphane adresi (WebDAV) ayarlanmadı", "config");
  const url = davUrl(cfg, path).replace(/\/?$/, "/");
  let res: Response;
  try {
    res = await fetch(url, {
      method: "PROPFIND",
      headers: { ...davHeaders(cfg), Depth: "1", "Content-Type": "application/xml" },
      body: '<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>',
      credentials: "omit",
    });
  } catch {
    throw new LibraryError("Kütüphane sunucusuna ulaşılamadı (adres ya da CORS ayarı: PROPFIND, Depth ve Authorization izinli olmalı)", "config");
  }
  if (res.status === 401 || res.status === 403) throw new LibraryError("Kütüphane sunucusu girişi reddetti", "config");
  if (res.status !== 207 && !res.ok) throw new LibraryError(`Kütüphane listelenemedi (${res.status})`, "config");
  const doc = new DOMParser().parseFromString(await res.text(), "application/xml");
  const self = decodeURIComponent(new URL(url).pathname).replace(/\/+$/, "");
  const out: LibraryEntry[] = [];
  for (const r of Array.from(doc.getElementsByTagNameNS("DAV:", "response"))) {
    const href = r.getElementsByTagNameNS("DAV:", "href")[0]?.textContent ?? "";
    const hrefPath = decodeURIComponent(new URL(href, url).pathname).replace(/\/+$/, "");
    if (hrefPath === self) continue;
    const name = hrefPath.split("/").pop() ?? "";
    if (!name || name.startsWith(".")) continue;
    out.push({ name: name.normalize("NFC"), isDir: r.getElementsByTagNameNS("DAV:", "collection").length > 0 });
  }
  return out;
}

/** Caddy `file_server browse`: GET <dir>/ with Accept: application/json */
async function listHttp(cfg: LibraryConfig, path: string): Promise<LibraryEntry[]> {
  if (!cfg.url) throw new LibraryError("Kütüphane adresi ayarlanmadı", "config");
  const url = davUrl(cfg, path).replace(/\/?$/, "/");
  let res: Response;
  try {
    res = await fetch(url, { headers: { ...davHeaders(cfg), Accept: "application/json" }, credentials: "omit" });
  } catch {
    throw new LibraryError("Kütüphane sunucusuna ulaşılamadı (adres ya da CORS ayarı)", "config");
  }
  if (res.status === 401 || res.status === 403) throw new LibraryError("Kütüphane sunucusu girişi reddetti", "config");
  if (!res.ok) throw new LibraryError(`Kütüphane listelenemedi (${res.status})`, "config");
  const data = (await res.json().catch(() => null)) as { name?: string; is_dir?: boolean }[] | null;
  if (!Array.isArray(data)) throw new LibraryError("Sunucu JSON dizin listesi döndürmedi (Caddy file_server browse bekleniyor)", "config");
  return data
    .map((e) => ({ name: String(e.name ?? "").replace(/\/+$/, "").normalize("NFC"), isDir: Boolean(e.is_dir) }))
    .filter((e) => e.name && !e.name.startsWith("."));
}

async function listLocal(path: string, lib: LibraryKind): Promise<LibraryEntry[]> {
  const root = localRoots[lib];
  if (!root) throw new LibraryError("Yerel kütüphane klasörü seçilmedi", "pick");
  let dir = root;
  for (const p of path.split("/").filter(Boolean)) dir = await dir.getDirectoryHandle(p);
  const out: LibraryEntry[] = [];
  for await (const h of (dir as unknown as { values(): AsyncIterable<FileSystemHandle> }).values()) {
    if (!h.name.startsWith(".")) out.push({ name: h.name.normalize("NFC"), isDir: h.kind === "directory" });
  }
  return out;
}

/** Series folders in the library root with supported archive files directly inside each */
export async function listLibrary(onSeries?: (done: number, total: number) => void, lib: LibraryKind = "manga"): Promise<LibrarySeries[]> {
  const cfg = loadLibrary(lib);
  const list =
    cfg.kind === "local" || localRoots[lib]
      ? (p: string) => listLocal(p, lib)
      : cfg.kind === "http"
        ? (p: string) => listHttp(cfg, p)
        : (p: string) => listWebdav(cfg, p);
  const extRe = EXT_RE[lib];
  const folders = (await list("")).filter((e) => e.isDir);
  const out: LibrarySeries[] = [];
  for (const [i, f] of folders.entries()) {
    const entries = await list(f.name);
    const files = entries.filter((e) => !e.isDir && extRe.test(e.name)).map((e) => `${f.name}/${e.name}`);
    const json = entries.find((e) => !e.isDir && e.name.toLowerCase() === "series.json");
    const meta = json
      ? parseSeriesJson(new TextDecoder().decode(await readLibraryFile(`${f.name}/${json.name}`, lib).catch(() => new ArrayBuffer(0))))
      : {};
    out.push({ series: f.name, files, meta });
    onSeries?.(i + 1, folders.length);
  }
  return out;
}

/** Chapter/issue number and title from a file name: 'Bölüm 12 - Title.cbz', 'Issue #005.cbr', 'Series 012.cb7' */
export function parseChapterFile(fileName: string): { number: number; title: string } {
  const base = fileName.split("/").pop()!.replace(/\.(cbz|cbr|cb7|cbt|zip|rar|7z|tar|pdf)$/i, "").trim();
  const m =
    /(?:b[öo]l[üu]m|say[ıi]|chapter|chap|ch\.?|issue|iss\.?|ep\.?|#)\s*#?\s*(\d+(?:[.,]\d+)?)/i.exec(base) ??
    /(\d+(?:[.,]\d+)?)(?!.*\d)/.exec(base);
  if (!m) return { number: 0, title: base };
  const number = Number(m[1].replace(",", "."));
  const after = base.slice(m.index + m[0].length).replace(/^[\s\-–—:._)]+/, "").trim();
  return { number: Number.isFinite(number) ? number : 0, title: after };
}
