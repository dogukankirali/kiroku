"use client";

import { stateGetJson, stateSetJson, stateSync } from "../../../lib/userState";
import { Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Alert, Box, Button, CircularProgress, IconButton, MenuItem, Select, Slider, ToggleButton, ToggleButtonGroup, Tooltip, Typography } from "@mui/material";
import CloseRoundedIcon from "@mui/icons-material/CloseRounded";
import NavigateBeforeRoundedIcon from "@mui/icons-material/NavigateBeforeRounded";
import NavigateNextRoundedIcon from "@mui/icons-material/NavigateNextRounded";
import ViewDayRoundedIcon from "@mui/icons-material/ViewDayRounded";
import AutoStoriesRoundedIcon from "@mui/icons-material/AutoStoriesRounded";
import SwapHorizRoundedIcon from "@mui/icons-material/SwapHorizRounded";
import FitScreenRoundedIcon from "@mui/icons-material/FitScreenRounded";
import { ComicIssueService, ComicService, errorText, type Comic, type ComicIssue } from "../../../Services/ComicService";
import { comicArchiveSource, preload, type PageSource } from "../../../lib/chapterPages";
import { LibraryError, canPickFolder, pickLocalFolder, readLibraryFile } from "../../../lib/library";
import { COMIC_ACCEPT, issueLabel } from "../../../components/comics/comicLabels";

type Mode = "vertical" | "paged";
type Fit = "width" | "height";
type Settings = { mode: Mode; rtl: boolean; fit: Fit };

const SETTINGS_KEY = "comic.settings";
const posKey = (issueId: number) => `comic.pos:${issueId}`;
const contKey = (comicId: number) => `comic.cont:${comicId}`;

let comicSync: Promise<void> | null = null;
const ensureSynced = () => (comicSync ??= Promise.race([stateSync("comic."), new Promise((r) => setTimeout(r, 1500))]).then(() => undefined));
const DEFAULTS: Settings = { mode: "paged", rtl: false, fit: "height" };

function PageImg({ src, i, fit, mode }: { src: PageSource; i: number; fit: Fit; mode: Mode }) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    setUrl(null);
    setFailed(false);
    src.get(i).then((u) => alive && setUrl(u)).catch(() => alive && setFailed(true));
    return () => { alive = false; };
  }, [src, i]);

  const style: React.CSSProperties =
    mode === "vertical"
      ? { width: fit === "width" ? "100%" : "auto", maxWidth: "100%", maxHeight: fit === "height" ? "100vh" : undefined, display: "block", margin: "0 auto" }
      : fit === "width"
        ? { width: "100%", height: "auto", display: "block", margin: "0 auto" }
        : { maxHeight: "100vh", maxWidth: "100%", display: "block", margin: "0 auto" };

  if (failed) return <Box sx={{ height: 300, display: "grid", placeItems: "center", color: "#999" }}>Sayfa {i + 1} yüklenemedi</Box>;
  if (!url) return <Box sx={{ height: mode === "vertical" ? 600 : "100vh", display: "grid", placeItems: "center" }}><CircularProgress size={28} /></Box>;
  return <img src={url} alt={`Sayfa ${i + 1}`} style={style} onError={() => setFailed(true)} draggable={false} />;
}

