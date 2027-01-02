import { Hono } from "hono";
import { requireAdmin, requireAuth, viewerId } from "./auth";
import { bool, field, int, num, readJson, str, type AppEnv, type Ctx } from "./util";

// Comics section (/api/comics): shared catalog (comics) + per-user reading data (user_comics) +
// library issues (comic_issue). Mirrors manga.ts + chapters.ts without AniList/MangaDex coupling.
// Archive files (CBR, CBZ, CB7, CBT, ZIP, RAR, 7Z, TAR, PDF) stay in the user's own library.

const READ_STATUSES = ["READING", "COMPLETED", "PAUSED", "DROPPED", "PLANNING"] as const;
const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
const LANG_RE = /^[a-z]{2}(-[a-z]{2})?$/i;
const SOURCE_RE = /^[a-z0-9-]{1,32}$/;
const COMIC_EXT_RE = /\.(cbz|cbr|cb7|cbt|zip|rar|7z|tar|pdf)$/i;

type ComicRow = {
  id: number;
  name: string;
  publisher: string;
  writer: string;
  artist: string;
  year: number;
  status: string;
  format: string;
  total_issues: number;
  genres: string;
  description: string;
  cover: string | null;
  series_name: string;
  score: number | null;
  read_status: string | null;
  issues_read: number | null;
  plan_to_read: number | null;
  notes: string | null;
  started_at: string | null;
  finished_at: string | null;
  in_list: number | null;
};

type IssueRow = {
  id: number;
  comic_id: number;
  number: number;
  volume: string | null;
  title: string;
  source: string;
  page_count: number;
  file_path: string;
  lang: string;
  uploaded_by: number | null;
  published_at: string | null;
  created_at: string;
};

const COLUMNS = `c.id, c.name, c.publisher, c.writer, c.artist, c.year, c.status, c.format, c.total_issues,
  c.genres, c.description, c.cover, c.series_name,
  u.score, u.read_status, u.issues_read, u.plan_to_read, u.notes, u.started_at, u.finished_at,
  u.user_id IS NOT NULL AS in_list`;
const FROM = `comics c LEFT JOIN user_comics u ON u.comic_id = c.id AND u.user_id = ?`;

const toComic = (r: ComicRow) => ({
  id: r.id,
  name: r.name,
  publisher: r.publisher ?? "",
  writer: r.writer ?? "",
  artist: r.artist ?? "",
  year: r.year ?? 0,
  status: r.status ?? "",
  format: r.format ?? "",
  totalIssues: r.total_issues ?? 0,
  genres: r.genres ? r.genres.split(", ").filter(Boolean) : [],
  description: r.description ?? "",
  cover: r.cover ?? "",
  seriesName: r.series_name ?? "",
  score: r.score ?? 0,
  readStatus: r.read_status ?? "",
  issuesRead: r.issues_read ?? 0,
  planToRead: Boolean(r.plan_to_read),
  notes: r.notes ?? "",
  startedAt: r.started_at ?? "",
  finishedAt: r.finished_at ?? "",
  inMyList: Boolean(r.in_list),
});

const toIssue = (r: IssueRow) => ({
  id: r.id,
  comicId: r.comic_id,
  number: r.number,
  volume: r.volume ?? "",
  title: r.title,
  source: r.source,
  pageCount: r.page_count,
  filePath: r.file_path,
  lang: r.lang,
  publishedAt: r.published_at ?? "",
  createdAt: r.created_at,
});

const SORTS: Record<string, string> = {
  name: "LOWER(c.name)",
  publisher: "LOWER(c.publisher)",
  year: "c.year",
  score: "COALESCE(u.score, 0)",
  issues: "c.total_issues",
  progress: "COALESCE(u.issues_read, 0)",
  status: "c.status",
  "read-status": "u.read_status",
  updated: "u.updated_at",
  added: "c.id",
};

const placeholders = (n: number) => Array(n).fill("?").join(", ");

