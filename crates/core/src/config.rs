//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::agents::Maker;
use crate::color::Color;
use crate::feeds::Town;
use crate::stash::Stash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(
    /// Where the quick search appears.
    FindAt { Upper, Middle, Top, Bottom, Left, Right, Pointer }
);
choice!(FindSize { Normal, Small, Large, Larger, Huge });
choice!(FindWidth { Normal, Narrow, Wide });
choice!(
    /// The order of the to-dos.
    TodoSort { Own, Name, Date }
);
choice!(Repeat { Never, Daily, Weekly });
choice!(
    /// Where the bar starts to come in from behind its edge, and where it leaves last. Left and right are the top and the bottom
    /// of an upright one.
    ComesFrom { Auto, Middle, Left, Right, Pointer }
);

impl ComesFrom {
    /// Not chosen, a bar that hides comes to the pointer, which called it. One that always stays comes out of its middle.
    pub fn for_bar(self, hide: Hide) -> ComesFrom {
        match (self, hide) {
            (ComesFrom::Auto, Hide::Never) => ComesFrom::Middle,
            (ComesFrom::Auto, _) => ComesFrom::Pointer,
            (chosen, _) => chosen,
        }
    }
}
impl FindSize {
    pub fn factor(self) -> f32 {
        match self {
            FindSize::Small => 0.85,
            FindSize::Normal => 1.0,
            FindSize::Large => 1.25,
            FindSize::Larger => 1.5,
            FindSize::Huge => 1.8,
        }
    }
}
impl FindWidth {
    pub fn factor(self) -> f32 {
        match self {
            FindWidth::Narrow => 0.8,
            FindWidth::Normal => 1.0,
            FindWidth::Wide => 1.35,
        }
    }
}
choice!(
    /// Clipboard placement is independent of other widgets. Pill follows the bar's original policy.
    ClipsAt { Caret, Pointer, Middle, Pill }
);
choice!(
    /// Where on the screen the bar is. At the left and the right it stands upright.
    Edge { Bottom, Top, Left, Right }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// An app with several windows: a click goes to the next one, shows all to choose from, or each has its own icon.
    Several { Next, Show, Apart }
);
choice!(
    /// Which apps show their windows while somebody points at them.
    Previews { Always, Several, Never }
);
choice!(
    /// What is under the icon of an open app. Without marks there is still one when the app wants attention.
    Marks { Dots, Lines, None }
);
choice!(
    /// What the wheel does over an app of the bar: nothing, go through its windows, or change how loud it is.
    Wheel { Nothing, Windows, Volume }
);
choice!(
    /// Where on the bar an island is: in the row in the middle of the screen, or in one of those at its ends.
    Zone { Middle, Left, Right }
);
choice!(
    /// Ready-made places for the islands: all in the middle, or Start and the apps on the left and the clock on the right.
    Layout { Middle, Windows }
);
choice!(
    /// Whether the bar lies on one strip of glass from side to side: never, while a window fills the screen, or always.
    Backing { Off, Filled, Always }
);
choice!(
    /// Where Alt+Tab opens.
    SwitcherAt { Middle, Bar }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which screens tell about something new: all with a bar, the main one, or the one that is worked on.
    TellOn { All, Main, Used }
);
choice!(
    /// The corner for standalone cards. Off is the legacy value for the home pill.
    Corner { Off, TopLeft, TopRight, BottomLeft, BottomRight }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other or side by side, or also numbers, with symbols or names.
    Detail { Rings, Apart, Numbers, Marks, Names }
);
choice!(
    /// Which news of the agents in a program the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Showing { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How much the meters say: all, a ring with one number, or only the number.
    Meters { Full, Compact, Number }
);
choice!(
    /// What the pill shows while nothing is going on. `Weather` is the date until there is a forecast. `Nothing`: the pill is not on
    /// the bar until there is something to say.
    AtRest { Greeting, Date, Weather, Words, Dot, Nothing }
);
choice!(
    /// How the virtual desktops look on their island.
    Desks { Dots, Numbers }
);
choice!(
    /// What the wheel does over the bar: change the volume, over the pill and the status, or go to another virtual desktop.
    Scrolling { Volume, Desktops }
);
choice!(
    /// When the status island names the language of the keyboard. `Auto`: when there is something to choose from.
    Shows { Auto, Always, Never }
);
choice!(
    /// What the status island shows, unless it is hidden. The microphone and the camera only while they are in use.
    Symbol { Clock, Weather, Network, Sound, Battery, Microphone, Camera }
);
choice!(
    /// When the battery has its percentage next to it.
    Percentage { Always, Low, Never }
);
choice!(
    /// Keep the regional and alternate-calendar options alongside Gregorian taskbar presets.
    DateShows { Day, Windows, Full, Iso, MonthDay, Weekday, Custom, Off }
);
choice!(BatteryLook { Classic, Ring, Rounded });
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// The thin line around the glass.
    Border { Normal, Clear, Off }
);
choice!(Theme { Dark, Light, Auto });
choice!(
    /// Whether things move: as Windows is told to, in any case, or not at all.
    Animations { Windows, On, Off }
);
choice!(MotionStyle { Springy, Calm });
choice!(
    /// Whether to go easy on the battery: while Windows does, in any case, or never.
    Saving { Windows, Always, Never }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(
    /// The day a week begins with. `Auto`: the one Windows has for the region.
    Week { Auto, Monday, Saturday, Sunday }
);
choice!(
    /// The calendars a day can be shown in. `Off` is only for the second one.
    Calendar { Off, Gregorian, Persian, Islamic, Hebrew, Chinese, Vietnamese, Korean }
);
choice!(ChinaCalendar { Auto, On, Off });
impl Calendar {
    /// Those whose months can be the ones on show.
    pub const MAIN: [Self; 4] = [Self::Gregorian, Self::Persian, Self::Islamic, Self::Hebrew];
}
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// How Start shows all apps: as tiles, or as a list under letters.
    AppsAs { Grid, List, Compact }
);
choice!(
    /// Where the keyboard opens Start. Clicking the logo always uses its own capsule.
    StartAt { Capsule, Middle, Button }
);
choice!(
    /// What the Start button looks like. `Picture`: the one chosen for it under `icons`.
    StartButton { Windows11, Windows10, Squares, Smooth, Picture, Hidden }
);
choice!(StartSize { Small, Normal, Large });
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Qwant, Startpage, Ecosia, Kagi, Own });

impl Engine {
    /// Those with an address of their own.
    pub const KNOWN: [(Engine, &str, &str); 8] = [
        (Engine::Google, "Google", "https://www.google.com/search?q=%s"),
        (Engine::DuckDuckGo, "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
        (Engine::Bing, "Bing", "https://www.bing.com/search?q=%s"),
        (Engine::Brave, "Brave", "https://search.brave.com/search?q=%s"),
        (Engine::Qwant, "Qwant", "https://www.qwant.com/?q=%s"),
        (Engine::Startpage, "Startpage", "https://www.startpage.com/do/search?q=%s"),
        (Engine::Ecosia, "Ecosia", "https://www.ecosia.org/search?q=%s"),
        (Engine::Kagi, "Kagi", "https://kagi.com/search?q=%s"),
    ];
}

/// The site of an address to search with, which has `%s` where the words go.
pub fn site(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let plain = |s: &str| !s.contains(|c: char| c.is_whitespace() || c.is_control());
    (!host.is_empty() && !host.contains(['%', '@']) && path.contains("%s") && plain(rest)).then(|| host.strip_prefix("www.").unwrap_or(host))
}

impl SearchCfg {
    /// What searches the web, and its address for `q`. Without a usable address of one's own it is the first of the known ones.
    pub fn web(&self, q: &str) -> (&str, String) {
        let known = Engine::KNOWN.iter().find(|k| k.0 == self.engine).map(|k| (k.1, k.2));
        let own = || site(&self.own).map(|name| (name, self.own.as_str()));
        let (name, address) = known.or_else(own).unwrap_or((Engine::KNOWN[0].1, Engine::KNOWN[0].2));
        (name, address.replace("%s", &crate::search::encode(q)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Start,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Electricity,
    Wallpaper,
    Tray,
    Desktops,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Start,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Electricity,
        Island::Wallpaper,
        Island::Tray,
        Island::Desktops,
        Island::ShowDesktop,
    ];
    /// Those that measure the computer.
    pub fn meter(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    /// The logo keeps its place even when the Start button is hidden.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Start | Island::Status)
    }
}

/// A tile of quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tile {
    Network,
    Bluetooth,
    Sound,
    Power,
    Vpn,
    Quiet,
    Focus,
    Theme,
    Screenshot,
    ColourPicker,
    NightLight,
    DarkMode,
    Airplane,
    Hotspot,
    BatterySaver,
    Microphones,
    Cast,
    Project,
    Accessibility,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[
        Tile::Network,
        Tile::Bluetooth,
        Tile::Sound,
        Tile::Power,
        Tile::Vpn,
        Tile::Quiet,
        Tile::Focus,
        Tile::Theme,
        Tile::Screenshot,
        Tile::ColourPicker,
        Tile::NightLight,
        Tile::DarkMode,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::BatterySaver,
        Tile::Microphones,
        Tile::Cast,
        Tile::Project,
        Tile::Accessibility,
    ];
    /// The wide ones come first, and also say how things stand.
    pub fn wide(self) -> bool {
        matches!(self, Tile::Network | Tile::Bluetooth | Tile::Sound | Tile::Power | Tile::Vpn)
    }
}

/// A list without the names that this version does not know. They come from a newer one, or are typos.
fn known<'a, D: Deserializer<'a>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<toml::Value>::deserialize(d)?.into_iter().filter_map(|v| v.try_into().ok()).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub switcher: Switcher,
    pub quick: QuickCfg,
    pub status: Status,
    pub pill: PillCfg,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub tools: Tools,
}

/// Something of Windows another program can stand in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    TaskManager,
    Files,
    Settings,
}
/// Explicit third-party paths take precedence over the built-in tools.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub own_files: bool,
    /// Filter the current WinRust folder as the user types instead of jumping to a prefix.
    pub typing_filters: bool,
    pub own_tasks: bool,
    /// Optional per-user association while the program is running.
    pub redirect_folders: bool,
    pub task_manager: String,
    pub file_manager: String,
    /// Gets the address of the page, such as `ms-settings:display`.
    pub settings: String,
}
impl Default for Tools {
    fn default() -> Self {
        Self { own_files: true, typing_filters: false, own_tasks: true, redirect_folders: false, task_manager: String::new(), file_manager: String::new(), settings: String::new() }
    }
}

impl Tools {
    pub fn take_files(&self) -> bool {
        self.own_files || self.chosen(Tool::Files).is_some()
    }
    pub fn take_tasks(&self) -> bool {
        self.own_tasks || self.chosen(Tool::TaskManager).is_some()
    }
    pub fn take_folders(&self) -> bool {
        self.redirect_folders && self.own_files && self.chosen(Tool::Files).is_none()
    }