function Reader() {
  const params = useSearchParams();
  const router = useRouter();
  const comicId = Number(params.get("id"));
  const issueId = Number(params.get("ch"));

  const [settings, setSettings] = useState<Settings>(DEFAULTS);
  const [comic, setComic] = useState<Comic | null>(null);
  const [issues, setIssues] = useState<ComicIssue[]>([]);
  const [src, setSrc] = useState<PageSource | null>(null);
  const [pdfUrl, setPdfUrl] = useState<string | null>(null);
  const [page, setPage] = useState(0);
  const [ui, setUi] = useState(true);
  const [error, setError] = useState("");
  const [libError, setLibError] = useState<LibraryError | null>(null);
  const [retry, setRetry] = useState(0);
  const [finished, setFinished] = useState(false);
  const pageRefs = useRef<(HTMLDivElement | null)[]>([]);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const restored = useRef(false);

  useEffect(() => {
    ensureSynced().then(() => setSettings({ ...DEFAULTS, ...stateGetJson<Partial<Settings>>(SETTINGS_KEY, {}) }));
  }, []);
  const update = (s: Partial<Settings>) =>
    setSettings((prev) => {
      const next = { ...prev, ...s };
      stateSetJson(SETTINGS_KEY, next);
      return next;
    });

  useEffect(() => {
    if (!comicId) return;
    ComicService.get(comicId).then(setComic).catch((e) => setError(errorText(e)));
    ComicIssueService.list(comicId).then(setIssues).catch((e) => setError(errorText(e)));
  }, [comicId]);

  const issue = issues.find((c) => c.id === issueId) ?? null;

  const { prev, next } = useMemo(() => {
    if (!issue) return { prev: null, next: null };
    const list = [...issues].sort((a, b) => a.number - b.number || a.id - b.id);
    const idx = list.findIndex((c) => c.id === issue.id);
    return { prev: list[idx - 1] ?? null, next: list[idx + 1] ?? null };
  }, [issues, issue]);

  useEffect(() => {
    if (!issue) return;
    let alive = true;
    let created: PageSource | null = null;
    let createdPdf: string | null = null;
    setSrc(null);
    setPdfUrl(null);
    setFinished(false);
    restored.current = false;
    pageRefs.current = [];
    setLibError(null);
    setError("");

    const isPdf = /\.pdf$/i.test(issue.filePath);
    Promise.all([readLibraryFile(issue.filePath, "comics"), ensureSynced()])
      .then(async ([buf]) => {
        if (!alive) return;
        if (isPdf) {
          createdPdf = URL.createObjectURL(new Blob([buf], { type: "application/pdf" }));
          setPdfUrl(createdPdf);
          return;
        }
        const s = await comicArchiveSource(buf, issue.filePath.split("/").pop() || "issue.cbr");
        created = s;
        if (!alive) return s.dispose();
        setSrc(s);
        const saved = stateGetJson<{ page: number } | null>(posKey(issue.id), null)?.page ?? 0;
        setPage(Math.min(Math.max(0, saved), s.count - 1));
      })
      .catch((e) => {
        if (!alive) return;
        if (e instanceof LibraryError) setLibError(e);
        else setError(`Sayı açılamadı: ${errorText(e)}`);
      });
    return () => {
      alive = false;
      created?.dispose();
      if (createdPdf) URL.revokeObjectURL(createdPdf);
    };
  }, [issue, retry]);

  const openPickedFile = async (file: File | undefined) => {
    if (!file || !issue) return;
    try {
      const buf = await file.arrayBuffer();
      setLibError(null);
      setError("");
      if (/\.pdf$/i.test(file.name)) {
        setSrc((old) => { old?.dispose(); return null; });
        setPdfUrl((old) => { if (old) URL.revokeObjectURL(old); return URL.createObjectURL(new Blob([buf], { type: "application/pdf" })); });
        return;
      }
      const s = await comicArchiveSource(buf, file.name);
      setPdfUrl((old) => { if (old) URL.revokeObjectURL(old); return null; });
      setSrc((old) => { old?.dispose(); return s; });
      setPage(0);
    } catch (e) {
      setError(`Dosya açılamadı: ${errorText(e)}`);
    }
  };

  useEffect(() => {
    if (!src || !issue) return;
    const partial = page > 0 && page < src.count - 1;
    stateSetJson(posKey(issue.id), partial ? { page } : null);
    if (comic) {
      stateSetJson(
        contKey(comicId),
        partial ? { comicId, title: comic.name, cover: comic.cover, issueId: issue.id, number: issue.number, page, count: src.count, t: Date.now() } : null
      );
    }
    preload(src, page + 1, settings.mode === "paged" ? 3 : 4);
    if (page >= src.count - 1 && !finished) {
      setFinished(true);
      if (issue.number >= 1 && (comic?.issuesRead ?? 0) < Math.floor(issue.number)) {
        ComicService.saveProgress(comicId, Math.floor(issue.number)).then(setComic).catch(() => {});
      }
    }
  }, [page, src, issue, finished, comic, comicId, settings.mode]);

  useEffect(() => {
    if (!src || settings.mode !== "vertical") return;
    if (!restored.current) {
      restored.current = true;
      if (page > 0) setTimeout(() => pageRefs.current[page]?.scrollIntoView({ block: "start" }), 50);
    }
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setPage(Number((e.target as HTMLElement).dataset.page));
      },
      { rootMargin: "-45% 0px -45% 0px" }
    );
    pageRefs.current.forEach((el) => el && io.observe(el));
    return () => io.disconnect();
  }, [src, settings.mode]); // eslint-disable-line react-hooks/exhaustive-deps

  const goIssue = useCallback((c: ComicIssue | null) => c && router.push(`/comics/read?id=${comicId}&ch=${c.id}`), [router, comicId]);

  const step = useCallback(
    (dir: 1 | -1) => {
      if (!src) return;
      if (settings.mode === "vertical") {
        rootRef.current?.scrollBy({ top: dir * window.innerHeight * 0.85, behavior: "smooth" });
        return;
      }
      const target = page + dir;
      if (target >= src.count) return goIssue(next);
      if (target < 0) return goIssue(prev);
      setPage(target);
      rootRef.current?.scrollTo({ top: 0 });
    },
    [src, settings.mode, page, next, prev, goIssue]
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.closest("input, textarea, [role=combobox]")) return;
      const fwd = settings.rtl ? "ArrowLeft" : "ArrowRight";
      const back = settings.rtl ? "ArrowRight" : "ArrowLeft";
      if (e.key === fwd || e.key === "PageDown" || (e.key === " " && !e.shiftKey) || (settings.mode === "paged" && e.key === "ArrowDown")) {
        e.preventDefault();
        step(1);
      } else if (e.key === back || e.key === "PageUp" || (e.key === " " && e.shiftKey) || (settings.mode === "paged" && e.key === "ArrowUp")) {
        e.preventDefault();
        step(-1);
      } else if (e.key === "]" || e.key === "n") goIssue(next);
      else if (e.key === "[" || e.key === "p") goIssue(prev);
      else if (e.key === "Escape") router.push(`/comics/detail?id=${comicId}`);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [settings, step, goIssue, next, prev, router, comicId]);

  const onTap = (e: React.MouseEvent) => {
    if (pdfUrl) return;
    const x = e.clientX / window.innerWidth;
    if (settings.mode === "vertical" || (x > 0.33 && x < 0.67)) return setUi((u) => !u);
    const right = x >= 0.67;
    step(right !== settings.rtl ? 1 : -1);
  };

  if (!comicId || !issueId) return <Alert severity="error">Geçersiz bağlantı</Alert>;
  if (error) return <Alert severity="error" action={<Button component={Link} href={`/comics/detail?id=${comicId}`} color="inherit">Geri</Button>}>{error}</Alert>;

  const bar = { position: "fixed" as const, left: 0, right: 0, zIndex: 1301, px: { xs: 1, md: 2 }, py: 0.75, display: "flex", alignItems: "center", gap: 1, background: "rgba(10,10,12,0.88)", backdropFilter: "blur(8px)", color: "#eee", transition: "transform .2s" };

  return (
    <Box sx={{ position: "fixed", inset: 0, zIndex: 1300, backgroundColor: "#0a0a0c", overflowY: "auto" }} ref={rootRef}>
      <Box sx={{ ...bar, top: 0, transform: ui ? "none" : "translateY(-100%)" }}>
        <Tooltip title="Kapat (Esc)"><IconButton component={Link} href={`/comics/detail?id=${comicId}`} sx={{ color: "inherit" }}><CloseRoundedIcon /></IconButton></Tooltip>
        <Box sx={{ minWidth: 0, flex: 1 }}>
          <Typography noWrap sx={{ fontSize: "0.85rem", fontWeight: 600 }}>{comic?.name}</Typography>
          {issue && (
            <Select variant="standard" size="small" value={issue.id} onChange={(e) => goIssue(issues.find((c) => c.id === Number(e.target.value)) ?? null)}
              sx={{ color: "inherit", fontSize: "0.75rem", maxWidth: "100%", "& .MuiSelect-icon": { color: "inherit" } }} MenuProps={{ sx: { zIndex: 1400 } }}>
              {issues.map((c) => <MenuItem key={c.id} value={c.id}>{issueLabel(c)}</MenuItem>)}
            </Select>
          )}
        </Box>
        {!pdfUrl && (
          <>
            <ToggleButtonGroup size="small" exclusive value={settings.mode} onChange={(_, v) => v && update({ mode: v })} sx={{ "& .MuiToggleButton-root": { color: "#bbb" } }}>
              <ToggleButton value="vertical"><Tooltip title="Dikey"><ViewDayRoundedIcon fontSize="small" /></Tooltip></ToggleButton>
              <ToggleButton value="paged"><Tooltip title="Sayfa sayfa"><AutoStoriesRoundedIcon fontSize="small" /></Tooltip></ToggleButton>
            </ToggleButtonGroup>
            <Tooltip title={settings.rtl ? "Sağdan sola" : "Soldan sağa"}>
              <IconButton onClick={() => update({ rtl: !settings.rtl })} sx={{ color: settings.rtl ? "primary.main" : "inherit" }}><SwapHorizRoundedIcon /></IconButton>
            </Tooltip>
            <Tooltip title={settings.fit === "width" ? "Genişliğe sığdır" : "Yüksekliğe sığdır"}>
              <IconButton onClick={() => update({ fit: settings.fit === "width" ? "height" : "width" })} sx={{ color: "inherit", transform: settings.fit === "height" ? "rotate(90deg)" : "none" }}><FitScreenRoundedIcon /></IconButton>
            </Tooltip>
          </>
        )}
        {pdfUrl && issue && issue.number >= 1 && (
          <Button size="small" variant="contained" onClick={() => ComicService.saveProgress(comicId, Math.floor(issue.number)).then(setComic).catch(() => {})}>
            Okundu olarak işaretle
          </Button>
        )}
      </Box>

      <Box onClick={onTap} sx={{ minHeight: "100vh", maxWidth: settings.mode === "vertical" && settings.fit === "width" && !pdfUrl ? 900 : "none", mx: "auto" }}>
        {libError ? (
          <Box onClick={(e) => e.stopPropagation()} sx={{ height: "100vh", display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", gap: 1.5, color: "#ddd", px: 2, textAlign: "center" }}>
            <Typography>{libError.message}</Typography>
            {issue?.filePath && <Typography sx={{ fontSize: "0.75rem", color: "#888" }}>{issue.filePath}</Typography>}
            <Box sx={{ display: "flex", gap: 1, flexWrap: "wrap", justifyContent: "center" }}>
              {canPickFolder() && <Button variant="outlined" onClick={() => pickLocalFolder("comics").then(() => setRetry((r) => r + 1)).catch(() => {})}>Kütüphane klasörünü seç</Button>}
              <Button variant="contained" component="label">
                Dosya seç
                <input hidden type="file" accept={COMIC_ACCEPT} onChange={(e) => openPickedFile(e.target.files?.[0])} />
              </Button>
              <Button component={Link} href={`/comics/detail?id=${comicId}`}>Kütüphane ayarları</Button>
            </Box>
          </Box>
        ) : pdfUrl ? (
          <Box component="iframe" src={pdfUrl} title={comic?.name ?? "PDF"} sx={{ width: "100%", height: "100vh", border: 0, pt: 6 }} />
        ) : !src ? (
          <Box sx={{ height: "100vh", display: "grid", placeItems: "center" }}><CircularProgress /></Box>
        ) : settings.mode === "vertical" ? (
          <>
            {Array.from({ length: src.count }, (_, i) => (
              <div key={i} data-page={i} ref={(el) => { pageRefs.current[i] = el; }}>
                {Math.abs(i - page) <= 6 || i < 2 ? <PageImg src={src} i={i} fit={settings.fit} mode="vertical" /> : <Box sx={{ height: 900 }} />}
              </div>
            ))}
            <Box onClick={(e) => e.stopPropagation()} sx={{ py: 8, display: "flex", flexDirection: "column", alignItems: "center", gap: 1.5, color: "#ddd" }}>
              <Typography sx={{ fontWeight: 600 }}>Sayı sonu</Typography>
              <Box sx={{ display: "flex", gap: 1 }}>
                {prev && <Button variant="outlined" onClick={() => goIssue(prev)}>Önceki: {prev.number}</Button>}
                {next ? <Button variant="contained" onClick={() => goIssue(next)}>Sonraki: {next.number}</Button> : <Button component={Link} href={`/comics/detail?id=${comicId}`} variant="contained">Seriye dön</Button>}
              </Box>
            </Box>
          </>
        ) : (
          <Box sx={{ minHeight: "100vh", display: "flex", alignItems: "center", justifyContent: "center", userSelect: "none" }}>
            <PageImg src={src} i={page} fit={settings.fit} mode="paged" />
          </Box>
        )}
      </Box>

      {src && (
        <Box sx={{ ...bar, bottom: 0, transform: ui ? "none" : "translateY(100%)", flexDirection: settings.rtl ? "row-reverse" : "row" }}>
          <Tooltip title="Önceki sayı ([)"><span><IconButton disabled={!prev} onClick={() => goIssue(prev)} sx={{ color: "inherit" }}>{settings.rtl ? <NavigateNextRoundedIcon /> : <NavigateBeforeRoundedIcon />}</IconButton></span></Tooltip>
          <Slider size="small" min={0} max={Math.max(0, src.count - 1)} value={page}
            onChange={(_, v) => {
              const p = v as number;
              setPage(p);
              if (settings.mode === "vertical") pageRefs.current[p]?.scrollIntoView({ block: "start" });
            }}
            sx={{ flex: 1, mx: 1, transform: settings.rtl ? "scaleX(-1)" : "none" }} />
          <Typography sx={{ fontSize: "0.75rem", minWidth: 56, textAlign: "center" }}>{page + 1} / {src.count}</Typography>
          <Tooltip title="Sonraki sayı (])"><span><IconButton disabled={!next} onClick={() => goIssue(next)} sx={{ color: "inherit" }}>{settings.rtl ? <NavigateBeforeRoundedIcon /> : <NavigateNextRoundedIcon />}</IconButton></span></Tooltip>
        </Box>
      )}
    </Box>
  );
}

export default function ComicReaderPage() {
  return (
    <Suspense fallback={<Box sx={{ height: "100vh", display: "grid", placeItems: "center" }}><CircularProgress /></Box>}>
      <Reader />
    </Suspense>
  );
}