function catalogFields(body: Record<string, unknown>) {
  return {
    name: str(field(body, "name")).trim(),
    publisher: str(field(body, "publisher")).trim(),
    writer: str(field(body, "writer")).trim(),
    artist: str(field(body, "artist")).trim(),
    year: Math.max(0, int(field(body, "year"))),
    status: str(field(body, "status")),
    format: str(field(body, "format")),
    total_issues: Math.max(0, int(field(body, "totalIssues"))),
    genres: (Array.isArray(field(body, "genres")) ? (field(body, "genres") as unknown[]).map(str) : str(field(body, "genres")).split(","))
      .map((g) => g.trim())
      .filter(Boolean)
      .join(", "),
    description: str(field(body, "description")).trim(),
    cover: str(field(body, "cover")),
    series_name: str(field(body, "seriesName")).trim(),
  };
}

type UserComicFields = Partial<{
  score: number;
  read_status: string;
  issues_read: number;
  plan_to_read: number;
  notes: string;
  started_at: string | null;
  finished_at: string | null;
}>;

function userFields(body: Record<string, unknown>): UserComicFields | string {
  const out: UserComicFields = {};
  const has = (k: string) => field(body, k) !== undefined;
  if (has("score")) {
    const s = num(field(body, "score"));
    if (s < 0 || s > 10) return "Puan 0-10 arasında olmalı";
    out.score = s;
  }
  if (has("readStatus")) {
    const rs = str(field(body, "readStatus")).toUpperCase();
    if (rs && !(READ_STATUSES as readonly string[]).includes(rs)) return "Geçersiz okuma durumu";
    out.read_status = rs;
  }
  if (has("issuesRead")) out.issues_read = Math.max(0, int(field(body, "issuesRead")));
  if (has("planToRead")) out.plan_to_read = bool(field(body, "planToRead")) ? 1 : 0;
  if (has("notes")) out.notes = str(field(body, "notes"));
  for (const [key, col] of [["startedAt", "started_at"], ["finishedAt", "finished_at"]] as const) {
    if (!has(key)) continue;
    const v = str(field(body, key)).trim();
    if (v && !DATE_RE.test(v)) return "Tarih YYYY-AA-GG olmalı";
    out[col] = v || null;
  }
  if (out.started_at && out.finished_at && out.finished_at < out.started_at) return "Bitiş tarihi başlamadan önce olamaz";
  return out;
}

function upsertUserComic(db: D1Database, userId: number, comicId: number, f: UserComicFields) {
  const cols = Object.keys(f);
  const update = cols.length
    ? `DO UPDATE SET ${cols.map((k) => `${k} = excluded.${k}`).join(", ")}, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`
    : "DO NOTHING";
  return db
    .prepare(
      `INSERT INTO user_comics (user_id, comic_id${cols.map((k) => `, ${k}`).join("")})
       VALUES (?, ?${cols.map(() => ", ?").join("")})
       ON CONFLICT (user_id, comic_id) ${update}`
    )
    .bind(userId, comicId, ...Object.values(f));
}

async function comicById(c: Ctx, id: number) {
  const row = await c.env.DB.prepare(`SELECT ${COLUMNS} FROM ${FROM} WHERE c.id = ?`)
    .bind(await viewerId(c), id)
    .first<ComicRow>();
  return row ? toComic(row) : null;
}

async function issueById(c: Ctx, id: number) {
  return c.env.DB.prepare("SELECT * FROM comic_issue WHERE id = ?").bind(id).first<IssueRow>();
}

/** '<Series>/<Issue 1 - Title>.cbr': relative, no '..', no backslashes or control chars */
function validFilePath(p: string) {
  return (
    p.length > 4 && p.length <= 500 && COMIC_EXT_RE.test(p) && !p.startsWith("/") &&
    !/[\u0000-\u001f\\]/.test(p) && !p.split("/").some((seg) => !seg || seg === "." || seg === "..")
  );
}

export const comics = new Hono<AppEnv>();

