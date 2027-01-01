# AGENTS.md

Kiroku (`kiroku-main`) — kişisel medya arşivi (anime, dizi, film, manga, kitap). Tüm AI ajanlar için tek ortak kaynak.

## Mimari

Tek bir Cloudflare Worker üzerinde çalışır: Next.js statik çıktısı Worker assets olarak sunulur, `/api/*` istekleri Hono API'ye gider, veri D1 (SQLite) içinde tutulur.

- `worker/` — Cloudflare Worker: Hono API (TypeScript), D1 migrations (`worker/migrations/`), yardımcı scriptler (`worker/scripts/`), `wrangler.jsonc`
- `frontend/` — Next.js 15 (App Router, React 19, MUI 6, dnd-kit), statik export (`frontend/src/`)
- `extension/` — Chrome/Firefox tarayıcı eklentisi (Manifest V3): Kiroku Tracker, Kiroku Sync, Manga İndirici
- `scripts/` — yerel geliştirme (`dev.ps1`) ve manga kütüphanesi scriptleri (`manga-library.mjs`)
- `docs/` — ek dokümantasyon (`manga-library-server.md`)

Not: AniList istekleri Cloudflare Workers'tan engellendiği için doğrudan tarayıcıdan çalışır.

## Komutlar

### `frontend/` (`kiroku-frontend`)
- `npm run dev` — yerel Next.js dev server (`http://localhost:3000`, `/api` → `:8787` proxy)
- `npm run build` — production build
- `npm run build:cf` — Cloudflare Worker deploy öncesi static build (`next build`)
- `npm run start` — built uygulamayı başlat
- `npm run start:https` — `node server.js`

### `worker/` (`kiroku-worker`)
- `npm run dev` — `wrangler dev` (`http://localhost:8787/api`)
- `npm run typecheck` — `tsc --noEmit`
- `npm run deploy` — `npm --prefix ../frontend run build:cf && wrangler deploy`
- `npm run db:migrate:local` — yerel D1 migration uygula
- `npm run db:migrate:remote` — uzak D1 migration uygula
- `npm run db:import` — `node scripts/pg-dump-to-d1.mjs`
- `npm run set-password` — `node scripts/set-password.mjs`

Otomatik test script'i (`npm test`) tanımlı değil.

## Bilgi Grafiği (Graphify)

Kod haritası yerel `graphify-out/` altındadır (`graph.json`, `graph.html`, `GRAPH_REPORT.md`, `wiki/` — gitignored).
- Önce `graphify-out/wiki/index.md` veya `graphify-out/GRAPH_REPORT.md` üzerinden başla.
- Değişiklik sonrası grafiği güncelle: `graphify update .`
- Wiki yeniden üret (gitignored): `graphify export wiki` → `graphify-out/wiki/`
- Nokta sorgular: `graphify path "A" "B"`, `graphify explain "X"`, `graphify section "X"`
- Git deposu aktif olduğunda hook ve merge driver için: `graphify hook install` ve `graphify hook status`

## MCP ve Araçlar

- **Context7** (`context7_context7` MCP bağlı): güncel kütüphane/framework dokümantasyonu için `resolve-library-id` → `query-docs` kullan (Next.js 15, React 19, MUI 6, Hono, Wrangler/D1).

## Aktif Skill'ler ve İş Akışı

- **Ponytail** (global): en küçük ve net çözümü uygula, gereksiz soyutlama ve şişkinlikten kaçın.
- **Caveman** (`.agents/skills/`): `caveman` (kısa/net iletişim), `caveman-commit` (kısa commit mesajı), `caveman-review` (öz inceleme).
- **Ask Matt** (`.agents/skills/`):
  - `ask-matt` — karar ve yaklaşım danışmanı
  - `grill-with-docs` — dokümanlarla destekli tasarım sorgulaması
  - `to-spec` → `to-tickets` → `implement` → `code-review` → `retro`

## UI Skill Matrisi (Çakışmasız)

| Skill | Görev | Ne zaman kullanılır |
| --- | --- | --- |
| `ui-ux-pro-max` | UI/UX stratejisi | Palet, tipografi, düzen ve tasarım sistemi kararları |
| `frontend-design` | Sıfırdan üretim | Yeni sayfa veya bileşen tasarlayıp kodlarken |
| `impeccable` | İyileştirme | Mevcut arayüzde görsel cila, hiyerarşi ve detay rafinasyonu |
| `web-design-guidelines` | Denetim (QA) | Erişilebilirlik, UX ve en iyi pratik incelemesinde |

*(Mevcut durumda bu projede `.claude/skills/` yoktur; `web-design-guidelines` global `~/.agents/skills/` altında hazırdır.)*
