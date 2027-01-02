"use client";

import { useState } from "react";
import { Box, Button, Dialog, DialogActions, DialogContent, DialogTitle, Typography } from "@mui/material";
import { alpha } from "@mui/material/styles";
import { ComicService, ComicVineService, type Comic, type ComicVineHit } from "../../Services/ComicService";
import { palette } from "../../theme/customTheme";

export type PendingComicMatch = {
  comic: Comic;
  hits: ComicVineHit[];
};

export default function ComicVineSyncDialog({
  items,
  onClose,
  onSaved,
}: {
  items: PendingComicMatch[];
  onClose: () => void;
  onSaved: (count: number) => void;
}) {
  const [idx, setIdx] = useState(0);
  const [busy, setBusy] = useState(false);
  const [savedCount, setSavedCount] = useState(0);

  const current = items[idx];
  if (!current) return null;

  const advance = (didSave: boolean) => {
    const nextSaved = savedCount + (didSave ? 1 : 0);
    setSavedCount(nextSaved);
    if (idx + 1 >= items.length) {
      setIdx(0);
      setSavedCount(0);
      onSaved(nextSaved);
    } else {
      setIdx(idx + 1);
    }
  };

  const pick = async (hit: ComicVineHit) => {
    setBusy(true);
    try {
      const full = await ComicVineService.volume(hit.id).catch(() => hit);
      const c = current.comic;
      await ComicService.update(c.id, {
        name: c.name,
        publisher: c.publisher || full.publisher || "",
        writer: c.writer || full.creators || "",
        year: c.year || full.year || 0,
        totalIssues: c.totalIssues || full.totalIssues || 0,
        cover: c.cover || full.cover || "",
        description: c.description || full.description || "",
      });
      advance(true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open fullWidth maxWidth="sm" onClose={busy ? undefined : onClose}>
      <DialogTitle>
        <Typography sx={{ fontWeight: 700, fontSize: "1.05rem" }}>
          Comic Vine eşleşmesi ({idx + 1} / {items.length})
        </Typography>
        <Typography sx={{ fontSize: "0.82rem", color: palette.textMuted }}>
          “{current.comic.name}” için {current.hits.length} sonuç bulundu. Doğru olanı seç:
        </Typography>
      </DialogTitle>
      <DialogContent dividers sx={{ display: "flex", flexDirection: "column", gap: 1, maxHeight: "65vh" }}>
        {current.hits.map((h) => (
          <Box
            key={h.id}
            onClick={() => !busy && pick(h)}
            sx={{
              display: "flex",
              gap: 1.5,
              p: 1,
              borderRadius: "10px",
              cursor: busy ? "wait" : "pointer",
              opacity: busy ? 0.6 : 1,
              border: `1px solid ${alpha(palette.overlay, 0.08)}`,
              "&:hover": { backgroundColor: palette.surfaceRaised },
            }}
          >
            {h.cover ? (
              <img src={h.cover} alt="" style={{ width: 48, height: 68, objectFit: "cover", borderRadius: 6, flexShrink: 0 }} />
            ) : (
              <Box sx={{ width: 48, height: 68, borderRadius: 6, bgcolor: palette.surfaceRaised, flexShrink: 0 }} />
            )}
            <Box sx={{ minWidth: 0, flex: 1 }}>
              <Typography noWrap sx={{ fontWeight: 600, fontSize: "0.9rem" }}>{h.name}</Typography>
              <Typography noWrap sx={{ fontSize: "0.76rem", color: palette.textMuted }}>
                {[h.publisher, h.year || null, h.totalIssues ? `${h.totalIssues} sayı` : null].filter(Boolean).join(" · ")}
              </Typography>
              {h.description && (
                <Typography sx={{ fontSize: "0.74rem", color: palette.textFaint, display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden", mt: 0.25 }}>
                  {h.description}
                </Typography>
              )}
            </Box>
          </Box>
        ))}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose} disabled={busy}>Kapat</Button>
        <Button onClick={() => advance(false)} disabled={busy}>Atla</Button>
      </DialogActions>
    </Dialog>
  );
}