comics.get("/comics", requireAuth, async (c) => {
  const q = c.req.query();
  const where: string[] = [];
  const params: unknown[] = [];
  if (q.q?.trim()) {
    where.push("(c.name LIKE ? OR c.publisher LIKE ? OR c.writer LIKE ?)");
    const like = `%${q.q.trim()}%`;
    params.push(like, like, like);
  }
  if (q.status) {
    where.push("c.status = ?");
    params.push(q.status);
  }
  if (q.format) {
    where.push("c.format = ?");
    params.push(q.format);
  }
  if (q["read-status"] === "NONE") where.push("COALESCE(u.read_status, '') = ''");
  else if (q["read-status"]) {
    where.push("u.read_status = ?");
    params.push(q["read-status"]);
  }
  for (const g of c.req.queries("genre")?.filter(Boolean) ?? []) {
    where.push("(', ' || c.genres || ', ') LIKE ?");
    params.push(`%, ${g}, %`);
  }
  if (q.ptr === "1") where.push("COALESCE(u.plan_to_read, 0) = 1");
  if (q.mine === "1") where.push("u.user_id IS NOT NULL");
  const whereSql = where.length ? `WHERE ${where.join(" AND ")}` : "";

  const count = Math.min(Math.max(int(q.count) || 48, 1), 500);
  const page = Math.max(int(q.page) || 1, 1);
  const orderBy = SORTS[q.sort ?? ""] ?? SORTS.name;
  const order = q.order === "desc" ? "DESC" : "ASC";
  const viewer = await viewerId(c);
  const db = c.env.DB;
  const [list, total] = await db.batch([
    db
      .prepare(`SELECT ${COLUMNS} FROM ${FROM} ${whereSql} ORDER BY ${orderBy} ${order}, c.id ASC LIMIT ? OFFSET ?`)
      .bind(viewer, ...params, count, (page - 1) * count),
    db.prepare(`SELECT COUNT(*) AS n FROM ${FROM} ${whereSql}`).bind(viewer, ...params),
  ]);
  const totalCount = Number((total.results?.[0] as { n: number } | undefined)?.n ?? 0);
  return c.json({
    data: (list.results as ComicRow[]).map(toComic),
    pagination: { page, count, total: totalCount, pages: Math.ceil(totalCount / count) },
  });
});

comics.get("/comics/genres", requireAuth, async (c) => {
  const { results } = await c.env.DB.prepare("SELECT genres FROM comics WHERE genres <> ''").all<{ genres: string }>();
  const set = new Set<string>();
  for (const r of results) for (const g of r.genres.split(", ")) if (g) set.add(g);
  return c.json([...set].sort());
});

comics.get("/comics/:id{[0-9]+}", requireAuth, async (c) => {
  const item = await comicById(c, int(c.req.param("id")));
  return item ? c.json(item) : c.json({ message: "Çizgi roman bulunamadı" }, 404);
});

comics.post("/comics", requireAuth, async (c) => {
  const body = await readJson(c);
  const f = catalogFields(body);
  if (!f.name) return c.json({ message: "Çizgi roman adı boş olamaz" }, 400);
  const uf = userFields(body);
  if (typeof uf === "string") return c.json({ message: uf }, 400);
  const db = c.env.DB;
  const user = c.get("user")!;

  const existing = await db.prepare("SELECT id FROM comics WHERE name = ? COLLATE NOCASE").bind(f.name).first<{ id: number }>();
  let id: number;
  if (existing) {
    id = existing.id;
    if (user.isAdmin) {
      const entries = Object.entries(f).filter(([k, v]) => k !== "name" && v !== "" && v !== 0 && v !== null);
      if (entries.length) {
        await db
          .prepare(`UPDATE comics SET ${entries.map(([k]) => `${k} = ?`).join(", ")} WHERE id = ?`)
          .bind(...entries.map(([, v]) => v), id)
          .run();
      }
    }
  } else {
    const cols = Object.keys(f);
    const res = await db
      .prepare(`INSERT INTO comics (${cols.join(", ")}) VALUES (${placeholders(cols.length)})`)
      .bind(...Object.values(f))
      .run();
    id = Number(res.meta.last_row_id);
  }
  await upsertUserComic(db, user.userId, id, uf).run();
  return c.json(await comicById(c, id), existing ? 200 : 201);
});

comics.put("/comics/:id{[0-9]+}", requireAuth, async (c) => {
  const id = int(c.req.param("id"));
  const body = await readJson(c);
  const db = c.env.DB;
  const user = c.get("user")!;
  if (!(await db.prepare("SELECT id FROM comics WHERE id = ?").bind(id).first())) return c.json({ message: "Çizgi roman bulunamadı" }, 404);
  const uf = userFields(body);
  if (typeof uf === "string") return c.json({ message: uf }, 400);

  if (user.isAdmin && field(body, "name") !== undefined) {
    const f = catalogFields(body);
    if (!f.name) return c.json({ message: "Çizgi roman adı boş olamaz" }, 400);
    const cols = Object.keys(f);
    await db
      .prepare(`UPDATE comics SET ${cols.map((k) => `${k} = ?`).join(", ")} WHERE id = ?`)
      .bind(...Object.values(f), id)
      .run();
  }
  await upsertUserComic(db, user.userId, id, uf).run();
  return c.json(await comicById(c, id));
});

