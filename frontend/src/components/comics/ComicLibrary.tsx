"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { useRouter } from "next/navigation";
import {
  Alert,
  Box,
  Button,
  Chip,
  IconButton,
  InputAdornment,
  LinearProgress,
  MenuItem,
  Pagination,
  Skeleton,
  Snackbar,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  TableSortLabel,
  TextField,
  ToggleButton,
  ToggleButtonGroup,
  Tooltip,
  Typography,
} from "@mui/material";
import { alpha } from "@mui/material/styles";
import SearchRoundedIcon from "@mui/icons-material/SearchRounded";
import GridViewRoundedIcon from "@mui/icons-material/GridViewRounded";
import TableRowsRoundedIcon from "@mui/icons-material/TableRowsRounded";
import AddRoundedIcon from "@mui/icons-material/AddRounded";
import SyncRoundedIcon from "@mui/icons-material/SyncRounded";
import EditRoundedIcon from "@mui/icons-material/EditRounded";
import BookmarkRoundedIcon from "@mui/icons-material/BookmarkRounded";
import BookmarkBorderRoundedIcon from "@mui/icons-material/BookmarkBorderRounded";
import StarRoundedIcon from "@mui/icons-material/StarRounded";
import ImportContactsOutlinedIcon from "@mui/icons-material/ImportContactsOutlined";
import FolderSyncRoundedIcon from "@mui/icons-material/FolderCopyOutlined";
import SortMenu from "../ui/SortMenu";
import { useAuth } from "../../contexts/AuthContext";
import { ComicService, ComicVineService, errorText, type Comic, type ComicQuery } from "../../Services/ComicService";
import { GenreChips } from "../Common/GenreChip";
import { palette } from "../../theme/customTheme";
import { useDelayedFlag } from "../../lib/useDelayedFlag";
import ComicEditorDialog from "./ComicEditorDialog";
import ComicLibrarySyncDialog from "./ComicLibrarySyncDialog";
import ComicVineSyncDialog, { type PendingComicMatch } from "./ComicVineSyncDialog";
import { COMIC_FORMAT_LABEL, PUB_STATUS_LABEL, READ_STATUS_COLOR, READ_STATUS_LABEL, progressText } from "./comicLabels";

type View = "grid" | "table";
type Toast = { severity: "success" | "error" | "info"; text: string } | null;

const VIEW_KEY = "kirokuComicView";
const PAGE_SIZE = 48;

function ReadStatusChip({ status }: { status: Comic["readStatus"] }) {
  if (!status) return null;
  const color = READ_STATUS_COLOR[status];
  return <Chip size="small" label={READ_STATUS_LABEL[status]} sx={{ height: 22, fontSize: "0.7rem", color, backgroundColor: alpha(color, 0.14) }} />;
}

