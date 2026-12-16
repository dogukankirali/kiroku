//! Kiroku masaüstü uygulaması.
//!
//! Arayüz tamamen Rust ile yazılır ve Dioxus Native (Blitz + Vello) ile çizilir; WebView,
//! tarayıcı motoru ya da JavaScript kullanılmaz. Mimari: docs/desktop/ARCHITECTURE.md

pub mod anilist;
pub mod anilist_detail;
pub mod anilist_manga;
pub mod api;
pub mod app;
pub mod components;
pub mod config;
pub mod discover;
pub mod error;
pub mod fixtures;
pub mod logging;
pub mod manga_library;
pub mod models;
pub mod native;
pub mod pages;
pub mod router;
pub mod state;
pub mod subtitle_search;
pub mod theme;
pub mod updater;
pub mod utils;
pub mod video_library;