comics.delete("/comics/:id{[0-9]+}/mine", requireAuth, async (c) => {
  await c.env.DB.prepare("DELETE FROM user_comics WHERE user_id = ? AND comic_id = ?").bind(c.get("user")!.userId, int(c.req.param("id"))).run();
  return c.json({ message: "OK" });
});

comics.delete("/comics/:id{[0-9]+}", requireAdmin, async (c) => {
  await c.env.DB.prepare("DELETE FROM comics WHERE id = ?").bind(int(c.req.param("id"))).run();
  return c.json({ message: "OK" });
});

comics.put("/comics/:id{[0-9]+}/progress", requireAuth, async (c) => {
  const id = int(c.req.param("id"));
  const issue = Math.floor(num(field(await readJson(c), "issuesRead")));
  if (issue < 1) return c.json({ message: "Geçersiz sayı" }, 400);
  const db = c.env.DB;
  const item = await db.prepare("SELECT total_issues FROM comics WHERE id = ?").bind(id).first<{ total_issues: number }>();
  if (!item) return c.json({ message: "Çizgi roman bulunamadı" }, 404);
  const userId = c.get("user")!.userId;
  const done = item.total_issues > 0 && issue >= item.total_issues;
  await db
    .prepare(
      `INSERT INTO user_comics (user_id, comic_id, issues_read, read_status) VALUES (?, ?, ?, ?)
       ON CONFLICT (user_id, comic_id) DO UPDATE SET
         issues_read = MAX(issues_read, excluded.issues_read),
         read_status = CASE
           WHEN ? AND read_status IN ('', 'READING', 'PLANNING', 'PAUSED') THEN 'COMPLETED'
           WHEN read_status IN ('', 'PLANNING') THEN 'READING'
           ELSE read_status END,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`
    )
    .bind(userId, id, issue, done ? "COMPLETED" : "READING", done ? 1 : 0)
    .run();
  return c.json(await comicById(c, id));
});

// ---- Issues (library metadata only) ----

comics.get("/comics/:id{[0-9]+}/issues", requireAuth, async (c) => {
  const user = c.get("user")!;
  const { results } = await c.env.DB.prepare(
    `SELECT * FROM comic_issue WHERE comic_id = ? AND (uploaded_by = ? OR ?)
     ORDER BY number ASC, lang ASC, id ASC`
  )
    .bind(int(c.req.param("id")), user.userId, user.isAdmin ? 1 : 0)
    .all<IssueRow>();
  return c.json(results.map(toIssue));
});

comics.get("/comics/issues/:iid{[0-9]+}", requireAuth, async (c) => {
  const ch = await issueById(c, int(c.req.param("iid")));
  const user = c.get("user")!;
  if (!ch || (ch.uploaded_by !== user.userId && !user.isAdmin)) return c.json({ message: "Sayı bulunamadı" }, 404);
  return c.json(toIssue(ch));
});

comics.post("/comics/:id{[0-9]+}/issues", requireAuth, async (c) => {
  const comicId = int(c.req.param("id"));
  const body = await readJson(c);
  const user = c.get("user")!;
  const filePath = str(field(body, "filePath")).trim().normalize("NFC");
  const lang = str(field(body, "lang")) || "";
  const source = str(field(body, "source")) || "upload";
  if (!validFilePath(filePath)) return c.json({ message: "Geçersiz dosya yolu (ör. '<Seri>/<Sayı>.cbr')" }, 400);
  if (lang && !LANG_RE.test(lang)) return c.json({ message: "Geçersiz dil" }, 400);
  if (!SOURCE_RE.test(source)) return c.json({ message: "Geçersiz kaynak" }, 400);
  const db = c.env.DB;
  if (!(await db.prepare("SELECT id FROM comics WHERE id = ?").bind(comicId).first())) return c.json({ message: "Çizgi roman bulunamadı" }, 404);

  const existing = await db
    .prepare("SELECT * FROM comic_issue WHERE comic_id = ? AND file_path = ? AND uploaded_by = ?")
    .bind(comicId, filePath, user.userId)
    .first<IssueRow>();

  const values = [
    num(field(body, "number")),
    str(field(body, "volume")) || null,
    str(field(body, "title")).slice(0, 300),
    Math.max(0, int(field(body, "pageCount"))),
    lang,
    filePath,
  ];
  let id: number;
  if (existing) {
    id = existing.id;
    await db
      .prepare("UPDATE comic_issue SET number = ?, volume = ?, title = ?, page_count = ?, lang = ?, file_path = ? WHERE id = ?")
      .bind(...values, id)
      .run();
  } else {
    const res = await db
      .prepare(
        `INSERT INTO comic_issue (comic_id, number, volume, title, page_count, lang, file_path, uploaded_by, source)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`
      )
      .bind(comicId, ...values, user.userId, source)
      .run();
    id = Number(res.meta.last_row_id);
  }
  return c.json(toIssue((await issueById(c, id))!), existing ? 200 : 201);
});