function ComicCard({ c, onOpen, onEdit, onTogglePtr }: { c: Comic; onOpen: (c: Comic) => void; onEdit: (c: Comic) => void; onTogglePtr: (c: Comic) => void }) {
  const pct = c.totalIssues ? Math.min(100, (c.issuesRead / c.totalIssues) * 100) : 0;
  return (
    <Box sx={{ borderRadius: "14px", overflow: "hidden", backgroundColor: palette.surface, border: `1px solid ${alpha(palette.overlay, 0.06)}`, display: "flex", flexDirection: "column", "&:hover .card-actions": { opacity: 1 } }}>
      <Box onClick={() => onOpen(c)} sx={{ position: "relative", aspectRatio: "2 / 3", cursor: "pointer", backgroundColor: palette.surfaceRaised }}>
        {c.cover ? (
          <img src={c.cover} alt="" loading="lazy" style={{ width: "100%", height: "100%", objectFit: "cover", display: "block" }} />
        ) : (
          <Box sx={{ height: "100%", display: "grid", placeItems: "center", color: palette.textFaint }}><ImportContactsOutlinedIcon fontSize="large" /></Box>
        )}
        {c.score > 0 && (
          <Chip size="small" icon={<StarRoundedIcon sx={{ fontSize: "14px !important" }} />} label={c.score}
            sx={{ position: "absolute", top: 8, left: 8, height: 22, backgroundColor: alpha("#000", 0.65), color: "#fff" }} />
        )}
        <Box className="card-actions" sx={{ position: "absolute", top: 4, right: 4, display: "flex", opacity: { xs: 1, md: 0 }, transition: "opacity .15s" }}>
          <Tooltip title={c.planToRead ? "Okuma listesinden çıkar" : "Okuma listesine ekle"}>
            <IconButton size="small" onClick={(e) => { e.stopPropagation(); onTogglePtr(c); }} sx={{ color: "#fff", backgroundColor: alpha("#000", 0.55), mr: 0.5, "&:hover": { backgroundColor: alpha("#000", 0.75) } }}>
              {c.planToRead ? <BookmarkRoundedIcon fontSize="small" /> : <BookmarkBorderRoundedIcon fontSize="small" />}
            </IconButton>
          </Tooltip>
          <Tooltip title="Düzenle">
            <IconButton size="small" onClick={(e) => { e.stopPropagation(); onEdit(c); }} sx={{ color: "#fff", backgroundColor: alpha("#000", 0.55), "&:hover": { backgroundColor: alpha("#000", 0.75) } }}>
              <EditRoundedIcon fontSize="small" />
            </IconButton>
          </Tooltip>
        </Box>
        {pct > 0 && <LinearProgress variant="determinate" value={pct} sx={{ position: "absolute", left: 0, right: 0, bottom: 0, height: 4 }} />}
      </Box>
      <Box sx={{ p: 1.25, display: "flex", flexDirection: "column", gap: 0.5, flex: 1 }}>
        <Typography title={c.name} sx={{ fontWeight: 600, fontSize: "0.88rem", lineHeight: 1.25, display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>
          {c.name}
        </Typography>
        <Typography sx={{ fontSize: "0.72rem", color: palette.textMuted }}>
          {progressText(c.issuesRead, c.totalIssues)} sayı{c.publisher ? ` · ${c.publisher}` : ""}
        </Typography>
        <Box sx={{ mt: "auto" }}><ReadStatusChip status={c.readStatus} /></Box>
      </Box>
    </Box>
  );
}

const SORT_OPTIONS = [
  { value: "name", label: "Ad" },
  { value: "publisher", label: "Yayınevi" },
  { value: "year", label: "Yıl" },
  { value: "read-status", label: "Okuma durumu" },
  { value: "progress", label: "Okuma ilerlemesi" },
  { value: "score", label: "Puanım" },
  { value: "updated", label: "Son güncellenen" },
  { value: "added", label: "Son eklenen" },
];

const COLUMNS: { key: string; label: string; sort?: string; align?: "right" }[] = [
  { key: "name", label: "Ad", sort: "name" },
  { key: "publisher", label: "Yayınevi", sort: "publisher" },
  { key: "writer", label: "Yazar" },
  { key: "year", label: "Yıl", sort: "year", align: "right" },
  { key: "format", label: "Biçim" },
  { key: "readStatus", label: "Durumum", sort: "read-status" },
  { key: "progress", label: "Sayı", sort: "progress", align: "right" },
  { key: "score", label: "Puanım", sort: "score", align: "right" },
  { key: "genres", label: "Türler" },
];

const filterSx = { minWidth: { xs: 0, sm: 150 }, flex: { xs: "1 1 calc(50% - 4px)", sm: "0 0 auto" } };

export default function ComicLibrary() {
  const router = useRouter();
  const { isAdmin, isAuthenticated } = useAuth();
  const [view, setView] = useState<View>("grid");
  const [query, setQuery] = useState<ComicQuery>({ sort: "name", order: "asc", page: 1 });
  const [search, setSearch] = useState("");
  const [data, setData] = useState<Comic[]>([]);
  const [pages, setPages] = useState(0);
  const [total, setTotal] = useState(0);
  const [genres, setGenres] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const showSkeleton = useDelayedFlag(loading && !data.length);
  const [error, setError] = useState("");
  const [toast, setToast] = useState<Toast>(null);
  const [editing, setEditing] = useState<Comic | null | undefined>(undefined);
  const [librarySync, setLibrarySync] = useState(false);
  const [syncing, setSyncing] = useState<{ done: number; total: number } | null>(null);
  const [pendingMatches, setPendingMatches] = useState<PendingComicMatch[]>([]);

  useEffect(() => {
    try {
      const v = localStorage.getItem(VIEW_KEY);
      if (v === "grid" || v === "table") setView(v);
      if (new URLSearchParams(window.location.search).get("new") === "1") setEditing(null);
    } catch {}
  }, []);

  useEffect(() => {
    const t = setTimeout(() => setQuery((q) => (q.q === search ? q : { ...q, q: search, page: 1 })), 300);
    return () => clearTimeout(t);
  }, [search]);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await ComicService.list({ ...query, count: PAGE_SIZE });
      setData(res.data);
      setPages(res.pagination.pages);
      setTotal(res.pagination.total);
      setError("");
    } catch (e) {
      setError(`Çizgi roman listesi alınamadı: ${errorText(e)}`);
    } finally {
      setLoading(false);
    }
  }, [query]);

  useEffect(() => {
    if (isAuthenticated) load();
  }, [load, isAuthenticated]);

  useEffect(() => {
    if (isAuthenticated) ComicService.genres().then(setGenres).catch(() => {});
  }, [isAuthenticated]);

  const patch = (q: Partial<ComicQuery>) => setQuery((prev) => ({ ...prev, ...q, page: q.page ?? 1 }));
  const changeView = (v: View | null) => {
    if (!v) return;
    setView(v);
    try {
      localStorage.setItem(VIEW_KEY, v);
    } catch {}
  };

  const replace = (c: Comic) => setData((list) => list.map((x) => (x.id === c.id ? c : x)));

  const togglePtr = async (c: Comic) => {
    try {
      replace(await ComicService.update(c.id, { planToRead: !c.planToRead }));
    } catch (e) {
      setToast({ severity: "error", text: errorText(e) });
    }
  };

  // Admin: fill missing metadata/covers for all comics from Comic Vine
  const syncAll = async () => {
    try {
      const all: Comic[] = [];
      for (let page = 1; ; page++) {
        const res = await ComicService.list({ page, count: 500 });
        all.push(...res.data);
        if (page >= res.pagination.pages) break;
      }
      if (!all.length) return;
      setSyncing({ done: 0, total: all.length });
      let updated = 0;
      const queued: PendingComicMatch[] = [];
      for (const [i, c] of all.entries()) {
        try {
          const hits = await ComicVineService.search(c.name);
          if (hits.length > 3) {
            queued.push({ comic: c, hits });
          } else if (hits.length > 0) {
            const lower = c.name.trim().toLowerCase();
            const hit = hits.find((h) => h.name.trim().toLowerCase() === lower) ?? hits[0];
            const full = await ComicVineService.volume(hit.id).catch(() => hit);
            await ComicService.update(c.id, {
              name: c.name,
              publisher: c.publisher || full.publisher || "",
              writer: c.writer || full.creators || "",
              year: c.year || full.year || 0,
              totalIssues: c.totalIssues || full.totalIssues || 0,
              cover: c.cover || full.cover || "",
              description: c.description || full.description || "",
            });
            updated++;
          }
        } catch {
          // Skip failed item and continue syncing the rest
        }
        setSyncing({ done: i + 1, total: all.length });
        if (i < all.length - 1) await new Promise((r) => setTimeout(r, 700));
      }
      if (queued.length) {
        setPendingMatches(queued);
        setToast({ severity: "info", text: `${updated} otomatik güncellendi, ${queued.length} çizgi roman için seçim bekleniyor` });
      } else {
        setToast({ severity: "success", text: `Comic Vine Sync tamamlandı: ${updated}/${all.length} çizgi roman güncellendi` });
      }
      load();
    } catch (e) {
      setToast({ severity: "error", text: `Sync başarısız: ${errorText(e)}` });
    } finally {
      setSyncing(null);
    }
  };

  const open = (c: Comic) => router.push(`/comics/detail?id=${c.id}`);
  const sortLabel = (col: (typeof COLUMNS)[number]) =>
    col.sort ? (
      <TableSortLabel active={query.sort === col.sort} direction={query.sort === col.sort ? query.order : "asc"}
        onClick={() => patch({ sort: col.sort, order: query.sort === col.sort && query.order === "asc" ? "desc" : "asc" })}>
        {col.label}
      </TableSortLabel>
    ) : col.label;

  const genreOptions = useMemo(() => genres, [genres]);

  return (
    <Box>
      <Box sx={{ display: "flex", alignItems: "flex-end", justifyContent: "space-between", gap: 2, mb: 2, flexWrap: "wrap" }}>
        <Box>
          <Typography sx={{ fontSize: "1.35rem", fontWeight: 700, letterSpacing: "-0.015em" }}>Çizgi Roman</Typography>
          <Typography sx={{ fontSize: "0.8rem", color: palette.textMuted }}>{loading ? "Yükleniyor…" : `${total} çizgi roman`}</Typography>
        </Box>
        <Box sx={{ display: "flex", gap: 1, alignItems: "center", flexWrap: "wrap" }}>
          {isAdmin && (
            <Button variant="outlined" startIcon={<SyncRoundedIcon />} disabled={Boolean(syncing)} onClick={syncAll}>
              {syncing ? `Sync ${syncing.done}/${syncing.total}` : "Comic Vine Sync"}
            </Button>
          )}
          <Button variant="outlined" startIcon={<FolderSyncRoundedIcon />} onClick={() => setLibrarySync(true)}>Kütüphane sync</Button>
          <Button variant="contained" startIcon={<AddRoundedIcon />} onClick={() => setEditing(null)}>Çizgi roman ekle</Button>
          <ToggleButtonGroup size="small" exclusive value={view} onChange={(_, v) => changeView(v)}>
            <ToggleButton value="grid" aria-label="Izgara"><GridViewRoundedIcon fontSize="small" /></ToggleButton>
            <ToggleButton value="table" aria-label="Tablo"><TableRowsRoundedIcon fontSize="small" /></ToggleButton>
          </ToggleButtonGroup>
        </Box>
      </Box>

      <Box sx={{ display: "flex", gap: 1, flexWrap: "wrap", mb: 2 }}>
        <TextField size="small" placeholder="Ara" value={search} onChange={(e) => setSearch(e.target.value)} sx={{ minWidth: { xs: 0, sm: 200 }, flex: { xs: "1 1 100%", sm: "1 1 200px" } }}
          InputProps={{ startAdornment: <InputAdornment position="start"><SearchRoundedIcon fontSize="small" /></InputAdornment> }} />
        <TextField size="small" select label="Durumum" value={query.readStatus ?? ""} onChange={(e) => patch({ readStatus: e.target.value })} sx={filterSx}>
          <MenuItem value="">Hepsi</MenuItem>
          {Object.entries(READ_STATUS_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
          <MenuItem value="NONE">Durum yok</MenuItem>
        </TextField>
        <TextField size="small" select label="Yayın" value={query.status ?? ""} onChange={(e) => patch({ status: e.target.value })} sx={filterSx}>
          <MenuItem value="">Hepsi</MenuItem>
          {Object.entries(PUB_STATUS_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
        </TextField>
        <TextField size="small" select label="Biçim" value={query.format ?? ""} onChange={(e) => patch({ format: e.target.value })} sx={filterSx}>
          <MenuItem value="">Hepsi</MenuItem>
          {Object.entries(COMIC_FORMAT_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
        </TextField>
        <TextField size="small" select label="Tür" value={query.genres ?? []} onChange={(e) => patch({ genres: e.target.value as unknown as string[] })}
          SelectProps={{ multiple: true, renderValue: (v) => (v as string[]).join(", ") }} sx={{ ...filterSx, maxWidth: { sm: 260 } }}>
          {genreOptions.map((g) => <MenuItem key={g} value={g}>{g}</MenuItem>)}
        </TextField>
        <Chip label="Listemdekiler" variant={query.mine ? "filled" : "outlined"} color={query.mine ? "primary" : "default"} onClick={() => patch({ mine: !query.mine })} sx={{ alignSelf: "center" }} />
        <Chip label="Okunacaklar" variant={query.ptr ? "filled" : "outlined"} color={query.ptr ? "primary" : "default"} onClick={() => patch({ ptr: !query.ptr })} sx={{ alignSelf: "center" }} />
        <SortMenu options={SORT_OPTIONS} sort={query.sort ?? "name"} order={query.order ?? "asc"} onChange={(sort, order) => patch({ sort, order })} />
      </Box>

      {syncing && <LinearProgress variant="determinate" value={(syncing.done / Math.max(1, syncing.total)) * 100} sx={{ mb: 2 }} />}
      {error && <Alert severity="error" sx={{ mb: 2 }} action={<Button color="inherit" size="small" onClick={load}>Tekrar dene</Button>}>{error}</Alert>}
      {!isAuthenticated && <Alert severity="info" sx={{ mb: 2 }}>Çizgi roman listesini görmek için giriş yap.</Alert>}

      {loading && !data.length ? (
        <Box sx={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))", gap: 2 }}>
          {showSkeleton && Array.from({ length: 12 }).map((_, i) => <Skeleton key={i} variant="rounded" sx={{ aspectRatio: "2 / 3", height: "auto", borderRadius: "14px", bgcolor: alpha(palette.overlay, 0.04) }} />)}
        </Box>
      ) : !data.length && !error ? (
        <Box sx={{ textAlign: "center", py: 8, borderRadius: "16px", border: `1px dashed ${alpha(palette.overlay, 0.12)}` }}>
          <ImportContactsOutlinedIcon sx={{ fontSize: 44, color: palette.primary, mb: 1 }} />
          <Typography sx={{ fontWeight: 600, mb: 2 }}>Burada henüz çizgi roman yok</Typography>
          <Box sx={{ display: "flex", gap: 1, justifyContent: "center" }}>
            <Button variant="outlined" onClick={() => setLibrarySync(true)}>Kütüphane sync</Button>
            <Button variant="contained" onClick={() => setEditing(null)}>İlk çizgi romanı ekle</Button>
          </Box>
        </Box>
      ) : view === "grid" ? (
        <Box sx={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))", gap: 2, opacity: loading ? 0.6 : 1 }}>
          {data.map((c) => <ComicCard key={c.id} c={c} onOpen={open} onEdit={setEditing} onTogglePtr={togglePtr} />)}
        </Box>
      ) : (
        <Box sx={{ overflowX: "auto", borderRadius: "14px", border: `1px solid ${alpha(palette.overlay, 0.06)}`, opacity: loading ? 0.6 : 1 }}>
          <Table size="small">
            <TableHead>
              <TableRow>
                {COLUMNS.map((c) => <TableCell key={c.key} align={c.align}>{sortLabel(c)}</TableCell>)}
                <TableCell />
              </TableRow>
            </TableHead>
            <TableBody>
              {data.map((c) => (
                <TableRow key={c.id} hover sx={{ cursor: "pointer" }} onClick={() => open(c)}>
                  <TableCell sx={{ minWidth: 220 }}>
                    <Box sx={{ display: "flex", gap: 1.25, alignItems: "center" }}>
                      {c.cover && <img src={c.cover} alt="" loading="lazy" style={{ width: 32, height: 46, objectFit: "cover", borderRadius: 4 }} />}
                      <Typography sx={{ fontSize: "0.85rem", fontWeight: 600 }}>{c.name}</Typography>
                    </Box>
                  </TableCell>
                  <TableCell>{c.publisher || "—"}</TableCell>
                  <TableCell>{c.writer || "—"}</TableCell>
                  <TableCell align="right">{c.year || "—"}</TableCell>
                  <TableCell>{COMIC_FORMAT_LABEL[c.format] ?? (c.format || "—")}</TableCell>
                  <TableCell><ReadStatusChip status={c.readStatus} /></TableCell>
                  <TableCell align="right">{progressText(c.issuesRead, c.totalIssues)}</TableCell>
                  <TableCell align="right">{c.score || "—"}</TableCell>
                  <TableCell sx={{ minWidth: 180 }}><GenreChips genres={c.genres} max={3} justify="flex-start" /></TableCell>
                  <TableCell padding="checkbox" onClick={(e) => e.stopPropagation()}>
                    <Box sx={{ display: "flex" }}>
                      <IconButton size="small" onClick={() => togglePtr(c)}>{c.planToRead ? <BookmarkRoundedIcon fontSize="small" /> : <BookmarkBorderRoundedIcon fontSize="small" />}</IconButton>
                      <IconButton size="small" onClick={() => setEditing(c)}><EditRoundedIcon fontSize="small" /></IconButton>
                    </Box>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Box>
      )}

      {pages > 1 && (
        <Box sx={{ display: "flex", justifyContent: "center", mt: 3 }}>
          <Pagination count={pages} page={query.page ?? 1} onChange={(_, page) => patch({ page })} />
        </Box>
      )}

      <ComicEditorDialog
        open={editing !== undefined}
        comic={editing ?? null}
        isAdmin={isAdmin}
        onClose={() => setEditing(undefined)}
        onSaved={(c) => {
          setEditing(undefined);
          setToast({ severity: "success", text: `“${c.name}” kaydedildi` });
          load();
          ComicService.genres().then(setGenres).catch(() => {});
        }}
      />

      <ComicLibrarySyncDialog open={librarySync} onClose={() => setLibrarySync(false)} onDone={() => { load(); ComicService.genres().then(setGenres).catch(() => {}); }} />

      {pendingMatches.length > 0 && (
        <ComicVineSyncDialog
          items={pendingMatches}
          onClose={() => { setPendingMatches([]); load(); }}
          onSaved={(count) => {
            setPendingMatches([]);
            setToast({ severity: "success", text: `${count} çizgi roman onaylanarak güncellendi` });
            load();
          }}
        />
      )}

      <Snackbar open={Boolean(toast)} autoHideDuration={4000} onClose={() => setToast(null)} anchorOrigin={{ vertical: "bottom", horizontal: "right" }}>
        {toast ? <Alert onClose={() => setToast(null)} severity={toast.severity} variant="filled">{toast.text}</Alert> : undefined}
      </Snackbar>
    </Box>
  );
}
