# Graph Report - kiroku-main  (2027-01-02)

## Corpus Check
- 225 files · ~164,164 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 14 file(s) not represented in the graph (top: (none) 10, .ico 1, .library 1)

## Summary
- 2101 nodes · 4337 edges · 130 communities (91 shown, 39 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 62 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ac8e5fbf`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- NotesImportDialog.tsx
- next
- ScreenLibrary.tsx
- frontend/package.json
- AnimePageContent
- StyledComponents.tsx
- @mui/icons-material
- Kiroku (記録)
- types/Table.d.ts
- AnimeGrid.tsx
- Models/Table.d.ts
- pg-dump-to-d1.mjs
- manga/detail/page.tsx
- read/page.tsx
- ChapterSourcesPanel.tsx
- BookLibrary.tsx
- airing-check.mjs
- TableFilters.tsx
- CreateAnimeModal.tsx
- anime.ts
- auth.ts
- popup.js
- customTheme.ts
- videoLibrary.ts
- ProfilePage
- worker/package.json
- manga.ts
- Rules
- content.js
- manifest.json
- sources.js
- users.ts
- CustomTableRowV2
- manga-downloader.js
- compilerOptions
- steps
- errorText
- index.ts
- screen.ts
- downloader.js
- airing.ts
- Ask Matt
- Services/anilist.ts
- Models/Data.d.ts
- mangadex.ts
- types/Data.d.ts
- palette
- Process
- server.js
- MangaLibrary
- AuthContext.tsx
- SalonPlayer.tsx
- BulkImportDialog.tsx
- compilerOptions
- caveman-commit
- caveman-review
- src/anilist.ts
- to-spec/SKILL.md
- downloadSelected
- ShelfLibrary.tsx
- Process
- storage.js
- manga-library.mjs
- anime/page.tsx
- read/page.tsx
- interface
- interface
- interface
- interface
- interface
- interface
- scripts
- Props
- useTeaSelectStyles
- Reference
- background.js
- WatchListPage
- interface
- sw.js
- frontend/README.md
- TableUtils.ts
- WindowSize.ts
- next.config.js
- readlist/layout.tsx
- Props
- Props
- useGetTableHeaders.ts
- ChangeColorAlpha
- ComponentToHex
- ConvertUnits
- DeepCopyArrOfObj
- DeepCopyyJson
- definedValueKeysLength
- errorHandler
- FilterArrOfObjUnique
- filterUndefinedValueKeys
- formatMAC
- getConvertedTime
- HexToRgb
- keysLength
- loadImage
- MergeRecursive
- RandomBetween
- RandomBool
- RandomMember
- RgbToHex
- ShadesOfColor
- sleep
- sortArrByOldArr
- react
- books.ts
- set-password.mjs
- TableSettings
- src/library.ts
- AGENTS.md
- SyncProgressIndicator.tsx
- manga-reading.js
- loadChapters
- WaitlistPage
- downloadSubtitle
- saveSubtitle
- requestMangaCatchUp
- TableHeaders
- waitlist/layout.tsx
- CLAUDE.md

## God Nodes (most connected - your core abstractions)
1. `@mui/material` - 78 edges
2. `react` - 78 edges
3. `palette` - 67 edges
4. `@mui/icons-material` - 47 edges
5. `next` - 44 edges
6. `AnimePageContent()` - 39 edges
7. `useAuth()` - 39 edges
8. `field()` - 31 edges
9. `int()` - 26 edges
10. `errorText()` - 24 edges

## Surprising Connections (you probably didn't know these)
- `save()` --calls--> `errorText()`  [EXTRACTED]
  frontend/src/components/manga/MangaEditorDialog.tsx → frontend/src/Services/MangaService.ts
- `AnimePageContent()` --indirect_call--> `AnimeDetailPanel()`  [INFERRED]
  frontend/src/app/anime/page.tsx → frontend/src/components/anime/AnimeDetailPanel.tsx
- `list()` --calls--> `str()`  [EXTRACTED]
  worker/src/books.ts → worker/src/util.ts
- `has()` --calls--> `field()`  [EXTRACTED]
  worker/src/users.ts → worker/src/util.ts
- `field()` --calls--> `Field()`  [EXTRACTED]
  frontend/src/components/anime/WatchDates.tsx → frontend/src/components/ui/FormControls.tsx

## Import Cycles
- 2-file cycle: `frontend/src/components/CollapsibleTableV2/Components/TableFilters/ChipFilter.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/TableFilters.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/ChipFilter.tsx`
- 2-file cycle: `frontend/src/components/CollapsibleTableV2/Components/TableFilters/InputFilter.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/TableFilters.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/InputFilter.tsx`
- 2-file cycle: `frontend/src/components/CollapsibleTableV2/Components/TableFilters/MultiSelectFilter.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/TableFilters.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/MultiSelectFilter.tsx`
- 2-file cycle: `frontend/src/components/CollapsibleTableV2/Components/TableFilters/NumberFilter.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/TableFilters.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/NumberFilter.tsx`
- 2-file cycle: `frontend/src/components/CollapsibleTableV2/Components/TableFilters/SelectFilter.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/TableFilters.tsx -> frontend/src/components/CollapsibleTableV2/Components/TableFilters/SelectFilter.tsx`
- 4-file cycle: `frontend/src/components/CollapsibleTableV2/Components/Collapse/Inner.tsx -> frontend/src/components/CollapsibleTableV2/Components/Collapse/InnerTable.tsx -> frontend/src/components/CollapsibleTableV2/TableTemp.tsx -> frontend/src/components/CollapsibleTableV2/Components/CustomTableRowV2.tsx -> frontend/src/components/CollapsibleTableV2/Components/Collapse/Inner.tsx`

## Communities (130 total, 39 thin omitted)

### Community 0 - "NotesImportDialog.tsx"
Cohesion: 0.08
Nodes (37): normalizeName(), NotesImportDialog(), chooseCandidate(), downloadCsv(), loadTabs(), resolve(), runImport(), toAnimeRows() (+29 more)

### Community 1 - "next"
Cohesion: 0.16
Nodes (23): ForgotPasswordPage(), LoginPage(), passwordStrength(), RegisterPage(), STRENGTH, ResetPasswordPage(), LinkField(), authLinkSx (+15 more)

### Community 2 - "ScreenLibrary.tsx"
Cohesion: 0.07
Nodes (48): metadata, MovieDetailPage(), metadata, MoviesPage(), metadata, SeriesDetailPage(), metadata, SeriesPage() (+40 more)

### Community 3 - "frontend/package.json"
Cohesion: 0.05
Nodes (52): dependencies, cmdk@^1.1.1, dayjs@^1.11.23, @dnd-kit/core@^6.3.1, @dnd-kit/sortable@^10.0.0, @dnd-kit/utilities@^3.2.2, @emotion/react@^11.14.0, @emotion/styled@^11.14.1 (+44 more)

### Community 4 - "AnimePageContent"
Cohesion: 0.14
Nodes (16): AnimePageContent(), addToWatchlist(), createAnime(), deleteAnime(), fetchGridPage(), getData(), handleCloseMenu(), handleLogout() (+8 more)

### Community 5 - "StyledComponents.tsx"
Cohesion: 0.06
Nodes (35): customStyles, InnerMap, ISelectOption, languageOptions, timezoneOptions, Inner(), InnerTable(), InnerList() (+27 more)

### Community 6 - "@mui/icons-material"
Cohesion: 0.07
Nodes (29): sonner@^2.0.8, AnimeCreateDialog(), coverOf(), EMPTY, fromSearch(), SearchResult, AnimeEditorDialog(), dialogPaperSx (+21 more)

### Community 7 - "Kiroku (記録)"
Cohesion: 0.04
Nodes (44): 1. Dosyaları taşı, 1. Move the files, 2. Caddy and cloudflared (Docker), 2. Caddy ve cloudflared (Docker), 3. Cloudflare Tunnel, 3. Cloudflare Tunnel, 4. Kiroku, 4. Kiroku (+36 more)

### Community 8 - "types/Table.d.ts"
Cohesion: 0.04
Nodes (44): TEAData, Pagination, WPagination, TEATable, ColumnTypes, DownloadFileType, FetchData, FetchDataParams (+36 more)

### Community 9 - "AnimeGrid.tsx"
Cohesion: 0.05
Nodes (69): ANIME_STATUS_TR, AnimeDetailModal(), COVER_TRANSITION_NAME, formatNextEpisode(), getCoverSrc(), getStatusInfo(), item, Pill() (+61 more)

### Community 10 - "Models/Table.d.ts"
Cohesion: 0.05
Nodes (41): TEATable, ColumnTypes, DownloadFileType, FetchData, FetchDataParams, IAnime, IAnimeDetail, IColumnItem (+33 more)

### Community 11 - "pg-dump-to-d1.mjs"
Cohesion: 0.16
Nodes (10): animeIds, listed, out, parseCopyBlocks(), ptw, q(), seenPairs, t (+2 more)

### Community 12 - "manga/detail/page.tsx"
Cohesion: 0.10
Nodes (32): card, EMPTY, MangaEditorDialog(), save(), Props, chapterLabel(), FORMAT_LABEL, progressText() (+24 more)

### Community 13 - "read/page.tsx"
Cohesion: 0.12
Nodes (14): openPickedFile(), CbzContent, collator, MIME, openCbz(), pageBlob(), unzipAsync(), cbzSource() (+6 more)

### Community 14 - "ChapterSourcesPanel.tsx"
Cohesion: 0.14
Nodes (25): LANGS, LibrarySettings(), LibrarySyncDialog(), run(), davHeaders(), davUrl(), DEFAULT, DirHandle (+17 more)

### Community 15 - "BookLibrary.tsx"
Cohesion: 0.07
Nodes (49): BookDetailPage(), metadata, BookPage(), metadata, BookDetail(), card, DetailContent(), removeCatalog() (+41 more)

### Community 16 - "airing-check.mjs"
Cohesion: 0.07
Nodes (28): runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group, CF_ACCESS_CLIENT_ID, CF_ACCESS_CLIENT_SECRET (+20 more)

### Community 17 - "TableFilters.tsx"
Cohesion: 0.14
Nodes (11): ChipFilter(), ChipFilterProps, InputFilter(), InputFilterProps, NumberFilter(), NumberFilterProps, OPERANDS, FilterElementProps (+3 more)

### Community 18 - "CreateAnimeModal.tsx"
Cohesion: 0.11
Nodes (24): react-custom-scrollbars-2@^4.5.0, StyledFormInput, StyledTeaButton, FilterStateProp, FileUpload(), CreateAnimeModal, LazyNewInnerList, LazyScrollbars (+16 more)

### Community 19 - "anime.ts"
Cohesion: 0.18
Nodes (29): anime, animeFields(), AnimeRow, asArray(), buildWhere(), createAnime(), OPERANDS, ORDER_COLUMNS (+21 more)

### Community 20 - "auth.ts"
Cohesion: 0.17
Nodes (19): LIST_COLUMNS, LIST_FROM, API_TOKEN_PREFIX, b64(), checkPassword(), checkPasswordFor(), derive(), enc (+11 more)

### Community 21 - "popup.js"
Cohesion: 0.12
Nodes (26): animeHistory, checkCurrentPageContext(), DEFAULT_MANGA_SITES, detectAnimeFromActiveTab(), getAuthHeader(), getServiceUrl(), handleAddFromMAL(), handleUpdateFromStreaming() (+18 more)

### Community 22 - "customTheme.ts"
Cohesion: 0.10
Nodes (23): card, CoverCard(), coverGrid, ScoreBadge(), Status, TEATableProps, INewTableProps, AppearanceSettings() (+15 more)

### Community 23 - "videoLibrary.ts"
Cohesion: 0.06
Nodes (76): AnimeDetailPage(), card, cardGrid, DetailContent(), InfoRow(), malIdOf(), MediaCard(), norm() (+68 more)

### Community 24 - "ProfilePage"
Cohesion: 0.11
Nodes (20): avatarFromFile(), Field(), ProfilePage(), applyProfile(), onAvatarFile(), saveProfile(), testPush(), toggle() (+12 more)

### Community 25 - "worker/package.json"
Cohesion: 0.10
Nodes (22): @cloudflare/workers-types, wrangler, dependencies, hono@^4.13.13, devDependencies, @cloudflare/workers-types@^5.20261006.1, typescript@^5.9.3, wrangler@^4.148.0 (+14 more)

### Community 26 - "manga.ts"
Cohesion: 0.20
Nodes (10): manga, MANGA_COLUMNS, MANGA_FROM, mangaById(), MangaRow, READ_STATUSES, SORTS, toManga() (+2 more)

### Community 27 - "Rules"
Cohesion: 0.09
Nodes (20): caveman, Example output, How to invoke, See also, What it does, 1. Answer first, 2. Kill ceremony, 3. Short word (+12 more)

### Community 28 - "content.js"
Cohesion: 0.16
Nodes (23): addAniziumDetailWatchlistButton(), addMALWatchlistButton(), addStreamingUpdateButton(), attachFloatingButton(), bindUpdateButtonEvent(), cleanAnimeTitle(), cleanTitle(), createIndicator() (+15 more)

### Community 29 - "manifest.json"
Cohesion: 0.09
Nodes (22): action, default_icon, default_popup, background, scripts, service_worker, browser_specific_settings, gecko (+14 more)

### Community 30 - "sources.js"
Cohesion: 0.12
Nodes (16): checkBlocked(), getDocument(), getJson(), getText(), JT_HEADERS, jtRpc(), juratempest, madara() (+8 more)

### Community 31 - "users.ts"
Cohesion: 0.13
Nodes (18): generateToken(), iterationsFor(), EmailNotConfigured, sendEmail(), sendPasswordResetEmail(), appOrigin(), fail(), googleRoutes (+10 more)

### Community 32 - "CustomTableRowV2"
Cohesion: 0.12
Nodes (10): CustomTableRowV2(), CircularProgressWithLabel(), colorSetter(), HeaderItem(), TableHeader(), findValidNeighbor(), HeaderCol(), mouseMove() (+2 more)

### Community 33 - "manga-downloader.js"
Cohesion: 0.15
Nodes (20): bestMatch(), chapters, ensureNasPermission(), env, hasHosts(), headerRules, initDone, initPermissions() (+12 more)

### Community 34 - "compilerOptions"
Cohesion: 0.11
Nodes (18): compilerOptions, allowJs, esModuleInterop, incremental, isolatedModules, jsx, lib, module (+10 more)

### Community 35 - "steps"
Cohesion: 0.11
Nodes (18): name, runs-on, steps, jobs, build, name, on, pull_request (+10 more)

### Community 36 - "errorText"
Cohesion: 0.25
Nodes (10): remove(), ReadlistPage(), onDragEnd(), remove(), Row(), LibraryChapterForm(), inspect(), save() (+2 more)

### Community 37 - "index.ts"
Cohesion: 0.10
Nodes (22): hono, coverUrl(), toAnime(), ChapterRow, chapters, Found, MD_HEADERS, COVER_BATCH (+14 more)

### Community 38 - "screen.ts"
Cohesion: 0.16
Nodes (16): viewerId(), fromOmdb(), imdb, na(), OmdbSearch, OmdbTitle, placeholders(), ScreenKind (+8 more)

### Community 39 - "downloader.js"
Cohesion: 0.20
Nodes (15): buildChapterCbz(), chapterFileName(), EXT_BY_TYPE, extensionFor(), fetchImage(), formatNumber(), LANGUAGE_MODES, mapLimit() (+7 more)

### Community 40 - "airing.ts"
Cohesion: 0.10
Nodes (29): RFC-8291, RFC-8292, airingEnabled(), AiringMedia, airingRoutes, AiringUpdate, applyUpdates(), Candidate (+21 more)

### Community 41 - "Ask Matt"
Cohesion: 0.12
Nodes (14): Phase boundaries, Primary and secondary sources, The five options, The tree, These are judgement calls, Ask Matt, Codebase health, Context hygiene (+6 more)

### Community 42 - "Services/anilist.ts"
Cohesion: 0.12
Nodes (15): Relation, seriesBaseTitle(), seriesNameFrom(), AniListManga, anilistQuery(), AniListRateLimit, coversByMalIds(), englishTitlesByMalIds() (+7 more)

### Community 43 - "Models/Data.d.ts"
Cohesion: 0.13
Nodes (14): TEAData, AsyncData, AsyncDataGeneric, DataFilterGeneric, DataFilterType, DataStatus, FilterBody, FilterBodyGeneric (+6 more)

### Community 44 - "mangadex.ts"
Cohesion: 0.21
Nodes (12): MangaDexPanel(), importChapters(), link(), run(), search(), mangaDexChapters(), MangaDexHit, MdChapter (+4 more)

### Community 45 - "types/Data.d.ts"
Cohesion: 0.13
Nodes (14): TEAData, AsyncData, AsyncDataGeneric, DataFilterGeneric, DataFilterType, DataStatus, FilterBody, FilterBodyGeneric (+6 more)

### Community 46 - "palette"
Cohesion: 0.07
Nodes (39): HomePage(), StatCard(), WatchItem, IExtendedColumnItem, AnimeHit, CommandPalette(), Kbd(), OPEN_COMMAND_PALETTE (+31 more)

### Community 47 - "Process"
Cohesion: 0.15
Nodes (12): 1. Gather context, 2. Explore the codebase (optional), 3. Draft vertical slices, 4. Quiz the user, 5. Publish the tickets to the configured tracker, Acceptance criteria, Blocked by, <NN>: <Ticket title> (+4 more)

### Community 48 - "server.js"
Cohesion: 0.15
Nodes (8): app, { createServer }, fs, handle, httpsOptions, next, { parse }, path

### Community 49 - "MangaLibrary"
Cohesion: 0.19
Nodes (11): MangaPage(), metadata, MangaCard(), MangaLibrary(), patch(), replace(), sortLabel(), togglePtr() (+3 more)

### Community 50 - "AuthContext.tsx"
Cohesion: 0.07
Nodes (21): inter, metadata, RootLayout(), viewport, AuthContext, AuthContextType, AuthProvider(), MUIProvider() (+13 more)

### Community 51 - "SalonPlayer.tsx"
Cohesion: 0.07
Nodes (31): clampNum(), cueHtml(), DEFAULT_SUB_STYLE, formatDuration(), Icon(), ICONS, initialAudio(), initialSub() (+23 more)

### Community 52 - "BulkImportDialog.tsx"
Cohesion: 0.15
Nodes (20): write-excel-file@^4.1.1, BulkImportDialog, BulkImportDialog(), readFile(), ExportMenu(), run(), StyledMUIFilterButton, ANIME_COLUMNS (+12 more)

### Community 53 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, isolatedModules, lib, module, moduleResolution, noEmit, skipLibCheck, strict (+3 more)

### Community 54 - "caveman-commit"
Cohesion: 0.18
Nodes (9): caveman-commit, Example output, How to invoke, See also, What it does, Auto-Clarity, Boundaries, Examples (+1 more)

### Community 55 - "caveman-review"
Cohesion: 0.18
Nodes (9): caveman-review, Example output, How to invoke, See also, What it does, Auto-Clarity, Boundaries, Examples (+1 more)

### Community 56 - "src/anilist.ts"
Cohesion: 0.18
Nodes (9): anilistRoutes, bestMatch(), lower(), Media, seriesBaseTitle(), seriesNameFor(), statusLabel(), SYNC_BATCH (+1 more)

### Community 57 - "to-spec/SKILL.md"
Cohesion: 0.22
Nodes (8): Further Notes, Implementation Decisions, Out of Scope, Problem Statement, Process, Solution, Testing Decisions, User Stories

### Community 58 - "downloadSelected"
Cohesion: 0.22
Nodes (9): checkboxes(), downloadSelected(), selectRange(), setProgress(), comicInfoXml(), fetchMangaMetadata(), seriesJson(), STATUS_MAL (+1 more)

### Community 59 - "ShelfLibrary.tsx"
Cohesion: 0.16
Nodes (19): LibraryPage(), metadata, KIND_LABEL, SeriesCard(), SeriesDialog(), apply(), cycle(), save() (+11 more)

### Community 60 - "Process"
Cohesion: 0.25
Nodes (7): 1. Pin the fixed point, 2. Identify the spec source, 3. Identify the standards sources, 4. Spawn both sub-agents in parallel, 5. Aggregate, Process, Why two axes

### Community 61 - "storage.js"
Cohesion: 0.43
Nodes (6): createStorage(), DEFAULT_STORAGE, nasFileUrl(), safeName(), STORAGE_KEY, testNas()

### Community 62 - "manga-library.mjs"
Cohesion: 0.09
Nodes (17): args, cors, hasFfmpeg, LANG_NAMES, osToken, port, probeCache, probeTracks() (+9 more)

### Community 63 - "anime/page.tsx"
Cohesion: 0.14
Nodes (15): AnimeCreateDialog, AnimeEditorDialog, AnimeForm, AnimePage(), sortVisibleColumns(), ExportMenu, isAdminFromStorage(), SORT_OPTIONS (+7 more)

### Community 64 - "read/page.tsx"
Cohesion: 0.18
Nodes (14): ChapterEnd(), DEFAULTS, Fit, MangaReaderPage(), Mode, PageImg(), posKey(), Reader() (+6 more)

### Community 65 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 66 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 67 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 68 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 69 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 70 - "interface"
Cohesion: 0.33
Nodes (5): interface, display_name, short_description, policy, allow_implicit_invocation

### Community 71 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:cf, dev, start, start:https

### Community 75 - "Reference"
Cohesion: 0.40
Nodes (4): Files, Implementation vs Review, Reference, Steps

### Community 78 - "interface"
Cohesion: 0.50
Nodes (3): interface, display_name, short_description

### Community 80 - "frontend/README.md"
Cohesion: 0.50
Nodes (3): Deploy on Vercel, Getting Started, Learn More

### Community 81 - "TableUtils.ts"
Cohesion: 0.67
Nodes (3): useFrontendPagination(), UsePaginationReturn, useTablePagination()

### Community 82 - "WindowSize.ts"
Cohesion: 0.83
Nodes (3): getWindowDimensions(), useWindowDimensions(), handleResize()

### Community 83 - "next.config.js"
Cohesion: 0.29
Nodes (3): { execSync }, nextConfig, { version: APP_VERSION, commit: APP_COMMIT }

### Community 114 - "react"
Cohesion: 0.20
Nodes (10): axios@^1.20.0, UpcomingMedia, WaitAnime, AnimeData, Toast, WatchListItem, GoogleIcon(), API_BASE (+2 more)

### Community 115 - "books.ts"
Cohesion: 0.15
Nodes (10): BOOK_READ_STATUSES, bookById(), BookRow, books, GoogleVolume, list(), SORTS, split() (+2 more)

### Community 116 - "set-password.mjs"
Cohesion: 0.15
Nodes (5): args, hash, remote, salt, username

### Community 117 - "TableSettings"
Cohesion: 0.20
Nodes (6): createFilterState(), TableSettings(), applyFilters(), clearFilters(), onKeyDown(), useTableFilters()

### Community 118 - "src/library.ts"
Cohesion: 0.24
Nodes (9): KINDS, library, ownSeries(), ownVolume(), SeriesRow, toVolume(), userId(), VolumeRow (+1 more)

### Community 119 - "AGENTS.md"
Cohesion: 0.20
Nodes (8): Aktif Skill'ler ve İş Akışı, Bilgi Grafiği (Graphify), `frontend/` (`kiroku-frontend`), Komutlar, MCP ve Araçlar, Mimari, UI Skill Matrisi (Çakışmasız), `worker/` (`kiroku-worker`)

### Community 120 - "SyncProgressIndicator.tsx"
Cohesion: 0.33
Nodes (9): FloatingContainer, ProgressBar, ProgressBarContainer, ProgressHeader, ProgressInfo, spin, SpinningIcon, SyncProgressIndicator() (+1 more)

### Community 121 - "manga-reading.js"
Cohesion: 0.44
Nodes (8): chapterNumber(), detect(), onScroll(), render(), save(), seriesKey(), seriesTitle(), showPicker()

### Community 122 - "loadChapters"
Cohesion: 0.46
Nodes (8): autoUpdate(), enabledSources(), escapeHtml(), loadChapters(), log(), renderChapters(), search(), sourceById()

### Community 123 - "WaitlistPage"
Cohesion: 0.32
Nodes (6): AddDialog(), add(), formatDate(), fuzzyDate(), WaitlistPage(), whenText()

### Community 124 - "downloadSubtitle"
Cohesion: 0.32
Nodes (8): downloadSubtitle(), fetchDetailed(), getJson(), handleSubs(), hasOpenSubtitles(), openSubtitlesToken(), searchSubtitles(), subProviders()

### Community 125 - "saveSubtitle"
Cohesion: 0.33
Nodes (6): firstSubtitleInRar(), firstSubtitleInZip(), handlePut(), inRoot(), saveSubtitle(), toUtf8()

### Community 126 - "requestMangaCatchUp"
Cohesion: 0.40
Nodes (3): catchUp(), CatchUpRequest, requestMangaCatchUp()

## Knowledge Gaps
- **24 isolated node(s):** `RFC-8292`, `RFC-8291`, `formatMAC`, `getConvertedTime`, `HexToRgb` (+19 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 911 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **39 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `react` connect `react` to `next`, `ScreenLibrary.tsx`, `frontend/package.json`, `StyledComponents.tsx`, `@mui/icons-material`, `AnimeGrid.tsx`, `manga/detail/page.tsx`, `ChapterSourcesPanel.tsx`, `BookLibrary.tsx`, `TableFilters.tsx`, `CreateAnimeModal.tsx`, `customTheme.ts`, `videoLibrary.ts`, `palette`, `AuthContext.tsx`, `SalonPlayer.tsx`, `BulkImportDialog.tsx`, `ShelfLibrary.tsx`, `anime/page.tsx`, `read/page.tsx`, `TableUtils.ts`, `WindowSize.ts`, `useGetTableHeaders.ts`, `SyncProgressIndicator.tsx`?**
  _High betweenness centrality (0.076) - this node is a cross-community bridge._
- **What connects `RFC-8292`, `RFC-8291`, `formatMAC` to the rest of the system?**
  _24 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `NotesImportDialog.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.08170731707317073 - nodes in this community are weakly interconnected._
- **Why does `@mui/material` connect `customTheme.ts` to `next`, `ScreenLibrary.tsx`, `frontend/package.json`, `StyledComponents.tsx`, `@mui/icons-material`, `AnimeGrid.tsx`, `manga/detail/page.tsx`, `ChapterSourcesPanel.tsx`, `BookLibrary.tsx`, `TableFilters.tsx`, `CreateAnimeModal.tsx`, `videoLibrary.ts`, `palette`, `BulkImportDialog.tsx`, `ShelfLibrary.tsx`, `anime/page.tsx`, `read/page.tsx`, `react`, `SyncProgressIndicator.tsx`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Should `ScreenLibrary.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.06758832565284179 - nodes in this community are weakly interconnected._
- **Why does `palette` connect `palette` to `next`, `ScreenLibrary.tsx`, `frontend/package.json`, `StyledComponents.tsx`, `@mui/icons-material`, `AnimeGrid.tsx`, `manga/detail/page.tsx`, `ChapterSourcesPanel.tsx`, `BookLibrary.tsx`, `TableFilters.tsx`, `AuthContext.tsx`, `react`, `BulkImportDialog.tsx`, `CreateAnimeModal.tsx`, `customTheme.ts`, `videoLibrary.ts`, `ShelfLibrary.tsx`, `anime/page.tsx`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **Should `frontend/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.053109713487071976 - nodes in this community are weakly interconnected._