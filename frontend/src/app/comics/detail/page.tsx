"use client";

import { Suspense, useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Alert, Box, Button, Chip, IconButton, LinearProgress, Skeleton, ToggleButton, ToggleButtonGroup, Tooltip, Typography } from "@mui/material";
import { alpha } from "@mui/material/styles";
import ArrowBackRoundedIcon from "@mui/icons-material/ArrowBackRounded";
import EditRoundedIcon from "@mui/icons-material/EditRounded";
import DeleteOutlineRoundedIcon from "@mui/icons-material/DeleteOutlineRounded";
import CloudDoneOutlinedIcon from "@mui/icons-material/CloudDoneOutlined";
import { useAuth } from "../../../contexts/AuthContext";
import { ComicIssueService, ComicService, errorText, type Comic, type ComicIssue } from "../../../Services/ComicService";
import { GenreChips } from "../../../components/Common/GenreChip";
import ComicEditorDialog from "../../../components/comics/ComicEditorDialog";
import { ComicIssueForm, ComicLibrarySettings } from "../../../components/comics/ComicSourcesPanel";
import { COMIC_FORMAT_LABEL, issueLabel, PUB_STATUS_LABEL, READ_STATUS_COLOR, READ_STATUS_LABEL, progressText } from "../../../components/comics/comicLabels";
import { palette } from "../../../theme/customTheme";

const card = { p: { xs: 2, md: 2.5 }, borderRadius: "16px", backgroundColor: palette.surface, border: `1px solid ${alpha(palette.overlay, 0.06)}` };

