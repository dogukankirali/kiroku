import { palette } from "../../theme/customTheme";
import type { ComicIssue, ReadStatus } from "../../Services/ComicService";

export const READ_STATUS_LABEL: Record<Exclude<ReadStatus, "">, string> = {
  READING: "Okuyorum",
  COMPLETED: "Bitirdim",
  PAUSED: "Ara verdim",
  DROPPED: "Bıraktım",
  PLANNING: "Okuyacağım",
};

export const READ_STATUS_COLOR: Record<Exclude<ReadStatus, "">, string> = {
  READING: palette.info,
  COMPLETED: palette.success,
  PAUSED: palette.warning,
  DROPPED: palette.danger,
  PLANNING: palette.accent,
};

export const PUB_STATUS_LABEL: Record<string, string> = {
  RELEASING: "Devam ediyor",
  FINISHED: "Tamamlandı",
  HIATUS: "Ara verildi",
  CANCELLED: "İptal",
};

export const COMIC_FORMAT_LABEL: Record<string, string> = {
  SERIES: "Seri",
  GRAPHIC_NOVEL: "Grafik roman",
  MINI_SERIES: "Mini seri",
  ONE_SHOT: "Tek sayı",
  ANTHOLOGY: "Antoloji",
};

export const progressText = (read: number, total: number) => `${read}/${total || "?"}`;

export const issueLabel = (ch: Pick<ComicIssue, "number" | "title" | "volume">) =>
  `${ch.volume ? `Cilt ${ch.volume} · ` : ""}Sayı ${ch.number}${ch.title ? ` — ${ch.title}` : ""}`;

export const COMIC_ACCEPT = ".cbr,.cbz,.cb7,.cbt,.rar,.zip,.7z,.tar,.pdf";
