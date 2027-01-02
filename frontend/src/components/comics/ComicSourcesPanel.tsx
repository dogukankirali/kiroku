"use client";

import { useState } from "react";
import { Alert, Box, Button, MenuItem, TextField, Typography } from "@mui/material";
import { ComicIssueService, errorText, type Comic } from "../../Services/ComicService";
import { openComicArchive } from "../../lib/cbz";
import { canPickFolder, libraryPath, loadLibrary, localFolderName, pickLocalFolder, saveLibrary, type LibraryConfig } from "../../lib/library";
import { palette } from "../../theme/customTheme";
import { COMIC_ACCEPT } from "./comicLabels";

export function ComicLibrarySettings() {
  const [cfg, setCfg] = useState<LibraryConfig>(() => loadLibrary("comics"));
  const [folder, setFolder] = useState(localFolderName("comics"));
  const [saved, setSaved] = useState(false);
  const set = (p: Partial<LibraryConfig>) => {
    setSaved(false);
    setCfg((c) => ({ ...c, ...p }));
  };
  return (
    <Box>
      <Typography sx={{ fontWeight: 600, mb: 0.5 }}>Çizgi roman kütüphanem</Typography>
      <Typography sx={{ fontSize: "0.75rem", color: palette.textMuted, mb: 1 }}>
        CBR, CBZ, CB7, CBT ve PDF dosyaları kendi sunucunda ya da bilgisayarında durur; bu ayarlar yalnızca bu tarayıcıda saklanır ve Kiroku&apos;ya gönderilmez.
      </Typography>
      <Box sx={{ display: "grid", gridTemplateColumns: { xs: "1fr", sm: "140px 1fr" }, gap: 1 }}>
        <TextField size="small" select label="Tür" value={cfg.kind} onChange={(e) => set({ kind: e.target.value as LibraryConfig["kind"] })}>
          <MenuItem value="webdav">WebDAV</MenuItem>
          <MenuItem value="http">HTTP (Caddy)</MenuItem>
          <MenuItem value="local">Yerel klasör</MenuItem>
        </TextField>
        {cfg.kind !== "local" ? (
          <TextField size="small" label="Kütüphane adresi" placeholder="https://…/Comics" value={cfg.url} onChange={(e) => set({ url: e.target.value.trim() })} />
        ) : (
          <Box sx={{ display: "flex", gap: 1, alignItems: "center" }}>
            <Button size="small" variant="outlined" disabled={!canPickFolder()} onClick={() => pickLocalFolder("comics").then(setFolder).catch(() => {})}>
              Klasör seç
            </Button>
            <Typography noWrap sx={{ fontSize: "0.8rem", color: palette.textMuted }}>
              {folder || (canPickFolder() ? "Bu sekme için seçilmedi" : "Tarayıcı klasör seçmeyi desteklemiyor; okuyucuda dosya seçebilirsin")}
            </Typography>
          </Box>
        )}
        {cfg.kind !== "local" && (
          <>
            <TextField size="small" label="Kullanıcı" value={cfg.username} onChange={(e) => set({ username: e.target.value })} />
            <TextField size="small" type="password" label="Şifre" value={cfg.password} onChange={(e) => set({ password: e.target.value })} />
          </>
        )}
      </Box>
      <Button size="small" sx={{ mt: 1 }} variant="contained" onClick={() => { saveLibrary(cfg, "comics"); setSaved(true); }}>
        {saved ? "Kaydedildi" : "Kaydet"}
      </Button>
    </Box>
  );
}

export function ComicIssueForm({ comic, nextNumber, onChanged }: { comic: Comic; nextNumber: number; onChanged: () => void }) {
  const [number, setNumber] = useState(String(nextNumber));
  const [title, setTitle] = useState("");
  const [lang, setLang] = useState("tr");
  const [pageCount, setPageCount] = useState(0);
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ severity: "success" | "error"; text: string } | null>(null);
  const autoPath = libraryPath(comic.name, Number(number) || 0, title, "cbr", "Issue");

  const inspect = async (file: File | undefined) => {
    if (!file) return;
    setPath(`${libraryPath(comic.name, 0, undefined, "cbr", "Issue").split("/")[0]}/${file.name}`);
    if (/\.pdf$/i.test(file.name)) return;
    try {
      const { pages, comicInfo } = await openComicArchive(await file.arrayBuffer(), file.name);
      setPageCount(pages.length);
      if (comicInfo.Number) setNumber(comicInfo.Number);
      if (comicInfo.Title) setTitle(comicInfo.Title);
      if (comicInfo.LanguageISO) setLang(comicInfo.LanguageISO.toLowerCase());
    } catch (e) {
      setMsg({ severity: "error", text: `Arşiv okunamadı: ${errorText(e)}` });
    }
  };

  const save = async () => {
    setBusy(true);
    setMsg(null);
    try {
      await ComicIssueService.register(comic.id, { filePath: path || autoPath, number: Number(number) || 0, title, lang, pageCount });
      setMsg({ severity: "success", text: "Sayı eklendi" });
      setTitle("");
      setPath("");
      setPageCount(0);
      setNumber(String((Number(number) || 0) + 1));
      onChanged();
    } catch (e) {
      setMsg({ severity: "error", text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Box>
      <Typography sx={{ fontWeight: 600, mb: 1 }}>Kütüphaneden sayı ekle</Typography>
      {msg && <Alert severity={msg.severity} sx={{ mb: 1 }}>{msg.text}</Alert>}
      <Box sx={{ display: "grid", gridTemplateColumns: { xs: "1fr", sm: "90px 1fr 80px" }, gap: 1 }}>
        <TextField size="small" label="Sayı" type="number" value={number} onChange={(e) => setNumber(e.target.value)} />
        <TextField size="small" label="Başlık" value={title} onChange={(e) => setTitle(e.target.value)} />
        <TextField size="small" label="Dil" value={lang} onChange={(e) => setLang(e.target.value.toLowerCase())} />
        <TextField
          size="small"
          label="Dosya yolu"
          placeholder={autoPath}
          value={path}
          onChange={(e) => setPath(e.target.value)}
          helperText={pageCount ? `${pageCount} sayfa` : "Kütüphane köküne göre (CBR, CBZ, CB7, CBT, PDF)"}
          sx={{ gridColumn: { sm: "1 / -1" } }}
        />
      </Box>
      <Box sx={{ display: "flex", gap: 1, mt: 1 }}>
        <Button component="label" size="small" variant="outlined">
          Dosyadan doldur
          <input hidden type="file" accept={COMIC_ACCEPT} onChange={(e) => inspect(e.target.files?.[0])} />
        </Button>
        <Button size="small" variant="contained" disabled={busy} onClick={save}>
          Ekle
        </Button>
      </Box>
    </Box>
  );
}