function ComicDetail() {
  const id = Number(useSearchParams().get("id"));
  const { isAdmin, isAuthenticated } = useAuth();
  const [comic, setComic] = useState<Comic | null>(null);
  const [issues, setIssues] = useState<ComicIssue[]>([]);
  const [lang, setLang] = useState<string>("all");
  const [error, setError] = useState("");
  const [editing, setEditing] = useState(false);

  const loadIssues = useCallback(() => {
    ComicIssueService.list(id).then(setIssues).catch((e) => setError(errorText(e)));
  }, [id]);

  useEffect(() => {
    if (!id || !isAuthenticated) return;
    ComicService.get(id).then(setComic).catch((e) => setError(errorText(e)));
    loadIssues();
  }, [id, isAuthenticated, loadIssues]);

  const langs = useMemo(() => [...new Set(issues.map((c) => c.lang).filter(Boolean))].sort(), [issues]);
  const visible = lang === "all" ? issues : issues.filter((c) => c.lang === lang);
  const next = useMemo(() => {
    if (!comic) return null;
    return visible.find((c) => c.number > comic.issuesRead) ?? null;
  }, [visible, comic]);

  const remove = async (ch: ComicIssue) => {
    if (!confirm(`${issueLabel(ch)} silinsin mi?`)) return;
    try {
      await ComicIssueService.remove(ch.id);
      loadIssues();
    } catch (e) {
      setError(errorText(e));
    }
  };

  if (!id) return <Alert severity="error">Geçersiz çizgi roman</Alert>;
  if (error && !comic) return <Alert severity="error">{error}</Alert>;
  if (!comic) return <Skeleton variant="rounded" height={320} sx={{ borderRadius: "16px" }} />;

  const color = comic.readStatus ? READ_STATUS_COLOR[comic.readStatus] : palette.textMuted;

  return (
    <Box sx={{ maxWidth: 1100, mx: "auto", display: "flex", flexDirection: "column", gap: 2 }}>
      <Box>
        <Button component={Link} href="/comics" startIcon={<ArrowBackRoundedIcon />} size="small">Çizgi Roman</Button>
      </Box>
      {error && <Alert severity="error" onClose={() => setError("")}>{error}</Alert>}

      <Box sx={{ ...card, display: "flex", gap: 2.5, flexDirection: { xs: "column", sm: "row" } }}>
        {comic.cover && <img src={comic.cover} alt="" style={{ width: 180, borderRadius: 12, alignSelf: "flex-start", objectFit: "cover" }} />}
        <Box sx={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", gap: 1 }}>
          <Box sx={{ display: "flex", alignItems: "flex-start", gap: 1 }}>
            <Box sx={{ flex: 1 }}>
              <Typography sx={{ fontSize: "1.5rem", fontWeight: 700, lineHeight: 1.2 }}>{comic.name}</Typography>
              {(comic.publisher || comic.year > 0) && (
                <Typography sx={{ color: palette.textMuted, fontSize: "0.9rem" }}>
                  {[comic.publisher, comic.year || null].filter(Boolean).join(" · ")}
                </Typography>
              )}
              {(comic.writer || comic.artist) && (
                <Typography sx={{ color: palette.textMuted, fontSize: "0.82rem" }}>
                  {[comic.writer && `Yazar: ${comic.writer}`, comic.artist && `Çizer: ${comic.artist}`].filter(Boolean).join(" · ")}
                </Typography>
              )}
            </Box>
            <Tooltip title="Düzenle"><IconButton onClick={() => setEditing(true)}><EditRoundedIcon /></IconButton></Tooltip>
          </Box>
          <Box sx={{ display: "flex", gap: 0.75, flexWrap: "wrap" }}>
            {comic.readStatus && <Chip size="small" label={READ_STATUS_LABEL[comic.readStatus]} sx={{ color, backgroundColor: alpha(color, 0.14) }} />}
            {comic.seriesName && <Chip size="small" variant="outlined" label={`Seri: ${comic.seriesName}`} />}
            {comic.format && <Chip size="small" label={COMIC_FORMAT_LABEL[comic.format] ?? comic.format} />}
            {comic.status && <Chip size="small" label={PUB_STATUS_LABEL[comic.status] ?? comic.status} />}
            {comic.score > 0 && <Chip size="small" color="primary" label={`Puanım ${comic.score}`} />}
          </Box>
          <Box sx={{ maxWidth: 420 }}>
            <Typography sx={{ fontSize: "0.8rem", color: palette.textMuted }}>
              {progressText(comic.issuesRead, comic.totalIssues)} sayı
            </Typography>
            {comic.totalIssues > 0 && <LinearProgress variant="determinate" value={Math.min(100, (comic.issuesRead / comic.totalIssues) * 100)} sx={{ height: 5, borderRadius: 3, mt: 0.5 }} />}
          </Box>
          <GenreChips genres={comic.genres} justify="flex-start" />
          {comic.description && <Typography sx={{ fontSize: "0.88rem", whiteSpace: "pre-line", color: palette.textMuted, maxHeight: 220, overflowY: "auto" }}>{comic.description}</Typography>}
          {next && (
            <Box>
              <Button variant="contained" component={Link} href={`/comics/read?id=${comic.id}&ch=${next.id}`}>
                {comic.issuesRead > 0 ? "Devam et" : "Okumaya başla"}: Sayı {next.number}
              </Button>
            </Box>
          )}
        </Box>
      </Box>

      <Box sx={card}>
        <Box sx={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 1, mb: 1.5, flexWrap: "wrap" }}>
          <Typography sx={{ fontWeight: 600 }}>Sayılar ({visible.length})</Typography>
          {langs.length > 1 && (
            <ToggleButtonGroup size="small" exclusive value={lang} onChange={(_, v) => v && setLang(v)}>
              <ToggleButton value="all">Hepsi</ToggleButton>
              {langs.map((l) => <ToggleButton key={l} value={l}>{l.toUpperCase()}</ToggleButton>)}
            </ToggleButtonGroup>
          )}
        </Box>
        {!visible.length ? (
          <Typography sx={{ fontSize: "0.85rem", color: palette.textMuted }}>
            Henüz sayı yok. Aşağıdan kütüphanendeki CBR, CBZ, CB7, CBT veya PDF dosyalarını ekleyebilirsin.
          </Typography>
        ) : (
          <Box sx={{ display: "flex", flexDirection: "column", maxHeight: 520, overflowY: "auto" }}>
            {visible.map((ch) => {
              const read = ch.number <= comic.issuesRead;
              const ext = ch.filePath.split(".").pop()?.toUpperCase() ?? "";
              return (
                <Box key={ch.id} sx={{ display: "flex", alignItems: "center", gap: 1, px: 1, py: 0.75, borderRadius: "8px", "&:hover": { backgroundColor: palette.surfaceRaised } }}>
                  <Box component={Link} href={`/comics/read?id=${comic.id}&ch=${ch.id}`} sx={{ flex: 1, minWidth: 0, textDecoration: "none", color: read ? palette.textMuted : palette.text }}>
                    <Typography noWrap sx={{ fontSize: "0.88rem", fontWeight: read ? 400 : 600 }}>{issueLabel(ch)}</Typography>
                    <Typography noWrap sx={{ fontSize: "0.7rem", color: palette.textFaint }}>
                      {[ext, ch.lang.toUpperCase(), ch.pageCount ? `${ch.pageCount} sayfa` : ""].filter(Boolean).join(" · ")}
                    </Typography>
                  </Box>
                  <Tooltip title={`Kütüphanemde: ${ch.filePath}`}><CloudDoneOutlinedIcon sx={{ fontSize: 18, color: palette.textMuted }} /></Tooltip>
                  <IconButton size="small" onClick={() => remove(ch)}><DeleteOutlineRoundedIcon fontSize="small" /></IconButton>
                </Box>
              );
            })}
          </Box>
        )}
      </Box>

      <Box sx={{ ...card, display: "grid", gridTemplateColumns: { xs: "1fr", md: "1fr 1fr" }, gap: 3 }}>
        <ComicLibrarySettings />
        <ComicIssueForm comic={comic} nextNumber={Math.floor(Math.max(0, ...issues.map((c) => c.number))) + 1} onChanged={loadIssues} />
      </Box>

      <ComicEditorDialog open={editing} comic={comic} isAdmin={isAdmin} onClose={() => setEditing(false)} onSaved={(c) => { setComic(c); setEditing(false); }} />
    </Box>
  );
}

export default function ComicDetailPage() {
  return (
    <Suspense fallback={<Skeleton variant="rounded" height={320} sx={{ borderRadius: "16px" }} />}>
      <ComicDetail />
    </Suspense>
  );
}