comics.post("/comics/library-sync", requireAuth, async (c) => {
  const body = await readJson(c);
  const user = c.get("user")!;
  const series = str(field(body, "series")).trim().normalize("NFC");
  const raw = field(body, "issues");
  if (!series || series.length > 300) return c.json({ message: "Seri adı geçersiz" }, 400);
  if (!Array.isArray(raw) || raw.length > 5000) return c.json({ message: "issues geçersiz" }, 400);
  const items = (raw as Record<string, unknown>[])
    .map((it) => ({
      filePath: str(field(it, "filePath")).trim().normalize("NFC"),
      number: num(field(it, "number")),
      title: str(field(it, "title")).slice(0, 300),
    }))
    .filter((it) => validFilePath(it.filePath));
  const db = c.env.DB;

  const jsonName = str(field(body, "name")).trim().normalize("NFC").slice(0, 300);
  const publisher = str(field(body, "publisher")).trim().slice(0, 200);
  const writer = str(field(body, "writer")).trim().slice(0, 200);
  const year = Math.max(0, int(field(body, "year")));

  type Found = { id: number; name: string };
  const byName = (n: string) =>
    db.prepare("SELECT id, name FROM comics WHERE name = ? COLLATE NOCASE LIMIT 1").bind(n).first<Found>();
  let comic = (await byName(series)) || (jsonName && jsonName !== series ? await byName(jsonName) : null);
  let created = false;
  if (!comic) {
    const name = jsonName || series;
    const res = await db
      .prepare("INSERT INTO comics (name, publisher, writer, year) VALUES (?, ?, ?, ?)")
      .bind(name, publisher, writer, year)
      .run();
    comic = { id: Number(res.meta.last_row_id), name };
    created = true;
  }
  const comicId = comic.id;

  const { results: existing } = await db
    .prepare("SELECT id, file_path, source FROM comic_issue WHERE comic_id = ? AND uploaded_by = ?")
    .bind(comicId, user.userId)
    .all<{ id: number; file_path: string; source: string }>();
  const byPath = new Map(existing.map((r) => [r.file_path, r.id]));
  const stmts: D1PreparedStatement[] = [upsertUserComic(db, user.userId, comicId, {})];
  let added = 0;
  for (const it of items) {
    const id = byPath.get(it.filePath);
    if (id) {
      stmts.push(db.prepare("UPDATE comic_issue SET number = ?, title = ? WHERE id = ?").bind(it.number, it.title, id));
    } else {
      added++;
      stmts.push(
        db
          .prepare("INSERT INTO comic_issue (comic_id, number, title, source, file_path, uploaded_by, lang) VALUES (?, ?, ?, 'library', ?, ?, '')")
          .bind(comicId, it.number, it.title, it.filePath, user.userId)
      );
    }
  }
  let removed = 0;
  if (field(body, "prune") === true) {
    const keep = new Set(items.map((i) => i.filePath));
    for (const r of existing) {
      if (keep.has(r.file_path) || r.source !== "library") continue;
      removed++;
      stmts.push(db.prepare("DELETE FROM comic_issue WHERE id = ?").bind(r.id));
    }
  }
  for (let i = 0; i < stmts.length; i += 100) await db.batch(stmts.slice(i, i + 100));
  return c.json({ comicId, comicName: comic.name, created, added, updated: items.length - added, removed, skipped: raw.length - items.length });
});