    pub fn slot(&mut self, t: Tool) -> &mut String {
        match t {
            Tool::TaskManager => &mut self.task_manager,
            Tool::Files => &mut self.file_manager,
            Tool::Settings => &mut self.settings,
        }
    }
    /// The path of the program that was chosen. "Copy as path" puts quotes around it.
    pub fn chosen(&self, t: Tool) -> Option<&str> {
        let p = match t {
            Tool::TaskManager => &self.task_manager,
            Tool::Files => &self.file_manager,
            Tool::Settings => &self.settings,
        };
        Some(p.trim().trim_matches('"').trim()).filter(|p| !p.is_empty())
    }
}
impl Tool {
    /// Whose work it is to open this, and the words the program gets for it.
    pub fn of(target: &str, folder: bool) -> Option<(Tool, String)> {
        let low = target.to_lowercase();
        if low.starts_with("ms-settings:") {
            // A notification may have written it. After a space or a quote the program would take the rest for options of its own.
            return (!target.contains(|c: char| c.is_whitespace() || c == '"')).then(|| (Tool::Settings, target.to_owned()));
        }
        match low.rsplit('\\').next() {
            Some("taskmgr.exe") => Some((Tool::TaskManager, String::new())),
            Some("explorer.exe") => Some((Tool::Files, String::new())),
            // After a single backslash the quote would belong to the path, as in "D:\".
            _ if folder => Some((Tool::Files, format!("\"{target}{}\"", if target.ends_with('\\') { "\\" } else { "" }))),
            _ => None,
        }
    }
}

/// Up to 0.6 there were four sizes, and they had names.
fn percent<'a, D: serde::Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(f32),
        Name(String),
    }
    Ok(match Size::deserialize(d)? {
        Size::Number(n) => n,
        Size::Name(n) if n == "small" => 88.0,
        Size::Name(n) if n == "large" => 114.0,
        Size::Name(n) if n == "larger" => 130.0,
        Size::Name(_) => 100.0,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub terminal: bool,
    pub run_window: bool,
    pub home_key: u8,
    pub choose_files: bool,
    pub same_share: bool,
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    /// Of everything Smooth shows, in per cent.
    #[serde(deserialize_with = "percent")]
    pub size: f32,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clips_at: ClipsAt,
    pub snip_key: bool,
    pub print_screen: bool,
    /// Win+S opens our search, not that of Windows.
    pub search_key: bool,
    pub find_key: bool,
    /// Opt in only after disabling the equivalent Windows gestures.
    pub touchpad_gestures: bool,
    pub clock: Clock,
    pub week: Week,
    /// What months, days and years are counted by.
    pub calendar: Calendar,
    /// Another one, whose days stand below those of the month.
    pub second_calendar: Calendar,
    /// Mainland China labels and holiday schedule on the Gregorian calendar.
    pub china_calendar: ChinaCalendar,
    /// Check for new schedules only when that calendar is in use.
    pub holiday_updates: bool,
    pub welcomed: bool,
    /// A separate channel preference. P1 always wrote updates=false for the disabled
    /// upstream channel. Persist an explicit opt-out from personal releases independently.
    #[serde(rename = "personal_updates")]
    pub updates: bool,
}

/// Alt+Tab, unless it is left to Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub place: SwitcherAt,
    /// Pointing at a window does not choose it.
    pub by_click: bool,
    /// Leave out the windows on other screens.
    pub this_screen: bool,
    /// Alt and the key above Tab goes through the windows of the app in front.
    pub same_app: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub old_files: bool,
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// How dark the shadows are, in per cent. At 0 there are none.
    pub shadows: f32,
    /// How round the corners of islands and panels are, in per cent. At 0 they are square.
    pub corners: f32,
    pub border: Border,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub animations: Animations,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub saving: Saving,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub extra_height: u8,
    pub widen: bool,
    pub widths: BTreeMap<Island, u16>,
    pub comes_from: ComesFrom,
    pub edge: Edge,
    /// The islands in the middle, and those at the two ends of the screen, each from left to right. None is there twice.
    pub order: Vec<Island>,
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    /// Neither islands nor apps can be dragged to another place.
    pub locked: bool,
    /// Saved middle-row pill centre relative to each display's centre, in logical pixels.
    pub locked_at: BTreeMap<String, f32>,
    pub same_height: bool,
    pub all_screens: bool,
    /// What is different on single screens, by a name that stays the same when the computer starts again.
    pub screens: BTreeMap<String, OnScreen>,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Retained in saved settings so older versions also keep the bar in place.
    pub floating_panels: bool,
    pub hide: Hide,
    /// The edge lights up under the pointer that calls the bar.
    pub edge_glow: bool,
    /// A thin line stays at the edge while the bar is hidden.
    pub line: bool,
    /// It comes out while a program wants the user.
    pub on_alert: bool,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// How far the bar is from the edge of the screen, in units of the interface.
    pub distance: f32,
    pub backing: Backing,
    /// Opaque edge-to-edge shelf with each island retaining its own shape.
    pub separate_capsules: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// How many times its size an icon has under the pointer.
    pub growth: f32,
    /// Icons hop on a click, while an app starts and when it wants attention.
    pub hop: bool,
    /// Icons that are full squares, such as those of many games, get round corners.
    pub round_icons: bool,
    /// Behind the apps.
    pub recycle_bin: bool,
    pub app_glow: bool,
    pub middle_click_closes: bool,
    pub several: Several,
    pub wheel: Wheel,
    pub wheel_reversed: bool,
    pub gap_around: bool,
    /// Keep the resting pill off the bar unless an allowed player is playing.
    pub pill_only_playing: bool,
    pub marks: Marks,
    /// So many apps that were used lately stay at the end.
    pub recent: u8,
    /// Their titles next to the icons, when each window has its own.
    pub titles: bool,
    pub labels: bool,
    /// The menu of an app has what the app offers there: recent folders, things to do.
    pub jumps: bool,
    /// The numbers and small pictures programs put on their icons, such as unread messages.
    pub badges: bool,
    pub previews: Previews,
    /// Show a window whole while pointing at its preview.
    pub peek: bool,
    pub meters: Meters,
    pub disk: DiskShows,
    /// Which drive the disk island is about, by its letter. Empty is the first one, `all` all of them together.
    pub drive: String,
    /// The id of the network adapter to measure. Empty is the one that leads to the internet.
    pub adapter: String,
    /// Speeds as those who sell connections tell them, in bits.
    pub bits: bool,
    pub desktops: Desks,
    pub scrolling: Scrolling,
    pub gpu: GpuShows,
    /// The name of the graphics card to measure. Empty is the busiest one.
    pub card: String,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    /// Last manual order, including unpinned programs. Entries here never start or pin an app.
    pub app_order: Vec<String>,
    pub hidden_apps: Vec<String>,
    /// Apps whose windows are shown even if they ask to be left out.
    pub always_show: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The profiles of browsers among the pins and `hidden_apps`, for when they have no window to ask.
    pub profiles: BTreeMap<String, Profile>,
    /// Start follows the bar until its first edit.
    pub start_button: StartButton,
    /// Preferred side of Apps for older layouts and explicit placement. The saved rows take precedence.
    pub start_on_left: bool,
    pub start_pins: Option<crate::start::StartPins>,
    /// Legacy Smooth Desktop app id → folder name, consumed once pins are known.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub start_folders: BTreeMap<String, String>,
    /// Persistent notification icon identities, in the order they were pinned: `guid:…`, or what `tray_key` says.
    pub tray_pins: Vec<String>,
    /// The others the way somebody has put them. New ones come last.
    pub tray_order: Vec<String>,
    /// Apps that are brought back by their icon in the notification area while they have no window. Starting them again would
    /// give a second one.
    pub by_tray: Vec<String>,
    /// Those that nobody wants to see.
    pub tray_hidden: Vec<String>,
    /// An arrow next to the pinned ones opens the others, instead of the quick settings.
    pub tray_arrow: bool,
}

/// Where a screen differs from the others. What is not said here follows the settings for all of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnScreen {
    /// There is no bar on it.
    pub off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide: Option<Hide>,
    /// Islands that are left out there.
    pub without: Vec<Island>,
}

