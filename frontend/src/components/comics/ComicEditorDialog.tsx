"use client";

import { useEffect, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Checkbox,
  CircularProgress,
  Collapse,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  FormControlLabel,
  MenuItem,
  TextField,
  Typography,
} from "@mui/material";
import { alpha } from "@mui/material/styles";
import { ComicService, ComicVineService, errorText, type Comic, type ComicInput, type ComicVineHit } from "../../Services/ComicService";
import { palette } from "../../theme/customTheme";
import { COMIC_FORMAT_LABEL, PUB_STATUS_LABEL, READ_STATUS_LABEL } from "./comicLabels";

type Props = {
  open: boolean;
  comic: Comic | null;
  isAdmin: boolean;
  onClose: () => void;
  onSaved: (c: Comic) => void;
};

const EMPTY: ComicInput = {
  name: "",
  publisher: "",
  writer: "",
  artist: "",
  year: 0,
  status: "",
  format: "SERIES",
  totalIssues: 0,
  genres: [],
  description: "",
  cover: "",
  seriesName: "",
  score: 0,
  readStatus: "",
  issuesRead: 0,
  planToRead: false,
  notes: "",
  startedAt: "",
  finishedAt: "",
};

export default function ComicEditorDialog({ open, comic, isAdmin, onClose, onSaved }: Props) {
  const isNew = comic === null;
  const [form, setForm] = useState<ComicInput>(EMPTY);
  const [search, setSearch] = useState("");
  const [results, setResults] = useState<ComicVineHit[]>([]);
  const [searching, setSearching] = useState(false);
  const [picked, setPicked] = useState(false);
  const [showCatalog, setShowCatalog] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!open) return;
    setForm(comic ? { ...comic } : EMPTY);
    setPicked(!isNew);
    setShowCatalog(false);
    setResults([]);
    setSearch(comic?.name ?? "");
    setError("");
  }, [open, comic, isNew]);

  useEffect(() => {
    if (!open || picked || search.trim().length < 2) return;
    const ctrl = new AbortController();
    const t = setTimeout(async () => {
      setSearching(true);
      try {
        setResults(await ComicVineService.search(search.trim(), ctrl.signal));
        setError("");
      } catch (e) {
        if (!ctrl.signal.aborted) setError(`Comic Vine araması başarısız: ${errorText(e)}`);
      } finally {
        setSearching(false);
      }
    }, 450);
    return () => {
      clearTimeout(t);
      ctrl.abort();
    };
  }, [open, search, picked]);

  const set = <K extends keyof ComicInput>(k: K, v: ComicInput[K]) => setForm((f) => ({ ...f, [k]: v }));

  const applyHit = async (hit: ComicVineHit) => {
    setForm((f) => ({
      ...f,
      name: hit.name || f.name,
      publisher: hit.publisher || f.publisher,
      year: hit.year || f.year,
      totalIssues: hit.totalIssues || f.totalIssues,
      cover: hit.cover || f.cover,
      description: hit.description || f.description,
    }));
    setPicked(true);
    try {
      const full = await ComicVineService.volume(hit.id);
      setForm((f) => ({
        ...f,
        description: full.description || f.description,
        writer: f.writer || full.creators || "",
      }));
    } catch {
      // Search hit fields are already filled
    }
  };

  const save = async () => {
    if (!form.name?.trim()) return setError("Ad boş olamaz");
    setSaving(true);
    try {
      const payload: ComicInput = { ...form };
      if (!isNew && !isAdmin) {
        for (const k of ["name", "publisher", "writer", "artist", "year", "status", "format", "totalIssues", "genres", "description", "cover", "seriesName"] as const) {
          delete payload[k];
        }
      }
      onSaved(isNew ? await ComicService.create(payload) : await ComicService.update(comic!.id, payload));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const catalog = (
    <Box sx={{ display: "grid", gridTemplateColumns: { xs: "1fr", sm: "1fr 1fr" }, gap: 1.5 }}>
      <TextField label="Ad" value={form.name ?? ""} onChange={(e) => set("name", e.target.value)} required sx={{ gridColumn: { sm: "1 / -1" } }} />
      <TextField label="Yayınevi" value={form.publisher ?? ""} onChange={(e) => set("publisher", e.target.value)} />
      <TextField label="Seri" value={form.seriesName ?? ""} onChange={(e) => set("seriesName", e.target.value)} />
      <TextField label="Yazar" value={form.writer ?? ""} onChange={(e) => set("writer", e.target.value)} />
      <TextField label="Çizer" value={form.artist ?? ""} onChange={(e) => set("artist", e.target.value)} />
      <TextField type="number" label="Yıl" value={form.year || ""} onChange={(e) => set("year", Number(e.target.value) || 0)} />
      <TextField type="number" label="Toplam sayı" value={form.totalIssues ?? 0} onChange={(e) => set("totalIssues", Math.max(0, Number(e.target.value)))} />
      <TextField select label="Yayın durumu" value={form.status ?? ""} onChange={(e) => set("status", e.target.value)}>
        <MenuItem value="">—</MenuItem>
        {Object.entries(PUB_STATUS_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
      </TextField>
      <TextField select label="Biçim" value={form.format ?? ""} onChange={(e) => set("format", e.target.value)}>
        <MenuItem value="">—</MenuItem>
        {Object.entries(COMIC_FORMAT_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
      </TextField>
      <TextField
        label="Türler (virgülle)"
        value={(form.genres ?? []).join(", ")}
        onChange={(e) => set("genres", e.target.value.split(",").map((g) => g.trim()).filter(Boolean))}
        sx={{ gridColumn: { sm: "1 / -1" } }}
      />
      <TextField label="Kapak adresi" value={form.cover ?? ""} onChange={(e) => set("cover", e.target.value)} sx={{ gridColumn: { sm: "1 / -1" } }} />
      <TextField label="Açıklama" multiline minRows={2} value={form.description ?? ""} onChange={(e) => set("description", e.target.value)} sx={{ gridColumn: { sm: "1 / -1" } }} />
    </Box>
  );

  return (
    <Dialog open={open} onClose={onClose} fullWidth maxWidth="sm">
      <DialogTitle>{isNew ? "Çizgi roman ekle" : form.name}</DialogTitle>
      <DialogContent dividers>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}

        {!picked && (
          <Box>
            <TextField
              autoFocus
              fullWidth
              label="Comic Vine'da ara"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              InputProps={{ endAdornment: searching ? <CircularProgress size={18} /> : null }}
            />
            <Box sx={{ display: "flex", flexDirection: "column", gap: 1, mt: 1.5, maxHeight: 380, overflowY: "auto" }}>
              {results.map((r) => (
                <Box
                  key={r.id}
                  onClick={() => applyHit(r)}
                  sx={{
                    display: "flex",
                    gap: 1.5,
                    p: 1,
                    borderRadius: "10px",
                    cursor: "pointer",
                    border: `1px solid ${alpha(palette.overlay, 0.08)}`,
                    "&:hover": { backgroundColor: palette.surfaceRaised },
                  }}
                >
                  {r.cover && <img src={r.cover} alt="" style={{ width: 44, height: 62, objectFit: "cover", borderRadius: 6 }} />}
                  <Box sx={{ minWidth: 0 }}>
                    <Typography noWrap sx={{ fontWeight: 600 }}>{r.name}</Typography>
                    <Typography noWrap sx={{ fontSize: "0.78rem", color: palette.textMuted }}>
                      {[r.publisher, r.year || null, r.totalIssues ? `${r.totalIssues} sayı` : null].filter(Boolean).join(" · ")}
                    </Typography>
                  </Box>
                </Box>
              ))}
            </Box>
            <Button sx={{ mt: 1.5 }} onClick={() => { setForm((f) => ({ ...f, name: f.name || search })); setPicked(true); setShowCatalog(true); }}>
              {isNew ? "Elle gir" : "Geri"}
            </Button>
          </Box>
        )}

        {picked && (
          <Box sx={{ display: "flex", flexDirection: "column", gap: 1.5 }}>
            {(isNew || isAdmin) && (
              <>
                <Box sx={{ display: "flex", gap: 1.5, alignItems: "center" }}>
                  {form.cover && <img src={form.cover} alt="" style={{ width: 56, height: 80, objectFit: "cover", borderRadius: 8 }} />}
                  <Box sx={{ flex: 1, minWidth: 0 }}>
                    <Typography sx={{ fontWeight: 600 }}>{form.name || "Yeni çizgi roman"}</Typography>
                    <Typography sx={{ fontSize: "0.78rem", color: palette.textMuted }}>
                      {[form.publisher, form.year || null, form.totalIssues ? `${form.totalIssues} sayı` : null].filter(Boolean).join(" · ")}
                    </Typography>
                  </Box>
                  <Button size="small" onClick={() => { setSearch(form.name ?? ""); setPicked(false); }}>Comic Vine</Button>
                  <Button size="small" onClick={() => setShowCatalog((s) => !s)}>{showCatalog ? "Gizle" : "Katalog"}</Button>
                </Box>
                <Collapse in={showCatalog}>{catalog}</Collapse>
              </>
            )}

            <Box sx={{ display: "grid", gridTemplateColumns: { xs: "1fr", sm: "1fr 1fr" }, gap: 1.5, mt: 0.5 }}>
              <TextField select label="Okuma durumu" value={form.readStatus ?? ""} onChange={(e) => set("readStatus", e.target.value as ComicInput["readStatus"])}>
                <MenuItem value="">—</MenuItem>
                {Object.entries(READ_STATUS_LABEL).map(([k, v]) => <MenuItem key={k} value={k}>{v}</MenuItem>)}
              </TextField>
              <TextField type="number" label="Puanım (0-10)" value={form.score ?? 0} onChange={(e) => set("score", Number(e.target.value))} inputProps={{ step: 0.5, min: 0, max: 10 }} />
              <TextField
                type="number"
                label={`Okunan sayı${form.totalIssues ? ` / ${form.totalIssues}` : ""}`}
                value={form.issuesRead ?? 0}
                onChange={(e) => set("issuesRead", Math.max(0, Number(e.target.value)))}
              />
              <Box sx={{ display: "flex", alignItems: "center" }}>
                <FormControlLabel control={<Checkbox checked={Boolean(form.planToRead)} onChange={(e) => set("planToRead", e.target.checked)} />} label="Okuma listeme ekle" />
              </Box>
              <TextField type="date" label="Başlama" InputLabelProps={{ shrink: true }} value={form.startedAt ?? ""} onChange={(e) => set("startedAt", e.target.value)} />
              <TextField type="date" label="Bitiş" InputLabelProps={{ shrink: true }} value={form.finishedAt ?? ""} onChange={(e) => set("finishedAt", e.target.value)} />
            </Box>
            <TextField label="Notlar" multiline minRows={2} value={form.notes ?? ""} onChange={(e) => set("notes", e.target.value)} />
          </Box>
        )}
      </DialogContent>
      <DialogActions>
        {isNew && picked && <Button onClick={() => setPicked(false)}>Geri</Button>}
        <Button onClick={onClose}>Vazgeç</Button>
        <Button variant="contained" disabled={!picked || saving} onClick={save}>{saving ? "Kaydediliyor…" : "Kaydet"}</Button>
      </DialogActions>
    </Dialog>
  );
}
