//! The window kit of the Quarter apps. One look for all of them: our own title bar, warm light and neutral dark
//! colours, real icons, quiet controls, short motion and a slim scrollbar. Apps bring only their own content. The layout
//! above those parts is shared too: `dock` for tool windows, `tabs` for the editor's tabs,
//! `everywhere` for one search box over all an app has, `status` for the bar at the bottom, `scale` for sizes.

mod account;
pub mod timing;
#[cfg(feature = "signin")]
pub mod signin;
pub mod alive;
pub mod area;
pub mod ask;
pub mod assets;
pub mod brand;
pub mod chart;
pub mod crash;
pub mod disk;
pub mod dock;
pub mod drafts;
pub mod everywhere;
pub mod follow;
pub mod input;
pub mod inputs;
pub mod jobs;
pub mod look;
pub mod menu;
pub mod motion;
pub mod palette;
pub mod part;
pub mod pieces;
pub mod place;
pub mod plan;
pub mod report;
pub mod save;
pub mod size;
pub mod start_menu;
pub mod hands;
pub mod scale;
pub mod scroll;
pub mod settings;
pub mod solid;
pub mod status;
pub mod tabs;
pub mod titlebar;
pub mod tokens;
pub mod versions;
pub mod waves;
pub mod work;

pub use alive::{busy, busy_mark, hello, pop};
pub use assets::{Assets, load_fonts};
pub use follow::FollowsFocus;
pub use look::*;
pub use settings::{Prefs, bar_buttons, code_line, code_size, prefs, theme_for};
pub use motion::{Glide, appear};
pub use scroll::{BarMark, BarState, Scrolls, scrollbar};
pub use titlebar::{control, frame, title_bar, tool_title, window_options};