impl Bar {
    pub const HEIGHT_MAX: u8 = 24;
    pub const WIDER_MAX: f32 = 320.0;
    /// How much wider an island is than what is in it. An upright bar is as wide as it is.
    pub fn wider(&self, i: Island) -> f32 {
        if !self.widen || self.edge.upright() { 0.0 } else { self.widths.get(&i).map_or(0.0, |w| f32::from(*w).min(Self::WIDER_MAX)) }
    }
    pub fn set_wider(&mut self, i: Island, by: f32) {
        match by.clamp(0.0, Self::WIDER_MAX).round() as u16 {
            0 => self.widths.remove(&i),
            w => self.widths.insert(i, w),
        };
    }
    pub const ALL_DRIVES: &'static str = "all";
    /// The drives the disk island is about. One that is not there may come back; until then it is the first.
    pub fn drives<'a, T>(&self, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        let one = |d: &T| self.drive.len() == 1 && self.drive.starts_with(letter(d));
        match all.iter().find(|d| one(d)) {
            Some(d) => std::slice::from_ref(d),
            None if self.drive == Self::ALL_DRIVES => all,
            None => &all[..all.len().min(1)],
        }
    }
    /// Which of the screens have a bar, by their place in the list; the main one comes first in it. There is always a
    /// bar, for without any nobody could get to the settings, and which screens are connected changes.
    pub fn bars(&self, all: &[&str]) -> Vec<usize> {
        let on = |k: &str| self.all_screens && self.screens.get(k).is_none_or(|s| !s.off);
        let v: Vec<usize> = (0..all.len()).filter(|n| on(all[*n])).collect();
        if v.is_empty() {
            (0..all.len().min(1)).collect()
        } else {
            v
        }
    }
    /// Give a screen a bar or take it away. The last one stays.
    pub fn toggle_screen(&mut self, screen: &str, all: &[&str]) {
        let on = self.bars(all);
        // One that only stood in for the others has a bar of its own from here on.
        for n in &on {
            self.on_screen(all[*n], |s| s.off = false);
        }
        let has = on.iter().any(|n| all[*n] == screen);
        self.on_screen(screen, |s| s.off = has && on.len() > 1);
    }
    /// Change what is different on one screen. Nothing is kept of a screen that is like all the others.
    pub fn on_screen(&mut self, screen: &str, f: impl FnOnce(&mut OnScreen)) {
        let mut s = self.screens.remove(screen).unwrap_or_default();
        f(&mut s);
        if s != OnScreen::default() {
            self.screens.insert(screen.to_owned(), s);
        }
    }
    pub fn hide_on(&self, screen: &str) -> Hide {
        self.screens.get(screen).and_then(|s| s.hide).unwrap_or(self.hide)
    }
    /// Whether an island that is on the bar is on that of this screen too.
    pub fn is_on(&self, i: Island, screen: &str) -> bool {
        self.screens.get(screen).is_none_or(|s| !s.without.contains(&i))
    }
    /// The rows of the bar, in the order in which they are on the screen.
    pub const ZONES: [Zone; 3] = [Zone::Left, Zone::Middle, Zone::Right];
    pub fn row(&self, z: Zone) -> &Vec<Island> {
        match z {
            Zone::Left => &self.left,
            Zone::Middle => &self.order,
            Zone::Right => &self.right,
        }
    }
    fn row_mut(&mut self, z: Zone) -> &mut Vec<Island> {
        match z {
            Zone::Left => &mut self.left,
            Zone::Middle => &mut self.order,
            Zone::Right => &mut self.right,
        }
    }
    /// Every island that is switched on, from left to right.
    pub fn islands(&self) -> impl Iterator<Item = Island> + '_ {
        Self::ZONES.into_iter().flat_map(|z| self.row(z).iter().copied())
    }
    /// Which row an island is in, if it is on the bar at all.
    pub fn zone(&self, i: Island) -> Option<Zone> {
        Self::ZONES.into_iter().find(|z| self.row(*z).contains(&i))
    }
    /// Show an island in that row, or take it off the bar. A new one joins on the side of the middle, so that
    /// whatever is in the corner stays there. Only the button for the desktop belongs into the corner itself.
    pub fn put(&mut self, i: Island, to: Option<Zone>) {
        if self.zone(i) == to {
            return;
        }
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| *x != i);
        }
        let Some(z) = to else { return };
        let row = self.row_mut(z);
        row.insert(if z == Zone::Right && i != Island::ShowDesktop { 0 } else { row.len() }, i);
    }
    /// Move an island into a row, behind another one there, or to its beginning.
    pub fn move_to(&mut self, i: Island, to: Zone, after: Option<Island>) {
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| *x != i);
        }
        let row = self.row_mut(to);
        let at = after.and_then(|a| row.iter().position(|x| *x == a)).map_or(0, |n| n + 1);
        row.insert(at, i);
    }
    /// Only explicit placement or migration should move Start next to Apps. A drag of either is independent.
    pub fn place_start(&mut self, before: bool) {
        self.start_on_left = before;
        let Some(zone) = self.zone(Island::Apps) else { return };
        for z in Self::ZONES {
            self.row_mut(z).retain(|i| *i != Island::Start);
        }
        let row = self.row_mut(zone);
        if let Some(at) = row.iter().position(|i| *i == Island::Apps) {
            row.insert(at + usize::from(!before), Island::Start);
        }
    }
    /// Which of the ready-made layouts this is, in whatever order the islands are.
    pub fn layout(&self) -> Option<Layout> {
        if self.left.is_empty() && self.right.iter().all(|i| *i == Island::ShowDesktop) {
            return Some(Layout::Middle);
        }
        let at = [(Island::Start, Zone::Left), (Island::Apps, Zone::Left), (Island::Pill, Zone::Middle), (Island::Status, Zone::Right)];
        let windows = self.left.iter().all(|i| matches!(i, Island::Start | Island::Apps)) && at.iter().any(|(i, _)| self.zone(*i).is_some()) && at.iter().all(|(i, z)| self.zone(*i).is_none_or(|x| x == *z));
        windows.then_some(Layout::Windows)
    }
    /// Put the islands that are there into the places of a ready-made layout. Nothing changes if it is this one already.
    pub fn arrange(&mut self, to: Layout) {
        if self.layout() == Some(to) {
            return;
        }
        self.locked_at.clear();
        use Island::*;
        let is = |i: &Island| self.zone(*i).is_some();
        let widgets = || self.islands().filter(|i| !i.fixed() && !matches!(i, Tray | ShowDesktop));
        let status = [Tray, Status].into_iter().filter(is);
        (self.left, self.order, self.right) = match to {
            Layout::Middle => {
                // As at the beginning: desktop controls and limits follow the apps, other widgets precede the clock.
                let row = widgets().filter(|i| !matches!(i, Desktops | Ai)).chain(status).chain([Pill, Apps].into_iter().filter(is)).chain(widgets().filter(|i| matches!(i, Desktops | Ai)));
                (vec![], row.collect(), [ShowDesktop].into_iter().filter(is).collect())
            }
            Layout::Windows => ([Apps].into_iter().filter(is).collect(), [Pill].into_iter().filter(is).collect(), widgets().chain(status).chain([ShowDesktop].into_iter().filter(is)).collect()),
        };
        self.place_start(self.start_on_left);
    }
    /// The islands of the beginning in their places. What was pinned to the bar stays pinned.
    pub fn reset_layout(&mut self) {
        let new = Bar::default();
        (self.left, self.order, self.right) = (new.left, new.order, new.right);
        self.start_on_left = new.start_on_left;
        self.app_order.clear();
        self.locked_at.clear();
        self.place_tray();
        for s in self.screens.values_mut() {
            s.without.clear();
        }
    }
    /// Whether there is something for the island of the tray.
    pub fn has_tray(&self) -> bool {
        self.tray_arrow || !self.tray_pins.is_empty()
    }
    /// What is pinned needs an island. It starts next to the clock, wherever that is.
    pub fn place_tray(&mut self) {
        if self.zone(Island::Tray).is_none() && self.has_tray() {
            let row = self.row_mut(self.zone(Island::Status).unwrap_or_default());
            let at = row.iter().position(|i| *i == Island::Status).unwrap_or(0);
            row.insert(at, Island::Tray);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.drop_tray(key, &TrayDrop::Pin(None));
        }
    }
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else {
            self.tray_pins.retain(|k| k != key);
            self.tray_hidden.push(key.to_owned());
        }
    }
    /// What letting go of a dragged tray icon does to the pins. The order in the panels is up to `tray_order`.
    pub fn drop_tray(&mut self, key: &str, to: &TrayDrop) {
        match to {
            TrayDrop::Keep | TrayDrop::Among(_) => return,
            TrayDrop::Pin(Some(before)) if before == key => return,
            _ => self.tray_pins.retain(|k| k != key),
        }
        if let TrayDrop::Pin(before) = to {
            let at = before.as_ref().and_then(|b| self.tray_pins.iter().position(|k| k == b)).unwrap_or(self.tray_pins.len());
            self.tray_pins.insert(at, key.to_owned());
            self.tray_hidden.retain(|k| k != key);
            self.place_tray();
        }
    }
    fn repair(&mut self) {
        // Older profiles defaulted to replacing the button with its panel.
        self.floating_panels = true;
        let mut seen = std::collections::HashSet::new();
        // Who puts an island at one end by hand need not take it out of the middle.
        for z in [Zone::Left, Zone::Right, Zone::Middle] {
            self.row_mut(z).retain(|i| seen.insert(*i));
        }
        for (must, at) in [(Island::Pill, self.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !seen.contains(&must) {
                self.order.insert(at.min(self.order.len()), must);
            }
        }
        // Up to 1.1.0 Start was part of Apps. Migrate it once, after Apps itself has a valid row.
        if !seen.contains(&Island::Start) {
            self.place_start(self.start_on_left);
        }
        for s in self.screens.values_mut() {
            // The pill is what comes out when the rest of the bar is hidden.
            s.without.retain(|i| *i != Island::Pill);
        }
        self.screens.retain(|_, s| *s != OnScreen::default());
        let mut seen = std::collections::HashSet::new();
        self.app_order.retain(|id| !id.is_empty() && seen.insert(id.clone()));
        let (pins, hidden, start) = (&self.pins, &self.hidden_apps, &self.start_pins);
        self.profiles.retain(|id, _| pins.iter().flatten().chain(hidden).any(|p| p == id) || start.as_ref().is_some_and(|s| s.contains(id)));
        for keys in [&mut self.tray_pins, &mut self.tray_order, &mut self.tray_hidden] {
            let mut seen = std::collections::HashSet::new();
            *keys = keys.iter().map(|k| lasting(k)).filter(|k| seen.insert(k.clone())).collect();
        }
        for ids in [&mut self.hidden_apps, &mut self.always_show] {
            let mut seen = std::collections::HashSet::new();
            ids.retain(|id| seen.insert(id.clone()));
        }
        self.tray_hidden.retain(|k| !self.tray_pins.contains(k));
        self.distance = if self.distance.is_finite() { self.distance.clamp(0.0, Bar::DISTANCE_MAX).round() } else { 8.0 };
        self.growth = if self.growth.is_finite() { self.growth.clamp(Bar::GROWTH_MIN, Bar::GROWTH_MAX) } else { 1.4 };
        self.recent = self.recent.min(Bar::RECENT_MAX);
        self.icon_size = if self.icon_size.is_finite() { self.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
    }
}

/// How a tray icon without a GUID is remembered: by its owner, such as `app:chat`, and the number it has there. Some programs take
/// the handle of a window or an address in memory for that number, and have another one after every start. Nobody counts that
/// far, so a large number is left out.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}
/// The same for one that was written down with such a number.
fn lasting(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}

/// Where a tray icon on the pointer would go.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TrayDrop {
    /// Letting go changes nothing.
    #[default]
    Keep,
    /// Onto the bar, before that pin or last.
    Pin(Option<String>),
    /// Off the bar.
    Out,
    /// In a panel, to the place of that one.
    Among(String),
}

/// A browser as one of its profiles, in the words of the windows of that profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The browser.
    pub app: String,
    pub name: String,
    /// The file of its icon, if it has one.
    pub icon: String,
    /// The command line that opens a window of this profile.
    pub command: String,
}

impl Profile {
    /// The program that opens it, and what to tell it.
    pub fn start(&self) -> (String, String) {
        crate::removal::split(&self.command, |p| Path::new(p).is_file())
    }
}

impl Bar {
    pub const DISTANCE_MAX: f32 = 24.0;
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const GROWTH_MIN: f32 = 1.1;
    pub const GROWTH_MAX: f32 = 1.8;
    pub const RECENT_MAX: u8 = 5;

    /// How far an icon really grows: big ones have less room before they lie on their neighbours.
    pub fn grows(&self) -> f32 {
        self.growth.min(47.0 / self.icon_size)
    }
}

/// What the island with the clock shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub seconds: bool,
    pub date: DateShows,
    /// The date goes below the time.
    pub two_lines: bool,
    /// Swap the two cells. Default is date then time in a row, or time above date in a column.
    pub reverse_clock: bool,
    /// Both cells share a type scale in device-independent pixels.
    pub clock_size: u8,
    pub clock_weight: u16,
    pub date_format: String,
    pub time_format: String,
    /// A click on the clock opens the calendar, and not all that the pill has.
    pub calendar: bool,
    pub hidden: Vec<Symbol>,
    pub battery: BatteryLook,
    pub battery_percent: Percentage,
    /// A ring for the battery of each Bluetooth device that is connected.
    pub devices: bool,
    pub keyboard: Shows,
    /// The pill names the new language when it changes.
    pub keyboard_pill: bool,
}
impl Status {
    /// Only ask the shell for second-by-second updates while a second is visible.
    pub fn ticks_seconds(&self) -> bool {
        if self.time_format.is_empty() {
            self.seconds
        } else {
            self.time_format.contains('s')
        }
    }

