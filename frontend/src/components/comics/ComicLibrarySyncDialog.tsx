"use client";

import { useState } from "react";
import { Alert, Box, Button, Checkbox, Dialog, DialogActions, DialogContent, DialogTitle, FormControlLabel, LinearProgress, Typography } from "@mui/material";
import { ComicIssueService, errorText, type ComicLibrarySyncResult } from "../../Services/ComicService";
import { listLibrary, parseChapterFile } from "../../lib/library";
import { palette } from "../../theme/customTheme";
import { ComicLibrarySettings } from "./ComicSourcesPanel";

export default function ComicLibrarySyncDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: () => void }) {
  const [prune, setPrune] = useState(false);
  const [progress, setProgress] = useState<{ step: string; done: number; total: number } | null>(null);
  const [results, setResults] = useState<ComicLibrarySyncResult[]>([]);
  const [error, setError] = useState("");

  const run = async () => {
    setError("");
    setResults([]);
    try {
      setProgress({ step: "Kütüphane listeleniyor", done: 0, total: 1 });
      const library = await listLibrary((done, total) => setProgress({ step: "Klasörler okunuyor", done, total }), "comics");
      const out: ComicLibrarySyncResult[] = [];
      for (const [i, s] of library.entries()) {
        setProgress({ step: s.series, done: i, total: library.length });
        if (!s.files.length && !prune) continue;
        const issues = s.files.map((filePath) => ({ filePath, ...parseChapterFile(filePath) }));
        out.push(
          await ComicIssueService.librarySync({
            series: s.series,
            name: s.meta.name,
            publisher: s.meta.publisher,
            writer: s.meta.writer,
            year: s.meta.year,
            issues,
            prune,
          })
        );
        setResults([...out]);
      }
      onDone();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setProgress(null);
    }
  };

  const totals = results.reduce(
    (t, r) => ({ added: t.added + r.added, created: t.created + (r.created ? 1 : 0), removed: t.removed + r.removed }),
    { added: 0, created: 0, removed: 0 }
  );

  return (
    <Dialog open={open} onClose={progress ? undefined : onClose} fullWidth maxWidth="sm">
      <DialogTitle>Çizgi roman kütüphane sync</DialogTitle>
      <DialogContent dividers sx={{ display: "flex", flexDirection: "column", gap: 2 }}>
        <ComicLibrarySettings />
        <Typography sx={{ fontSize: "0.8rem", color: palette.textMuted }}>
          Kökteki her klasör bir seri, içindeki .cbr / .cbz / .cb7 / .cbt / .pdf dosyaları sayılardır (ör. “Sayı 1 - Başlık.cbr”). Klasörde series.json varsa başlık, yayınevi, yazar ve yıl bilgileri alınır.
        </Typography>
        <FormControlLabel
          control={<Checkbox checked={prune} onChange={(e) => setPrune(e.target.checked)} />}
          label="Kütüphanede artık olmayan sayıları listeden kaldır"
        />
        {progress && (
          <Box>
            <LinearProgress variant="determinate" value={(progress.done / Math.max(1, progress.total)) * 100} />
            <Typography noWrap sx={{ fontSize: "0.75rem", color: palette.textMuted, mt: 0.5 }}>{progress.step}</Typography>
          </Box>
        )}
        {error && <Alert severity="error">{error}</Alert>}
        {results.length > 0 && (
          <Box>
            <Alert severity="success" sx={{ mb: 1 }}>
              {results.length} seri · {totals.added} yeni sayı · {totals.created} yeni çizgi roman{totals.removed ? ` · ${totals.removed} sayı kaldırıldı` : ""}
            </Alert>
            <Box sx={{ maxHeight: 220, overflowY: "auto", fontSize: "0.78rem" }}>
              {results.map((r) => (
                <Box key={r.comicId} sx={{ display: "flex", justifyContent: "space-between", gap: 1, py: 0.25 }}>
                  <span>{r.comicName}{r.created ? " (yeni)" : ""}</span>
                  <span style={{ color: palette.textMuted }}>
                    +{r.added} · {r.updated} mevcut{r.skipped ? ` · ${r.skipped} atlandı` : ""}
                  </span>
                </Box>
              ))}
            </Box>
          </Box>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose} disabled={Boolean(progress)}>Kapat</Button>
        <Button variant="contained" onClick={run} disabled={Boolean(progress)}>Sync başlat</Button>
      </DialogActions>
    </Dialog>
  );
}
