// CBZ handling in the browser (fflate): list the page images in natural order and read ComicInfo.xml.
// Pages are the original images from the archive; nothing is re-encoded.

import { unzip, type Unzipped } from "fflate";

const IMAGE_RE = /\.(jpe?g|png|webp|gif|avif|bmp)$/i;
const MIME: Record<string, string> = { jpg: "image/jpeg", jpeg: "image/jpeg", png: "image/png", webp: "image/webp", gif: "image/gif", avif: "image/avif", bmp: "image/bmp" };
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export interface CbzContent {
  pages: { name: string; data: Uint8Array }[];
  comicInfo: Record<string, string>;
}

const unzipAsync = (buf: Uint8Array) =>
  new Promise<Unzipped>((resolve, reject) =>
    unzip(buf, { filter: (f) => !f.name.startsWith("__MACOSX/") && !f.name.split("/").pop()!.startsWith(".") }, (err, files) =>
      err ? reject(err) : resolve(files)
    )
  );

export async function openCbz(buf: ArrayBuffer): Promise<CbzContent> {
  const files = await unzipAsync(new Uint8Array(buf));
  const pages = Object.entries(files)
    .filter(([name, data]) => IMAGE_RE.test(name) && data.length > 0)
    .sort(([a], [b]) => collator.compare(a, b))
    .map(([name, data]) => ({ name, data }));
  const infoEntry = Object.entries(files).find(([name]) => name.split("/").pop()!.toLowerCase() === "comicinfo.xml");
  const comicInfo: Record<string, string> = {};
  if (infoEntry) {
    const doc = new DOMParser().parseFromString(new TextDecoder().decode(infoEntry[1]), "application/xml");
    for (const el of Array.from(doc.documentElement?.children ?? [])) comicInfo[el.tagName] = el.textContent ?? "";
  }
  return { pages, comicInfo };
}

export const pageBlob = (p: { name: string; data: Uint8Array }) =>
  new Blob([p.data as BlobPart], { type: MIME[p.name.split(".").pop()!.toLowerCase()] ?? "application/octet-stream" });

const isZipBytes = (u8: Uint8Array) =>
  u8.length >= 4 && u8[0] === 0x50 && u8[1] === 0x4b && (u8[2] === 0x03 || u8[2] === 0x05 || u8[2] === 0x07);

function parseComicInfo(xmlBytes: Uint8Array): Record<string, string> {
  const comicInfo: Record<string, string> = {};
  const doc = new DOMParser().parseFromString(new TextDecoder().decode(xmlBytes), "application/xml");
  for (const el of Array.from(doc.documentElement?.children ?? [])) comicInfo[el.tagName] = el.textContent ?? "";
  return comicInfo;
}

/** Opens CBZ/ZIP with fflate (fast path) and CBR/RAR/CB7/7Z/CBT/TAR with libarchive.js (lazy WASM worker). */
export async function openComicArchive(buf: ArrayBuffer, fileName = "archive"): Promise<CbzContent> {
  const u8 = new Uint8Array(buf);
  if (isZipBytes(u8)) return openCbz(buf);

  const { Archive } = await import("libarchive.js");
  Archive.init({ workerUrl: "/libarchive/worker-bundle.js" });
  const archive = await Archive.open(new File([buf], fileName));
  const pages: { name: string; data: Uint8Array }[] = [];
  let comicInfo: Record<string, string> = {};
  try {
    const entries = await archive.extractFiles();
    const walk = async (node: Record<string, unknown>, prefix = "") => {
      for (const [key, val] of Object.entries(node)) {
        const name = prefix ? `${prefix}/${key}` : key;
        if (val instanceof File) {
          if (name.startsWith("__MACOSX/") || key.startsWith(".")) continue;
          if (key.toLowerCase() === "comicinfo.xml") {
            comicInfo = parseComicInfo(new Uint8Array(await val.arrayBuffer()));
          } else if (IMAGE_RE.test(key) && val.size > 0) {
            pages.push({ name, data: new Uint8Array(await val.arrayBuffer()) });
          }
        } else if (val && typeof val === "object") {
          await walk(val as Record<string, unknown>, name);
        }
      }
    };
    await walk(entries as Record<string, unknown>);
  } finally {
    await archive.close().catch(() => {});
  }
  pages.sort((a, b) => collator.compare(a.name, b.name));
  return { pages, comicInfo };
}