    /// With so much left a battery is low.
    pub const LOW: u8 = 20;
    pub fn shows(&self, s: Symbol) -> bool {
        !self.hidden.contains(&s)
    }
    pub fn show(&mut self, s: Symbol, on: bool) {
        self.hidden.retain(|x| *x != s);
        if !on {
            self.hidden.push(s);
        }
    }
    /// Is the language of the keyboard worth a place, with these layouts to choose from? One that writes in two ways is
    /// enough.
    pub fn names_keyboard(&self, layouts: &[isize]) -> bool {
        match self.keyboard {
            Shows::Auto => layouts.len() > 1 || layouts.iter().any(|l| crate::keyboard::writes_two_ways(*l)),
            Shows::Always => true,
            Shows::Never => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillCfg {
    pub at_rest: AtRest,
    /// For `AtRest::Words`. Empty: the greeting.
    pub words: String,
    /// Show the brightness, and not the bubble of Windows.
    pub brightness: bool,
    /// Caps Lock, Num Lock and another sound output show for a moment.
    pub changes: bool,
    pub music: bool,
    /// Players whose music it leaves out, by the names Windows has for them.
    pub quiet: Vec<String>,
    /// Keys for the music while it is pointed at.
    pub keys: bool,
    /// A line that shows how far the song is.
    pub progress: bool,
    /// A click on the music opens the player alone, not all of Home.
    pub player: bool,
    /// The words of the song, line by line. They come from the internet.
    pub lyrics: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickCfg {
    /// Those that are shown, in their order.
    #[serde(deserialize_with = "known")]
    pub tiles: Vec<Tile>,
    /// Write on the sliders how far they are.
    pub percent: bool,
    /// The brightness slider sets every screen, and not only the one it is on.
    pub all_screens: bool,
    /// Play the sound of Windows when the volume slider is let go.
    pub chime: bool,
    /// What can be pulled out, while there is something.
    pub drives: bool,
}

impl QuickCfg {
    pub fn toggle(&mut self, t: Tile) {
        if self.tiles.contains(&t) {
            self.tiles.retain(|x| *x != t);
        } else {
            self.tiles.push(t);
        }
    }
    /// Change places with the one before or after it. Wide ones and small ones stand apart.
    pub fn step(&mut self, t: Tile, back: bool) {
        let alike: Vec<usize> = (0..self.tiles.len()).filter(|i| self.tiles[*i].wide() == t.wide()).collect();
        let Some(n) = alike.iter().position(|i| self.tiles[*i] == t) else { return };
        if let Some(to) = if back { n.checked_sub(1) } else { Some(n + 1) }.and_then(|m| alike.get(m)) {
            self.tiles.swap(alike[n], *to);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub todo_sort: TodoSort,
    pub media: bool,
    /// The pill shows a new song for a moment, whatever else it has to say.
    pub new_songs: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// The break that starts by itself afterwards; 0 for none.
    pub break_minutes: i64,
    /// Minutes on the two buttons for a timer.
    pub timers: [i64; 2],
    /// So many minutes before an event the pill tells; 0 for never.
    pub remind_minutes: i64,
    /// Ring when a timer ends, instead of a short sound.
    pub ring: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
    /// How clean the air is, too.
    pub air: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub position: FindAt,
    pub width: FindWidth,
    pub size: FindSize,
    pub rows: u8,
    pub engine: Engine,
    /// The address of a search of one's own, with `%s` in it.
    pub own: String,
    pub files: bool,
    /// Ask the program Everything for them while it is running.
    pub everything: bool,
    /// The Windows key and the button open the Start menu of Windows.
    pub windows_start: bool,
    pub start_at: StartAt,
    pub start_size: StartSize,
    pub pinned: bool,
    pub recent: bool,
    /// Buttons for the user's own folders at the bottom of Start.
    pub places: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    pub apps_as: AppsAs,
    /// The list has the folders of the Start menu of Windows.
    pub folders: bool,
    /// App ids that are not among them; the search still finds those.
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// Quiet while others can see the screen.
    pub quiet_shared: bool,
    /// Enable app notifications. Keep the original TOML key for older profiles.
    pub in_pill: bool,
    /// Cards stay outside the bar, even when the home pill is hidden.
    pub card: Corner,
    /// Keep the banners of Windows off the screen meanwhile.
    pub only_ours: bool,
    /// Tell about a window that flashes, too.
    pub flashing: bool,
    /// Where, while the bar is on every screen.
    pub screen: TellOn,
    pub codes: bool,
    /// Also over a video or a game.
    pub over_full: bool,
    pub seconds: u32,
    /// Those of T3 Code.
    pub agents: Agents,
    /// The sessions of GitHub Copilot, and those of OpenCode.
    pub copilot: Agents,
    pub opencode: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// Offer downloaded files on a card.
    pub downloads: bool,
    pub muted: Vec<String>,
    /// Apps whose flashing means nothing. Their notifications still count.
    pub no_flash: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    /// Direct BLE MAC / meter ID (e.g. `AA:BB:CC:DD:EE:FF`) or HTTP/Tailscale meter API URL.
    pub meter_url: String,
    /// Optional comma-separated Mijia BLE sensor MACs for direct Bluetooth mode (`Label=MAC` or `MAC`).
    pub meter_sensors: String,
    /// Optional remote recharge page URL opened from the electricity meter panel.
    pub meter_recharge_url: String,
    pub clipboard: bool,
    /// Leave out what looks like a key, a token or a private key.
    pub skip_secrets: bool,
    /// Days after which it is forgotten, except for what is kept; 0 for never.
    pub forget_days: u32,
    /// How many texts and files are remembered; pictures are fewer, see `Stash::pictures`.
    pub remember: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask Claude Code itself, which starts it for a moment. The same for Codex.
    pub ask_claude: bool,
    pub ask_codex: bool,
    /// Read what Orca writes down.
    pub orca: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// The session and the week next to each other, whatever `number` says.
    pub both: bool,
    pub count: Count,
    pub detail: Detail,
    /// In the panel one card for each service, with its accounts in short lines.
    pub grouped: bool,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Showing>,
}

impl General {
    pub fn chinese_calendar(&self, language: &str) -> bool {
        self.calendar == Calendar::Gregorian
            && match self.china_calendar {
                ChinaCalendar::Auto => language == "zh-cn" && matches!(self.second_calendar, Calendar::Off | Calendar::Chinese),
                ChinaCalendar::On => true,
                ChinaCalendar::Off => false,
            }
    }

    pub const SIZE_MIN: f32 = 70.0;
    pub const SIZE_MAX: f32 = 150.0;
    /// The size for a place on the slider. It moves in steps, so that a whole number is easy to hit.
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE_MIN + (Self::SIZE_MAX - Self::SIZE_MIN) * v) / 5.0).round() * 5.0
    }
}
impl Default for General {
    fn default() -> Self {
        Self {
            terminal: false,
            run_window: false,
            home_key: 0,
            choose_files: false,
            same_share: false,
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: 100.0,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clips_at: ClipsAt::Caret,
            snip_key: false,
            print_screen: false,
            search_key: true,
            find_key: true,
            touchpad_gestures: false,
            clock: Clock::Auto,
            week: Week::Auto,
            calendar: Calendar::Gregorian,
            second_calendar: Calendar::Off,
            china_calendar: ChinaCalendar::Auto,
            holiday_updates: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            old_files: false,
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            shadows: 100.0,
            corners: 100.0,
            border: Border::Normal,
            accent: String::new(),
            font: String::new(),
            animations: Animations::Windows,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            saving: Saving::Windows,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            extra_height: 0,
            widen: false,
            widths: BTreeMap::new(),
            comes_from: ComesFrom::Auto,
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Start, Desktops, Ai],
            left: vec![],
            right: vec![],
            locked: false,
            locked_at: BTreeMap::new(),
            same_height: false,
            all_screens: true,
            screens: BTreeMap::new(),
            apps_on: AppsOn::Everywhere,
            floating_panels: true,
            hide: Hide::Never,
            edge_glow: true,
            line: false,
            on_alert: false,
            reserve_space: true,
            distance: 8.0,
            backing: Backing::Always,
            separate_capsules: true,
            icon_size: 26.0,
            magnify: true,
            growth: 1.4,
            hop: true,
            round_icons: false,
            recycle_bin: false,
            app_glow: true,
            middle_click_closes: false,
            several: Several::Next,
            wheel: Wheel::Nothing,
            wheel_reversed: false,
            gap_around: false,
            pill_only_playing: false,
            marks: Marks::Dots,
            recent: 0,
            titles: false,
            labels: true,
            jumps: true,
            badges: true,
            previews: Previews::Always,
            peek: false,
            meters: Meters::Full,
            disk: DiskShows::Free,
            drive: String::new(),
            adapter: String::new(),
            bits: false,
            desktops: Desks::Dots,
            scrolling: Scrolling::Volume,
            gpu: GpuShows::Load,
            card: String::new(),
            pins: None,
            app_order: vec![],
            hidden_apps: vec![],
            always_show: vec![],
            icons: BTreeMap::new(),
            start_button: StartButton::Windows11,
            start_on_left: false,
            profiles: BTreeMap::new(),
            start_pins: None,
            start_folders: BTreeMap::new(),
            tray_pins: vec![],
            tray_order: vec![],
            by_tray: vec![],
            tray_hidden: vec![],
            tray_arrow: false,
        }
    }
}
impl Default for QuickCfg {
    fn default() -> Self {
        use Tile::*;
        Self {
            tiles: vec![Network, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, ColourPicker, NightLight, Cast, Accessibility],
            percent: false,
            all_screens: false,
            chime: false,
            drives: true,
        }
    }
}
impl Default for Status {
    fn default() -> Self {
        Self {
            seconds: false,
            date: DateShows::Day,
            two_lines: false,
            reverse_clock: false,
            clock_size: 13,
            clock_weight: 400,
            date_format: String::new(),
            time_format: String::new(),
            calendar: false,
            hidden: vec![],
            battery: BatteryLook::Classic,
            battery_percent: Percentage::Always,
            devices: false,
            keyboard: Shows::Auto,
            keyboard_pill: true,
        }
    }
}
impl Default for PillCfg {
    fn default() -> Self {
        Self { at_rest: AtRest::Greeting, words: String::new(), brightness: true, changes: false, music: true, quiet: vec![], keys: true, progress: false, player: false, lyrics: false }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            todo_sort: TodoSort::Own,
            media: true,
            new_songs: false,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
            break_minutes: 0,
            timers: [5, 15],
            remind_minutes: 0,
            ring: false,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius, air: false }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            position: FindAt::Upper,
            width: FindWidth::Normal,
            size: FindSize::Normal,
            rows: 7,
            engine: Engine::Google,
            own: String::new(),
            files: true,
            everything: false,
            windows_start: false,
            start_at: StartAt::Capsule,
            start_size: StartSize::Normal,
            pinned: true,
            recent: true,
            places: false,
            all_apps: true,
            apps_as: AppsAs::Grid,
            folders: false,
            hidden: vec![],
        }
    }
}
impl Alerts {
    pub fn of(&self, by: Maker) -> Agents {
        match by {
            Maker::T3 => self.agents,
            Maker::Copilot => self.copilot,
            Maker::OpenCode => self.opencode,
        }
    }
    pub fn any_agents(&self) -> bool {
        Maker::ALL.iter().any(|m| self.of(*m) != Agents::Off)
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            quiet_shared: true,
            in_pill: true,
            card: Corner::BottomRight,
            only_ours: true,
            flashing: false,
            screen: TellOn::All,
            codes: true,
            over_full: false,
            seconds: 6,
            agents: Agents::Off,
            copilot: Agents::Off,
            opencode: Agents::Off,
            shots: true,
            downloads: false,
            muted: vec![],
            no_flash: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self {
            github: String::new(),
            calendars: vec![],
            meter_url: crate::meter::DEFAULT_URL.into(),
            meter_sensors: String::new(),
            meter_recharge_url: String::new(),
            clipboard: true,
            skip_secrets: true,
            forget_days: 0,
            remember: Stash::OTHERS,
        }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            claude: true,
            codex: true,
            ask_claude: false,
            ask_codex: false,
            orca: false,
            sources: vec![],
            number: Number::Fullest,
            both: false,
            count: Count::Left,
            detail: Detail::Rings,
            grouped: false,
            warn: true,
            accounts: BTreeMap::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            switcher: section(&t, "switcher"),
            quick: section(&t, "quick"),
            status: section(&t, "status"),
            pill: section(&t, "pill"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            tools: section(&t, "tools"),
        };
        // A 1.0.6 file serialised the old defaults too. Only migrate those defaults once.
        if t.get("bar").is_some_and(|b| b.get("separate_capsules").is_none()) {
            if c.bar.backing == Backing::Off {
                c.bar.backing = Backing::Always;
            }
            if c.bar.start_button == StartButton::Smooth {
                c.bar.start_button = StartButton::Windows11;
            }
        }
        // An omitted row comes from Bar::default(), not an explicit choice of where Start belongs.
        if t.get("bar").is_some_and(|b| b.get("order").is_none()) {
            c.bar.order.retain(|i| *i != Island::Start);
        }
        // Up to 0.6 there was one row, and at its end the button for the desktop went to the corner by itself.
        if t.get("bar").is_some_and(|b| b.get("right").is_none()) && c.bar.order.last() == Some(&Island::ShowDesktop) {
            c.bar.put(Island::ShowDesktop, Some(Zone::Right));
        }
        // Up to 0.6 a week began on Monday or on Sunday, whatever Windows said.
        if let Some(monday) = t.get("general").filter(|g| g.get("week").is_none()).and_then(|g| g.get("week_starts_monday")?.as_bool()) {
            c.general.week = if monday { Week::Monday } else { Week::Sunday };
        }
        c.repair();
        c
    }
    /// Without ours, those of Windows are all there is.
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        if !Calendar::MAIN.contains(&self.general.calendar) {
            self.general.calendar = Calendar::Gregorian;
        }
        self.bar.extra_height = self.bar.extra_height.min(Bar::HEIGHT_MAX);
        self.search.rows = self.search.rows.clamp(3, 10);
        if self.general.home_key > 3 { self.general.home_key = 0; }
        let size = &mut self.general.size;
        *size = if size.is_finite() { size.clamp(General::SIZE_MIN, General::SIZE_MAX).round() } else { 100.0 };
        self.bar.repair();
        // Off meant "inside the pill". Map this retired destination only
        // once. Preserve explicit corners, their banner preference and opt-outs.
        if self.alerts.card == Corner::Off {
            self.alerts.card = Corner::BottomRight;
            if self.alerts.in_pill {
                self.alerts.only_ours = true;
            }
        }
        let mut seen = std::collections::HashSet::new();
        self.quick.tiles.retain(|t| seen.insert(*t));
        self.bar.locked_at.retain(|_, x| self.bar.locked && x.is_finite());
        if !self.bar.start_folders.is_empty() && self.bar.start_pins.is_none() {
            self.bar.start_pins = self.bar.pins.as_deref().map(crate::start::StartPins::from_bar);
        }
        if let Some(pins) = &mut self.bar.start_pins {
            pins.adopt(&std::mem::take(&mut self.bar.start_folders));
            pins.repair();
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        for part in [&mut self.look.shadows, &mut self.look.corners] {
            *part = if part.is_finite() { part.clamp(0.0, 100.0).round() } else { 100.0 };
        }
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.status.clock_size = self.status.clock_size.clamp(11, 15);
        if !matches!(self.status.clock_weight, 400 | 500 | 600 | 700) {
            self.status.clock_weight = 400;
        }
        for pattern in [&mut self.status.date_format, &mut self.status.time_format] {
            if !pattern.is_empty() {
                *pattern = pattern.trim().chars().filter(|c| !c.is_control()).take(40).collect();
            }
        }
        for ids in [&mut self.alerts.muted, &mut self.alerts.no_flash] {
            let mut seen = std::collections::HashSet::new();
            ids.retain(|id| seen.insert(id.clone()));
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.break_minutes = self.home.break_minutes.clamp(0, 60);
        self.home.remind_minutes = self.home.remind_minutes.clamp(0, 24 * 60);
        self.home.timers = self.home.timers.map(|m| m.clamp(1, 180));
        self.feeds.remember = self.feeds.remember.clamp(10, 1000);
        self.feeds.meter_url = crate::meter::normalize_source(&self.feeds.meter_url);
        self.feeds.meter_sensors = self.feeds.meter_sensors.trim().to_string();
        self.feeds.meter_recharge_url = crate::meter::normalize_url(&self.feeds.meter_recharge_url);
    }
    /// The settings after somebody else changed the file. `None` while it is not whole: an editor may be halfway through, and a slip
    /// must not throw away what is in use.
    pub fn changed(text: &str) -> Option<Config> {
        let t = text.trim_start_matches('\u{feff}');
        (!t.trim().is_empty() && t.parse::<toml::Table>().is_ok()).then(|| Config::parse(t))
    }
    /// Settings from a file that the user picked. `None` if there are none in it, so that a wrong file does not reset everything.
    pub fn given(text: &str) -> Option<Config> {
        let t: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
        let ours = toml::Table::try_from(Config::default()).ok()?;
        t.iter().any(|(k, v)| v.is_table() && ours.contains_key(k)).then(|| Config::parse(text.trim_start_matches('\u{feff}')))
    }
    /// The same with one thing changed, written like `status.date="full"`.
    pub fn with(&self, change: &str) -> Option<Config> {
        let mut t = toml::Table::try_from(self).ok()?;
        let new = change.parse::<toml::Table>().ok()?;
        for (section, keys) in new {
            t.get_mut(&section)?.as_table_mut()?.extend(keys.try_into::<toml::Table>().ok()?);
        }
        Some(Config::parse(&t.to_string()))
    }
    /// The same with these keys as they are at first. They are written like `bar.hide`.
    pub fn reset(&self, keys: &[&str]) -> Config {
        let (Ok(mut t), Ok(first)) = (toml::Table::try_from(self), toml::Table::try_from(Config::default())) else { return self.clone() };
        for (section, key) in keys.iter().filter_map(|k| k.split_once('.')) {
            let Some(part) = t.get_mut(section).and_then(|s| s.as_table_mut()) else { continue };
            match first.get(section).and_then(|s| s.get(key)) {
                Some(v) => part.insert(key.into(), v.clone()),
                None => part.remove(key),
            };
        }
        let mut c = Config::parse(&t.to_string());
        if keys.contains(&"bar.order") {
            // What is pinned stays, and has to be somewhere.
            c.bar.place_tray();
        }
        c
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    /// What the settings file says.
    pub fn text(&self) -> std::io::Result<String> {
        toml::to_string_pretty(self).map_err(std::io::Error::other)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn personal_desktop_controls_round_trip_and_opt_in_independently() {
        let mut c = Config::parse("[tools]\nown_files=true\n[bar]\nextra_height=120\n[search]\nrows=80");
        assert!(c.tools.own_files);
        assert!(!c.general.choose_files && !c.general.terminal && !c.general.run_window);
        assert_eq!((c.bar.extra_height, c.search.rows), (Bar::HEIGHT_MAX, 10));
        c.bar.set_wider(Island::Cpu, 9000.0);
        assert_eq!(c.bar.wider(Island::Cpu), 0.0);
        c.bar.widen = true;
        assert_eq!(c.bar.wider(Island::Cpu), Bar::WIDER_MAX);
        c.general.choose_files = true;
        c.general.terminal = true;
        c.search.apps_as = AppsAs::Compact;
        c.search.position = FindAt::Pointer;
        c.home.todo_sort = TodoSort::Date;
        assert_eq!(Config::parse(&c.text().unwrap()), c);
        let reset = c.reset(&["general.choose_files", "bar.widths"]);
        assert!(!reset.general.choose_files && reset.general.terminal && reset.tools.own_files);
        assert_eq!(reset.bar.wider(Island::Cpu), 0.0);
    }
    #[test]
    fn folder_filter_and_hover_preserve_old_settings() {
        let old = Config::parse("[tools]\nown_files = true\n[bar]\nlabels = false");
        assert!(!old.tools.typing_filters && old.bar.app_glow);
        let mut cfg = old.clone();
        cfg.tools.typing_filters = true;
        cfg.bar.app_glow = false;
        assert_eq!(Config::parse(&cfg.text().unwrap()), cfg);
        assert_eq!(cfg.reset(&["tools.typing_filters", "bar.app_glow"]), old);
    }
    #[test]
    fn clipboard_placement_and_capture_keys_upgrade_independently() {
        let old = Config::parse("[general]\nclips_key = false");
        assert!(!old.general.clips_key && !old.general.snip_key && !old.general.print_screen);
        assert_eq!(old.general.clips_at, ClipsAt::Caret);
        for &placement in ClipsAt::ALL {
            for (win, print) in [(true, false), (false, true), (true, true)] {
                let mut cfg = old.clone();
                cfg.general.clips_at = placement;
                cfg.general.snip_key = win;
                cfg.general.print_screen = print;
                assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
                assert_eq!(cfg.reset(&["general.clips_at", "general.snip_key", "general.print_screen"]), old);
            }
        }
    }
    use super::*;
    #[test]
    fn start_logo_styles_round_trip_without_losing_the_chosen_picture() {
        let mut cfg = Config::default();
        assert_eq!(cfg.bar.start_button, StartButton::Windows11);
        cfg.bar.icons.insert("start:".into(), r"C:\Pictures\logo.png".into());
        for &style in StartButton::ALL {
            cfg.bar.start_button = style;
            let saved = Config::parse(&cfg.text().unwrap());
            assert_eq!(saved.bar.start_button, style);
            assert_eq!(saved.bar.icons, cfg.bar.icons);
        }
    }

    #[test]
    fn personal_defaults_use_the_bar_and_both_tools_without_changing_folder_associations() {
        let c = Config::default();
        assert!(c.general.replace_taskbar && c.general.find_key && c.bar.all_screens);
        assert!(c.bar.order.contains(&Island::Desktops));
        assert!(c.tools.take_files() && c.tools.take_tasks() && !c.tools.take_folders());
        assert!(c.general.updates);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn personal_bar_migrates_old_defaults_once_and_preserves_explicit_new_choices() {
        let mut c = Config::parse("[bar]\nbacking='off'\nstart_button='smooth'\n[search]\nstart_at='pill'\nrecent=false");
        assert_eq!((c.bar.backing, c.bar.separate_capsules, c.bar.start_button), (Backing::Always, true, StartButton::Windows11));
        assert_eq!(c.search.start_at, StartAt::Capsule);
        assert!(!c.search.recent);
        c.bar.backing = Backing::Off;
        c.bar.start_button = StartButton::Smooth;
        assert_eq!(Config::parse(&c.text().unwrap()), c);
        let chosen = Config::parse("[bar]\nbacking='filled'\nstart_button='picture'\n[search]\nstart_at='middle'");
        assert_eq!((chosen.bar.backing, chosen.bar.start_button, chosen.search.start_at), (Backing::Filled, StartButton::Picture, StartAt::Middle));
    }

    #[test]
    fn legacy_upstream_choice_does_not_control_personal_releases() {
        let mut c = Config::parse("[general]\nupdates = false\n");
        assert!(c.general.updates);
        c.general.updates = false;
        let saved = c.text().unwrap();
        assert!(saved.contains("personal_updates = false"));
        assert!(!Config::parse(&saved).general.updates);
        assert!(c.reset(&["general.personal_updates"]).general.updates);
    }

    #[test]
    fn imported_settings_do_not_override_an_explicit_tool() {
        let mut c = Config::parse("[general]\nupdates = true\n[tools]\nredirect_folders = true\nfile_manager = 'C:\\Other.exe'\n");
        assert!(c.general.updates);
        assert!(c.tools.take_files() && !c.tools.take_folders());
        c.tools.file_manager.clear();
        assert!(c.tools.take_folders());
        c.tools.own_files = false;
        c.tools.own_tasks = false;
        assert!(!c.tools.take_folders() && !c.tools.take_tasks() && !c.tools.take_files());
    }

    #[test]
    fn a_reset_touches_only_what_it_names() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.tray_pins = vec!["vpn".into()];
        (c.bar.hide, c.bar.icon_size, c.look.tint) = (Hide::Always, 30.0, 0.9);
        let new = c.reset(&["bar.hide", "look.tint"]);
        assert_eq!(new, Config { look: Look { tint: Look::default().tint, ..c.look.clone() }, bar: Bar { hide: Bar::default().hide, ..c.bar.clone() }, ..c.clone() });
        assert_eq!(c.reset(&["bar.pins", "bar.none", "none.at_all"]).bar.pins, None);
        assert_eq!((c.bar.zone(Island::Tray), c.reset(&["bar.order"]).bar.zone(Island::Tray)), (None, Some(Zone::Middle)));
    }
    #[test]
    fn taskbar_formats_preserve_old_defaults_and_round_trip() {
        let mut c = Config::parse("[status]\nseconds = true\ndate = 'full'\ntwo_lines = true");
        assert!(c.status.ticks_seconds() && c.status.two_lines && c.status.date == DateShows::Full);
        assert_eq!((c.status.clock_size, c.status.clock_weight), (13, 400));
        c.status.date = DateShows::Custom;
        c.status.date_format = " yyyy年M月d日\n ".into();
        c.status.time_format = "HH:mm".into();
        c.status.reverse_clock = true;
        c.status.clock_size = 99;
        c.status.clock_weight = 550;
        c.repair();
        assert_eq!(c.status.date_format, "yyyy年M月d日");
        assert_eq!((c.status.clock_size, c.status.clock_weight), (15, 400));
        assert!(!c.status.ticks_seconds());
        c.status.seconds = false;
        c.status.time_format = "tt h:mm:ss".into();
        c.status.clock_weight = 500;
        assert!(c.status.ticks_seconds());
        assert_eq!(Config::parse(&c.text().unwrap()).status, c.status);
    }
    #[test]
    fn timers_of_ones_own_stay_sensible() {
        let c = Config::parse("[home]\nbreak_minutes = 999\ntimers = [0, 45]\n");
        assert_eq!((c.home.break_minutes, c.home.timers, c.home.focus_minutes), (60, [1, 45], 25));
    }
    #[test]
    fn tiles_from_another_version_do_not_take_the_others_along() {
        use Tile::*;
        let c = Config::parse("[quick]\ntiles = [\"sound\", \"teleport\", \"night-light\", 7, \"sound\"]");
        assert_eq!(c.quick.tiles, [Sound, NightLight]);
        assert_eq!(Config::parse("[quick]\ntiles = []").quick.tiles, []);
        assert_eq!(Config::parse("[quick]\ntiles = 3").quick, QuickCfg::default());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_tile_changes_places_only_with_its_like() {
        use Tile::*;
        let mut q = QuickCfg { tiles: vec![Network, Quiet, Sound, Focus], ..Default::default() };
        q.step(Sound, true);
        assert_eq!(q.tiles, [Sound, Quiet, Network, Focus]);
        q.step(Quiet, false);
        assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        // The first and the last have nobody there, and one that is not shown has no place.
        for (t, back) in [(Sound, true), (Network, false), (Quiet, false), (Cast, true)] {
            q.step(t, back);
            assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        }
        q.toggle(Focus);
        q.toggle(Cast);
        assert_eq!(q.tiles, [Sound, Network, Quiet, Cast]);
    }
    #[test]
    fn a_drive_that_is_gone_can_come_back() {
        let shown = |bar: &str, all: &'static str| {
            let bar = Config::parse(&format!("[bar]\ndrive = '{bar}'")).bar;
            bar.drives(&all.chars().collect::<Vec<_>>(), |d| *d).iter().collect::<String>()
        };
        assert_eq!([shown("", "ACD"), shown("D", "ACD"), shown("all", "ACD")], ["A", "D", "ACD"]);
        assert_eq!([shown("X", "ACD"), shown("Data", "CD"), shown("D", ""), shown("", "")], ["A", "C", "", ""]);
    }
    #[test]
    fn a_program_stands_in_for_one_of_windows() {
        let all = [Tool::TaskManager, Tool::Files, Tool::Settings];
        assert!(all.iter().all(|t| Config::default().tools.chosen(*t).is_none()));
        let mut c = Config::parse("[tools]\ntask_manager = ' \"C:\\Tools\\Tasks.exe\" '\nfile_manager = '\"\"'\nsettings = 5");
        assert_eq!(all.map(|t| c.tools.chosen(t)), [Some(r"C:\Tools\Tasks.exe"), None, None]);
        *c.tools.slot(Tool::Settings) = r"D:\Set.exe".into();
        assert_eq!(c.tools.chosen(Tool::Settings), Some(r"D:\Set.exe"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn knows_what_a_program_can_stand_in_for() {
        let of = |t, folder| Tool::of(t, folder).unzip();
        assert_eq!(of("ms-settings:display", false), (Some(Tool::Settings), Some("ms-settings:display".into())));
        assert_eq!(of(r"C:\Windows\System32\Taskmgr.exe", false), (Some(Tool::TaskManager), Some(String::new())));
        assert_eq!(of(r"C:\Windows\explorer.exe", false), (Some(Tool::Files), Some(String::new())));
        assert_eq!(of(r"C:\My things", true).1.as_deref(), Some(r#""C:\My things""#));
        assert_eq!(of(r"D:\", true).1.as_deref(), Some(r#""D:\\""#));
        for other in ["https://example.org/explorer.exe?", "ms-settings-connectabledevices:devicediscovery", r"C:\a.txt", "ms-gamebar:"] {
            assert_eq!(Tool::of(other, false), None, "{other}");
        }
    }
    #[test]
    fn an_address_brings_no_options_along() {
        for more in ["ms-settings:display --run=x", "ms-settings:display\" --run=x \"", "MS-SETTINGS:display\t/x", "ms-settings:\"display\""] {
            assert_eq!(Tool::of(more, false), None, "{more}");
        }
        let page = "ms-settings:appsfeatures-app?Some.App_8wekyb3d8bbwe";
        assert_eq!(Tool::of(page, false), Some((Tool::Settings, page.into())));
    }
    #[test]
    fn one_thing_is_changed_and_the_rest_stays() {
        let c = Config::default().with("status.date = \"full\"").unwrap();
        assert_eq!(c.status, Status { date: DateShows::Full, ..Default::default() });
        assert_eq!((c.bar, c.general), Default::default());
        assert!(Config::default().with("nothing.date = 1").is_none() && Config::default().with("full").is_none());
    }
    #[test]
    fn symbols_stay_until_they_are_hidden() {
        let mut c = Config::parse("[status]\nseconds = true");
        assert!(Symbol::ALL.iter().all(|s| c.status.shows(*s)));
        c.status.show(Symbol::Sound, false);
        c.status.show(Symbol::Clock, false);
        c.status.show(Symbol::Clock, true);
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.status.hidden, c.status.seconds), (vec![Symbol::Sound], true));
        assert_eq!(Config::parse("[status]\nhidden = [\"toaster\"]\nseconds = true").status, Status { seconds: true, ..Default::default() });
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_file_that_is_not_whole_changes_nothing() {
        for t in ["", " \n", "[bar", "[bar]\nhide = "] {
            assert_eq!(Config::changed(t), None, "{t:?}");
        }
        assert_eq!(Config::changed("\u{feff}[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
        let c = Config::default();
        assert_eq!(Config::changed(&toml::to_string_pretty(&c).unwrap()), Some(c));
    }

    #[test]
    fn a_week_begins_as_before() {
        let week = |t: &str| Config::parse(t).general.week;
        assert_eq!([week(""), week("[general]\nweek_starts_monday = true"), week("[general]\nweek_starts_monday = false")], [Week::Auto, Week::Monday, Week::Sunday]);
        assert_eq!(week("[general]\nweek_starts_monday = true\nweek = \"saturday\""), Week::Saturday, "what was chosen since counts");
    }
    #[test]
    fn desktop_layout_and_legacy_folders_survive_a_restart() {
        let old = "[bar]\nlocked=true\nsame_height=true\nstart_pins=['a','b','c','d','e']\n[bar.locked_at]\npanel=-37.5\ninvalid=nan\n[bar.start_folders]\nd='Work'\nb='Work'\ne='Solo'\ngone='Missing'";
        let mut c = Config::parse(old);
        assert!(c.bar.same_height && c.bar.locked && c.bar.start_folders.is_empty());
        assert_eq!(c.bar.locked_at.len(), 1);
        assert_eq!(c.bar.locked_at["panel"], -37.5);
        let p = c.bar.start_pins.as_ref().unwrap();
        assert_eq!(p.folder(1).unwrap().apps, ["b", "d"]);
        assert_eq!(p.folder(1).unwrap().name, "Work");
        assert_eq!(p.0.len(), 4);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.locked = false;
        c.repair();
        assert!(c.bar.locked_at.is_empty());
        assert!(!Config::default().bar.same_height);
        let waiting = Config::parse("[bar.start_folders]\na='Work'");
        assert_eq!(waiting.bar.start_folders.len(), 1);
    }
    #[test]
    fn china_calendar_respects_existing_calendars_and_update_preferences() {
        let mut cfg = Config::parse("[general]\ncalendar = 'gregorian'");
        let g = &mut cfg.general;
        assert_eq!((g.china_calendar, g.holiday_updates), (ChinaCalendar::Auto, true));
        assert!(g.chinese_calendar("zh-cn") && !g.chinese_calendar("zh-tw") && !g.chinese_calendar("en"));
        g.second_calendar = Calendar::Chinese;
        assert!(g.chinese_calendar("zh-cn"));
        g.second_calendar = Calendar::Vietnamese;
        assert!(!g.chinese_calendar("zh-cn"));
        g.china_calendar = ChinaCalendar::On;
        assert!(g.chinese_calendar("en"));
        g.calendar = Calendar::Persian;
        assert!(!g.chinese_calendar("zh-cn"));
        g.calendar = Calendar::Gregorian;
        g.second_calendar = Calendar::Off;
        g.china_calendar = ChinaCalendar::Off;
        g.holiday_updates = false;
        assert!(!g.chinese_calendar("zh-cn"));
        assert_eq!(Config::parse(&cfg.text().unwrap()).general, cfg.general);
        let reset = cfg.reset(&["general.china_calendar", "general.holiday_updates"]).general;
        assert_eq!((reset.china_calendar, reset.holiday_updates), (ChinaCalendar::Auto, true));
    }
    #[test]
    fn not_every_calendar_can_be_the_main_one() {
        let of = |main: &str| Config::parse(&format!("[general]\ncalendar = \"{main}\"\nsecond_calendar = \"chinese\"")).general;
        let read = ["persian", "chinese", "off", "maya"].map(|c| (of(c).calendar, of(c).second_calendar));
        assert_eq!(read, [Calendar::Persian, Calendar::Gregorian, Calendar::Gregorian, Calendar::Gregorian].map(|c| (c, Calendar::Chinese)));
    }
    #[test]
    fn a_file_of_another_program_holds_no_settings() {
        for t in ["", "[package]\nname = \"smooth\"", "bar = 3", "[bar"] {
            assert_eq!(Config::given(t), None, "{t:?}");
        }
        assert_eq!(Config::given("[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
    }

    #[test]
    fn notification_card_migrates_only_the_legacy_pill_destination() {
        let default = Config::default();
        assert_eq!(default.alerts.card, Corner::BottomRight);
        assert!(default.hides_banners());
        let mut old = Config::parse("[alerts]\nin_pill=true\ncard='off'\nonly_ours=false\nseconds=10\nscreen='used'");
        assert_eq!((old.alerts.card, old.alerts.seconds, old.alerts.screen), (Corner::BottomRight, 10, TellOn::Used));
        assert!(old.hides_banners());
        old.alerts.only_ours = false;
        let saved = Config::parse(&toml::to_string(&old).unwrap());
        assert!(!saved.hides_banners());
        let corner = Config::parse("[alerts]\ncard='top-left'\nonly_ours=false");
        assert_eq!(corner.alerts.card, Corner::TopLeft);
        assert!(!corner.hides_banners());
        let off = Config::parse("[alerts]\nin_pill=false\ncard='off'\nonly_ours=true");
        assert!(!off.alerts.in_pill && !off.hides_banners());
    }
    #[test]
    fn old_panel_settings_keep_the_layout_and_open_beside_the_bar() {
        assert!(Config::default().bar.floating_panels);
        for flag in ["", "floating_panels = false", "floating_panels = true"] {
            let c = Config::parse(&format!("[bar]\nall_screens = false\nlocked = true\n{flag}"));
            assert!(c.bar.floating_panels && c.bar.locked && !c.bar.all_screens);
            assert_eq!(toml::Table::try_from(&c).unwrap()["bar"]["floating_panels"].as_bool(), Some(true));
        }
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.always_show.push("chat".into());
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), command: "\"C:\\b.exe\" --profile=2".into(), ..Default::default() });
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert!(!Config::parse("[bar]").bar.pill_only_playing);
        assert!(!c.bar.gap_around && !c.bar.wheel_reversed);
        c.bar.gap_around = true;
        c.bar.wheel_reversed = true;
        c.bar.pill_only_playing = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.pins = Some(vec![]);
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.profiles.is_empty(), "nobody needs it any more");
    }

    #[test]
    fn the_pill_greets_unless_told_otherwise() {
        assert_eq!(Config::parse("[pill]\nat_rest = \"fireworks\"").pill.at_rest, AtRest::Greeting);
        let mut c = Config::default();
        (c.pill.at_rest, c.pill.words) = (AtRest::Words, "Back at two".into());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_icons_stay_where_they_are_dropped() {
        let mut b = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]").bar;
        let before = |k: &str| TrayDrop::Pin(Some(k.into()));
        b.drop_tray("a", &TrayDrop::Pin(None));
        assert!(b.tray_pins == ["a"] && b.zone(Island::Tray).is_some());
        b.drop_tray("b", &before("a"));
        b.drop_tray("c", &before("a"));
        b.drop_tray("a", &before("b"));
        assert_eq!(b.tray_pins, ["a", "b", "c"], "a pin moves");
        for nothing in [TrayDrop::Keep, before("c"), TrayDrop::Among("a".into())] {
            b.drop_tray("c", &nothing);
        }
        b.drop_tray("x", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["a", "b", "c"]);
        b.drop_tray("a", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["b", "c"]);
    }
    #[test]
    fn a_tray_icon_is_pinned_or_hidden() {
        let mut b = Config::default().bar;
        b.toggle_tray_pin("a");
        b.toggle_tray_pin("b");
        b.toggle_tray_hidden("a");
        assert!(b.tray_pins == ["b"] && b.tray_hidden == ["a"]);
        b.toggle_tray_pin("a");
        assert!(b.tray_pins == ["b", "a"] && b.tray_hidden.is_empty(), "whoever pins it wants to see it");
    }
    #[test]
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C), "the handle of a window");
        // What earlier versions have written down, with a number for every start.
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]
            tray_order = ["app:chat:2", "class:Some:Window:7340038"]
            tray_hidden = ["app:synth:99999", "app:chat:2", "app:old:88888"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
        assert_eq!(c.bar.tray_order, ["app:chat:2", "class:Some:Window:any"]);
        assert_eq!(c.bar.tray_hidden, ["app:chat:2", "app:old:any"], "what is pinned is not hidden");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // Separate slots for multiple icons from one app stay distinct through parse and save.
        let multi = Config::parse(
            r#"[bar]
            tray_pins = ["app:hwinfo64:any#2", "app:chat:1#2"]
            tray_order = ["app:hwinfo64:any", "app:hwinfo64:any#2"]
            tray_hidden = ["app:hwinfo64:any", "app:chat:1"]"#,
        );
        assert_eq!(multi.bar.tray_pins, ["app:hwinfo64:any#2", "app:chat:1#2"]);
        assert_eq!(multi.bar.tray_hidden, ["app:hwinfo64:any", "app:chat:1"]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&multi).unwrap()), multi);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn start_logo_migrates_once_and_can_move_independently_across_zones() {
        use Island::*;
        for before in [true, false] {
            let mut c = Config::parse(&format!("[bar]\nright=['cpu','apps','status']\norder=['pill']\nstart_on_left={before}"));
            let expected = if before { [Cpu, Start, Apps, Status] } else { [Cpu, Apps, Start, Status] };
            assert_eq!(c.bar.right, expected);
            c.bar.move_to(Start, Zone::Middle, Some(Pill));
            c.bar.start_button = StartButton::Hidden;
            let mut saved = Config::parse(&c.text().unwrap());
            assert_eq!(saved, c);
            assert_eq!(saved.bar.order, [Pill, Start]);
            assert_eq!(saved.bar.right, [Cpu, Apps, Status]);
            saved.bar.start_button = StartButton::Windows11;
            saved.bar.repair();
            assert_eq!(saved.bar.order, [Pill, Start]);
            saved.bar.place_start(!before);
            assert_eq!(saved.bar.start_on_left, !before);
            saved.bar.place_start(before);
            assert_eq!(saved.bar.right, expected);
            assert_eq!(saved.bar.islands().filter(|i| *i == Start).count(), 1);
            saved.bar.reset_layout();
            assert_eq!(saved.bar.order, Bar::default().order);
            assert_eq!(saved.bar.start_on_left, Bar::default().start_on_left);
        }
        let partial = Config::parse("[bar]\nleft=['apps']\nstart_on_left=true");
        assert_eq!(partial.bar.left, [Start, Apps]);
        let duplicates = Config::parse("[bar]\nleft=['start','start']\norder=['apps','pill','start','status']\nright=['start']");
        assert_eq!(duplicates.bar.left, [Start]);
        assert_eq!(duplicates.bar.islands().filter(|i| *i == Start).count(), 1);
    }
    #[test]
    fn manual_positions_survive_config_round_trip_without_changing_pins() {
        use Island::*;
        let mut c = Config::parse("[bar]\nleft=['apps']\norder=['cpu','pill','memory']\nright=['status','desktops']\npins=['editor']");
        c.bar.move_to(Pill, Zone::Right, Some(Status));
        c.bar.move_to(Memory, Zone::Left, None);
        c.bar.move_to(Apps, Zone::Middle, Some(Cpu));
        c.bar.app_order = vec!["terminal".into(), "editor".into(), "terminal".into()];
        let mut restored = Config::parse(&c.text().unwrap());
        assert_eq!(restored.bar.left, [Memory, Start]);
        assert_eq!(restored.bar.order, [Cpu, Apps]);
        assert_eq!(restored.bar.right, [Status, Pill, Desktops]);
        assert_eq!(restored.bar.app_order, ["terminal", "editor"]);
        assert_eq!(restored.bar.pins, c.bar.pins);
        restored.bar.reset_layout();
        assert!(restored.bar.app_order.is_empty());
        assert_eq!(restored.bar.pins, c.bar.pins);
    }
    #[test]
    fn an_island_is_in_one_row_only() {
        use Island::*;
        let mut c = Config::parse("[bar]\nleft = ['disk', 'disk', 'tray']\nright = ['tray', 'status']\norder = ['disk', 'pill', 'status', 'apps', 'cpu']").bar;
        assert_eq!((&c.left[..], &c.order[..], &c.right[..]), (&[Disk, Tray][..], &[Pill, Apps, Start, Cpu][..], &[Status][..]));
        assert_eq!(c.islands().collect::<Vec<_>>(), [Disk, Tray, Pill, Apps, Start, Cpu, Status]);
        c.put(Github, Some(Zone::Right));
        c.put(ShowDesktop, Some(Zone::Right));
        c.put(Memory, Some(Zone::Right));
        assert_eq!(c.right, [Memory, Github, Status, ShowDesktop], "the corner keeps what is in it");
        c.put(Disk, Some(Zone::Middle));
        c.put(Disk, Some(Zone::Middle));
        c.put(Cpu, None);
        assert_eq!((&c.left[..], &c.order[..], c.zone(Cpu)), (&[Tray][..], &[Pill, Apps, Start, Disk][..], None));
        c.move_to(Pill, Zone::Left, None);
        c.move_to(Apps, Zone::Left, Some(Tray));
        assert_eq!((&c.left[..], &c.order[..]), (&[Pill, Tray, Apps][..], &[Start, Disk][..]));
        // What the bar cannot do without comes back into the middle.
        c.left.clear();
        c.repair();
        assert_eq!(c.order, [Start, Pill, Disk, Apps]);
        let all = Config { bar: c, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&all).unwrap()), all);
    }
    #[test]
    fn the_button_for_the_desktop_keeps_its_corner() {
        use Island::*;
        let old = Config::parse("[bar]\norder = ['status', 'pill', 'apps', 'show-desktop']").bar;
        assert_eq!((&old.order[..], &old.right[..]), (&[Status, Pill, Apps, Start][..], &[ShowDesktop][..]));
        // Elsewhere it was one of the row, and so it is wherever somebody has put it since.
        let old = Config::parse("[bar]\norder = ['show-desktop', 'status', 'pill', 'apps']").bar;
        assert_eq!((old.order[0], old.right.len()), (ShowDesktop, 0));
        assert_eq!(Config::parse("[bar]\nright = []\norder = ['status', 'pill', 'apps', 'show-desktop']").bar.order[4], ShowDesktop);
    }
    #[test]
    fn a_ready_made_layout_moves_what_is_there() {
        use Island::*;
        let mut b = Bar::default();
        assert_eq!(b.layout(), Some(Layout::Middle));
        b.put(Github, Some(Zone::Middle));
        b.put(ShowDesktop, Some(Zone::Right));
        b.toggle_tray_pin("app:chat:1");
        b.arrange(Layout::Windows);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[Apps, Start][..], &[Pill][..], &[Disk, Memory, Cpu, Desktops, Ai, Github, Tray, Status, ShowDesktop][..]));
        // Choosing it again leaves alone what was moved since.
        b.right.swap(0, 1);
        b.arrange(Layout::Windows);
        assert_eq!((b.layout(), b.right[0]), (Some(Layout::Windows), Memory));
        b.arrange(Layout::Middle);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Memory, Disk, Cpu, Github, Tray, Status, Pill, Apps, Start, Desktops, Ai][..], &[ShowDesktop][..]));
        b.put(Status, Some(Zone::Right));
        assert_eq!(b.layout(), None);
        b.reset_layout();
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Disk, Memory, Cpu, Tray, Status, Pill, Apps, Start, Desktops, Ai][..], &[][..]));
    }
    #[test]
    fn arranging_a_layout_keeps_hidden_islands_hidden() {
        use Island::*;
        // Default bar has ShowDesktop, Tray, and extra widgets hidden: Middle -> Windows -> Middle keeps them hidden.
        let mut b = Bar::default();
        b.arrange(Layout::Windows);
        assert_eq!(b.layout(), Some(Layout::Windows));
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[Apps, Start][..], &[Pill][..], &[Disk, Memory, Cpu, Desktops, Ai, Status][..]));
        b.arrange(Layout::Middle);
        assert_eq!(b.layout(), Some(Layout::Middle));
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Disk, Memory, Cpu, Status, Pill, Apps, Start, Desktops, Ai][..], &[][..]));

        // Windows -> Middle -> Windows preserves hidden islands as well.
        b.arrange(Layout::Windows);
        b.put(Disk, None);
        b.put(Ai, None);
        b.arrange(Layout::Middle);
        assert_eq!((b.layout(), &b.left[..], &b.order[..], &b.right[..]), (Some(Layout::Middle), &[][..], &[Memory, Cpu, Status, Pill, Apps, Start, Desktops][..], &[][..]));
        b.arrange(Layout::Windows);
        assert_eq!((b.layout(), &b.left[..], &b.order[..], &b.right[..]), (Some(Layout::Windows), &[Apps, Start][..], &[Pill][..], &[Memory, Cpu, Desktops, Status][..]));

        // Hiding Apps, Pill, Status, Tray, ShowDesktop, or widgets keeps them hidden and preserves layout classification.
        for hidden in [Apps, Pill, Status] {
            let mut b = Bar::default();
            b.put(hidden, None);
            assert_eq!(b.layout(), Some(Layout::Middle), "{hidden:?}");
            b.arrange(Layout::Windows);
            assert_eq!((b.layout(), b.zone(hidden), b.zone(ShowDesktop), b.zone(Tray)), (Some(Layout::Windows), None, None, None), "{hidden:?}");
            b.arrange(Layout::Middle);
            assert_eq!((b.layout(), b.zone(hidden), b.zone(ShowDesktop), b.zone(Tray)), (Some(Layout::Middle), None, None, None), "{hidden:?}");
            b.arrange(Layout::Windows);
            assert_eq!((b.layout(), b.zone(hidden)), (Some(Layout::Windows), None), "{hidden:?}");
        }

        // Custom layouts still report None.
        let mut custom = Bar::default();
        custom.put(Apps, Some(Zone::Left));
        assert_eq!(custom.layout(), None);
        let mut custom = Bar::default();
        custom.put(Apps, None);
        custom.put(Status, Some(Zone::Right));
        custom.put(Disk, Some(Zone::Left));
        assert_eq!(custom.layout(), None);
        let mut custom = Bar::default();
        for fixed in [Apps, Pill, Status] {
            custom.put(fixed, None);
        }
        custom.put(Disk, Some(Zone::Left));
        assert_eq!(custom.layout(), None);
    }
    #[test]
    fn a_bar_on_some_screens() {
        let all = ["main", "left", "strip"];
        let mut b = Config::parse("[bar]\nmagnify = false").bar;
        assert_eq!(b.bars(&all), [0, 1, 2], "as before there was a choice");
        b.toggle_screen("strip", &all);
        assert_eq!((b.bars(&all), b.bars(&["main", "strip", "new"])), (vec![0, 1], vec![0, 2]));
        b.toggle_screen("main", &all);
        b.toggle_screen("left", &all);
        assert_eq!(b.bars(&all), [1], "the last one stays");
        // The only one with a bar is unplugged, so the main one stands in, until another is chosen beside it.
        assert_eq!(b.bars(&["main", "strip"]), [0]);
        b.toggle_screen("strip", &["main", "strip"]);
        assert_eq!((b.bars(&["main", "strip"]), b.screens.len()), (vec![0, 1], 0));
        b.all_screens = false;
        assert_eq!(b.bars(&all), [0]);
        assert!(b.bars(&[]).is_empty());
    }
    #[test]
    fn a_screen_differs_only_where_it_was_told_to() {
        let mut c = Config::parse("[bar]\nhide = 'covered'");
        c.bar.on_screen("tv", |s| s.hide = Some(Hide::Always));
        c.bar.on_screen("desk", |s| s.without = vec![Island::Disk, Island::Pill]);
        c.repair();
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        c.bar.hide = Hide::Never;
        assert_eq!((c.bar.hide_on("tv"), c.bar.hide_on("desk"), c.bar.hide_on("new")), (Hide::Always, Hide::Never, Hide::Never));
        assert_eq!((c.bar.is_on(Island::Disk, "desk"), c.bar.is_on(Island::Pill, "desk"), c.bar.is_on(Island::Disk, "tv")), (false, true, true));
        c.bar.on_screen("tv", |s| s.hide = None);
        assert!(!c.bar.screens.contains_key("tv"));
        c.bar.reset_layout();
        c.repair();
        assert!(c.bar.screens.is_empty());
        // One value of a newer version does not lose the others.
        assert!(Config::parse("[bar]\nedge = 'top'\n[bar.screens.tv]\nhide = 'later'").bar.edge == Edge::Top);
    }
    #[test]
    fn a_size_with_a_name_is_understood() {
        for (raw, is) in
            [("'small'", 88.0), ("'normal'", 100.0), ("'large'", 114.0), ("'larger'", 130.0), ("'huge'", 100.0), ("85", 85.0), ("92.4", 92.0), ("7", 70.0), ("900", 150.0), ("true", 100.0)]
        {
            assert_eq!(Config::parse(&format!("[general]\nsize = {raw}")).general.size, is, "size = {raw}");
        }
        assert_eq!([0.0, 0.374, 0.38, 1.0].map(General::size_at), [70.0, 100.0, 100.0, 150.0]);
    }
    #[test]
    fn the_distance_stays_sane() {
        for (raw, is) in [("20", 20.0), ("-4.0", 0.0), ("90.0", 24.0), ("7.6", 8.0), ("nan", 8.0), ("'lots'", 8.0)] {
            assert_eq!(Config::parse(&format!("[bar]\ndistance = {raw}")).bar.distance, is, "distance = {raw}");
        }
    }
    #[test]
    fn desktop_inputs_are_opt_in_and_round_trip() {
        let mut cfg = Config::parse("[status]\nseconds = true");
        assert!(cfg.status.seconds && !cfg.general.touchpad_gestures);
        assert_eq!(cfg.status.battery, BatteryLook::Classic);
        cfg.status.battery = BatteryLook::Ring;
        cfg.general.touchpad_gestures = true;
        let saved = Config::parse(&toml::to_string_pretty(&cfg).unwrap());
        assert!(saved.general.touchpad_gestures && saved.status.seconds);
        assert_eq!(saved.status.battery, BatteryLook::Ring);
    }
    #[test]
    fn the_tray_starts_next_to_the_clock() {
        use Island::*;
        let mut b = Config::parse("[bar]\nright = ['cpu', 'status', 'show-desktop']").bar;
        b.toggle_tray_pin("app:chat:1");
        assert_eq!(b.right, [Cpu, Tray, Status, ShowDesktop]);
        b.put(Tray, Some(Zone::Left));
        b.toggle_tray_pin("app:mail:1");
        assert_eq!(b.zone(Tray), Some(Zone::Left), "moved away later, it stays there");
    }
    #[test]
    fn the_language_of_the_keyboard_is_named_when_there_is_a_choice() {
        let status = |s: &str| Config::parse(s).status;
        let (pl, en, zh) = (0x0415_0415, 0x0409_0409, 0x0804_0804);
        let auto = status("");
        assert_eq!([auto.names_keyboard(&[pl]), auto.names_keyboard(&[pl, en]), auto.names_keyboard(&[zh])], [false, true, true]);
        assert!(status("[status]\nkeyboard = \"always\"").names_keyboard(&[pl]));
        let never = status("[status]\nkeyboard = \"never\"\nkeyboard_pill = 7");
        assert!(!never.names_keyboard(&[pl, en]) && never.keyboard_pill);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", 100.0));
        for must in [Island::Pill, Island::Apps, Island::Start, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps, Island::Start, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Showing::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn no_program_is_asked_unless_somebody_wants_it() {
        let ai = |s: &str| Config::parse(s).ai;
        assert!(!ai("[ai]\ncodex = false\n").ask_claude && !ai("").ask_codex && !ai("").orca && ai("[ai]\nask_codex = true\n").ask_codex);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_web_is_searched_with_what_was_chosen() {
        assert_eq!(SearchCfg::default().web("a b"), ("Google", "https://www.google.com/search?q=a%20b".into()));
        let own = |address: &str| SearchCfg { engine: Engine::Own, own: address.into(), ..Default::default() };
        assert_eq!(own("https://www.find.example/s?q=%s&l=en").web("50%s"), ("find.example", "https://www.find.example/s?q=50%25s&l=en".into()));
        for wrong in ["", "find.example/?q=%s", "https://find.example/", "https://%s/", "javascript:alert('%s')", "file:///c:/%s", "https://find.example/? %s", "https://me@find.example/?%s"] {
            assert_eq!(own(wrong).web("x").0, "Google", "{wrong}");
        }
        assert!(Engine::KNOWN.iter().all(|k| site(k.2).is_some()));
        assert_eq!(Engine::KNOWN.len() + 1, Engine::ALL.len());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        for (key, part) in [("shadows", (|l| l.shadows) as fn(&Look) -> f32), ("corners", |l| l.corners)] {
            let of = |v: &str| part(&Config::parse(&format!("[look]\n{key} = {v}")).look);
            assert_eq!(["0", "35.4", "-3", "1000.0", "nan", "\"dark\""].map(of), [0.0, 35.0, 0.0, 100.0, 100.0, 100.0]);
        }
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
