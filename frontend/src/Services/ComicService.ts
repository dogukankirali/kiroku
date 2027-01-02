import axios from "axios";
import { API_BASE } from "./http";

export type ReadStatus = "" | "READING" | "COMPLETED" | "PAUSED" | "DROPPED" | "PLANNING";

export interface Comic {
  id: number;
  name: string;
  publisher: string;
  writer: string;
  artist: string;
  year: number;
  status: string;
  format: string;
  totalIssues: number;
  genres: string[];
  description: string;
  cover: string;
  seriesName: string;
  score: number;
  readStatus: ReadStatus;
  issuesRead: number;
  planToRead: boolean;
  notes: string;
  startedAt: string;
  finishedAt: string;
  inMyList: boolean;
}

export type ComicInput = Partial<Omit<Comic, "id" | "inMyList">>;

export interface ComicQuery {
  q?: string;
  status?: string;
  format?: string;
  readStatus?: string;
  genres?: string[];
  ptr?: boolean;
  mine?: boolean;
  sort?: string;
  order?: "asc" | "desc";
  page?: number;
  count?: number;
}

export interface ComicPage {
  data: Comic[];
  pagination: { page: number; count: number; total: number; pages: number };
}

export interface ComicIssue {
  id: number;
  comicId: number;
  number: number;
  volume: string;
  title: string;
  source: string;
  pageCount: number;
  filePath: string;
  lang: string;
  publishedAt: string;
  createdAt: string;
}

export interface ComicIssueInput {
  filePath: string;
  number: number;
  volume?: string;
  title?: string;
  lang?: string;
  pageCount?: number;
  source?: string;
}

export interface ComicLibrarySyncResult {
  comicId: number;
  comicName: string;
  created: boolean;
  added: number;
  updated: number;
  removed: number;
  skipped: number;
}

const base = `${API_BASE}/comics`;

export const ComicService = {
  async list(q: ComicQuery): Promise<ComicPage> {
    const p = new URLSearchParams();
    if (q.q) p.set("q", q.q);
    if (q.status) p.set("status", q.status);
    if (q.format) p.set("format", q.format);
    if (q.readStatus) p.set("read-status", q.readStatus);
    for (const g of q.genres ?? []) p.append("genre", g);
    if (q.ptr) p.set("ptr", "1");
    if (q.mine) p.set("mine", "1");
    if (q.sort) p.set("sort", q.sort);
    if (q.order) p.set("order", q.order);
    p.set("page", String(q.page ?? 1));
    p.set("count", String(q.count ?? 48));
    return (await axios.get<ComicPage>(`${base}?${p}`)).data;
  },
  async get(id: number): Promise<Comic> {
    return (await axios.get<Comic>(`${base}/${id}`)).data;
  },
  async genres(): Promise<string[]> {
    return (await axios.get<string[]>(`${base}/genres`)).data;
  },
  async create(data: ComicInput): Promise<Comic> {
    return (await axios.post<Comic>(base, data)).data;
  },
  async update(id: number, data: ComicInput): Promise<Comic> {
    return (await axios.put<Comic>(`${base}/${id}`, data)).data;
  },
  async removeFromMine(id: number) {
    await axios.delete(`${base}/${id}/mine`);
  },
  async remove(id: number) {
    await axios.delete(`${base}/${id}`);
  },
  async saveProgress(id: number, issuesRead: number): Promise<Comic> {
    return (await axios.put<Comic>(`${base}/${id}/progress`, { issuesRead })).data;
  },
};

export const ComicIssueService = {
  async list(comicId: number): Promise<ComicIssue[]> {
    return (await axios.get<ComicIssue[]>(`${base}/${comicId}/issues`)).data;
  },
  async get(id: number): Promise<ComicIssue> {
    return (await axios.get<ComicIssue>(`${base}/issues/${id}`)).data;
  },
  async librarySync(data: {
    series: string;
    name?: string;
    publisher?: string;
    writer?: string;
    year?: number;
    issues: { filePath: string; number: number; title: string }[];
    prune?: boolean;
  }): Promise<ComicLibrarySyncResult> {
    return (await axios.post<ComicLibrarySyncResult>(`${base}/library-sync`, data)).data;
  },
  async register(comicId: number, data: ComicIssueInput): Promise<ComicIssue> {
    return (await axios.post<ComicIssue>(`${base}/${comicId}/issues`, data)).data;
  },
  async remove(issueId: number) {
    await axios.delete(`${base}/issues/${issueId}`);
  },
};

export interface ComicVineHit {
  id: number;
  name: string;
  year: number;
  totalIssues: number;
  publisher: string;
  cover: string;
  description: string;
  creators?: string;
}

export const ComicVineService = {
  async search(q: string, signal?: AbortSignal): Promise<ComicVineHit[]> {
    return (await axios.get<ComicVineHit[]>(`${base}/comicvine/search?q=${encodeURIComponent(q)}`, { signal })).data;
  },
  async volume(id: number): Promise<ComicVineHit> {
    return (await axios.get<ComicVineHit>(`${base}/comicvine/volume/${id}`)).data;
  },
};

export const errorText = (e: unknown) =>
  (e as { response?: { data?: { message?: string; error?: string } } })?.response?.data?.message ??
  (e as { response?: { data?: { error?: string } } })?.response?.data?.error ??
  (e as Error)?.message ??
  "Bilinmeyen hata";