comics.delete("/comics/issues/:iid{[0-9]+}", requireAuth, async (c) => {
  const ch = await issueById(c, int(c.req.param("iid")));
  const user = c.get("user")!;
  if (!ch) return c.json({ message: "Sayı bulunamadı" }, 404);
  if (!user.isAdmin && ch.uploaded_by !== user.userId) return c.json({ message: "Bu sayıyı silme yetkin yok" }, 403);
  await c.env.DB.prepare("DELETE FROM comic_issue WHERE id = ?").bind(ch.id).run();
  return c.json({ message: "OK" });
});

// ---- Comic Vine proxy (COMICVINE_API_KEY stays in the Worker) ----

const CV_BASE = "https://comicvine.gamespot.com/api";
const CV_HEADERS = { "User-Agent": "Kiroku/1.0 (+https://app.dogukankirali.com)", Accept: "application/json" };

const stripHtml = (s: string | null | undefined) =>
  (s ?? "").replace(/<[^>]+>/g, " ").replace(/&nbsp;/gi, " ").replace(/&amp;/gi, "&").replace(/&quot;/gi, '"').replace(/&#39;/gi, "'").replace(/\s+/g, " ").trim();

type CvVolume = {
  id: number;
  name?: string;
  start_year?: string | number | null;
  count_of_issues?: number | null;
  publisher?: { name?: string } | null;
  image?: { medium_url?: string; super_url?: string; small_url?: string } | null;
  deck?: string | null;
  description?: string | null;
  people?: { name?: string; count?: string }[] | null;
};

const toCvHit = (v: CvVolume) => ({
  id: v.id,
  name: v.name ?? "",
  year: int(v.start_year, 0),
  totalIssues: Math.max(0, int(v.count_of_issues, 0)),
  publisher: v.publisher?.name ?? "",
  cover: v.image?.super_url || v.image?.medium_url || v.image?.small_url || "",
  description: stripHtml(v.deck || v.description).slice(0, 1200),
});

comics.get("/comics/comicvine/search", requireAuth, async (c) => {
  const key = c.env.COMICVINE_API_KEY;
  if (!key) return c.json({ message: "Comic Vine API anahtarı ayarlanmamış (COMICVINE_API_KEY)" }, 503);
  const q = (c.req.query("q") ?? "").trim();
  if (q.length < 2) return c.json([]);
  const p = new URLSearchParams({
    api_key: key,
    format: "json",
    resources: "volume",
    query: q,
    limit: "15",
    field_list: "id,name,start_year,count_of_issues,publisher,image,deck",
  });
  const res = await fetch(`${CV_BASE}/search/?${p}`, { headers: CV_HEADERS });
  if (!res.ok) return c.json({ message: `Comic Vine hatası (${res.status})` }, 502);
  const data = (await res.json()) as { status_code?: number; error?: string; results?: CvVolume[] };
  if (data.status_code !== 1) return c.json({ message: data.error || "Comic Vine yanıt hatası" }, 502);
  return c.json((data.results ?? []).map(toCvHit));
});

comics.get("/comics/comicvine/volume/:vid{[0-9]+}", requireAuth, async (c) => {
  const key = c.env.COMICVINE_API_KEY;
  if (!key) return c.json({ message: "Comic Vine API anahtarı ayarlanmamış (COMICVINE_API_KEY)" }, 503);
  const p = new URLSearchParams({
    api_key: key,
    format: "json",
    field_list: "id,name,start_year,count_of_issues,publisher,image,deck,description,people",
  });
  const res = await fetch(`${CV_BASE}/volume/4050-${c.req.param("vid")}/?${p}`, { headers: CV_HEADERS });
  if (!res.ok) return c.json({ message: `Comic Vine hatası (${res.status})` }, 502);
  const data = (await res.json()) as { status_code?: number; error?: string; results?: CvVolume };
  if (data.status_code !== 1 || !data.results) return c.json({ message: data.error || "Bulunamadı" }, 404);
  const v = data.results;
  const creators = (v.people ?? []).slice(0, 6).map((x) => x.name).filter(Boolean).join(", ");
  return c.json({ ...toCvHit(v), description: stripHtml(v.description || v.deck).slice(0, 2000), creators });
});
