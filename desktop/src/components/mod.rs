//! Bileşen kütüphanesi. Her modül kendi stilini (`CSS` ya da `css()`) taşır; `theme::stylesheet`
//! hepsini tek stil sayfasında birleştirir. Bileşenlerin tüm durumları (hover, odak, seçili,
//! devre dışı, yükleniyor, hata) "Tasarım sistemi" sayfasında görülebilir.

pub mod anime_grid;
pub mod anime_panel;
pub mod badge;
pub mod button;
pub mod feedback;
pub mod filter;
pub mod form;
pub mod icon;
pub mod input;
pub mod media;
pub mod menu;
pub mod notifications;
pub mod overlay;
pub mod pagination;
pub mod rating;
pub mod salon_player;
pub mod settings;
pub mod shell;
pub mod sortable;
pub mod table;
pub mod tabs;
pub mod toast;
pub mod tooltip;
pub mod video;

pub use anime_grid::AnimeGrid;
pub use anime_panel::AnimeDetailPanel;
pub use badge::{StatCard, StatusBadge, UserAvatar};
pub use button::{Button, ButtonVariant, IconButton};
pub use feedback::{CardSkeleton, EmptyState, ErrorState, RowSkeleton};
pub use filter::{FilterChip, FilterPanel};
pub use form::{ComboBox, DateField, SegmentOption, Segmented};
pub use icon::{Icon, IconName};
pub use input::{DraftField, Normalizer, SearchInput, TextField};
pub use media::{MediaCard, MediaGrid, MediaMetadata, MediaPoster};
pub use menu::{ContextItem, ContextMenu, Dropdown, MenuOption};
pub use overlay::{ConfirmationDialog, Modal, ModalSize};
pub use pagination::Pagination;
pub use rating::RatingControl;
pub use settings::{SettingsPanel, SettingsRow, Toggle};
pub use shell::{AccountMenu, NavigationItem, PageHeader, Sidebar, TopBar};
pub use sortable::{SortableItem, SortableList};
pub use table::{ActionAccess, AnimeAction, AnimeColumn, AnimeSort, AnimeTable, GenreChips, TableViewSettings};
pub use tabs::{TabBar, TabItem};
pub use toast::ToastHost;
pub use tooltip::{Tooltip, TooltipPlacement};

/// Sabit stil parçaları
pub const STYLES: &[&str] = &[
    shell::CSS,
    notifications::CSS,
    video::CSS,
    salon_player::CSS,
    button::CSS,
    input::CSS,
    menu::CSS,
    filter::CSS,
    form::CSS,
    tabs::CSS,
    pagination::CSS,
    rating::CSS,
    badge::CSS,
    settings::CSS,
    overlay::CSS,
    toast::CSS,
    tooltip::CSS,
    feedback::CSS,
    sortable::CSS,
    anime_panel::CSS,
    anime_grid::CSS,
];

/// Token'lardan üretilen stil parçaları (ölçüleri Rust hesaplarıyla aynı olmak zorunda olanlar)
pub fn generated_styles() -> Vec<String> {
    vec![media::css(), table::css()]
}
