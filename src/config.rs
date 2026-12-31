use smithay::input::keyboard::{keysyms, Keysym, ModifiersState};

pub const XKB_LAYOUT: &str = "br,us";
pub const XKB_VARIANT: &str = "thinkpad,";

pub const GAPS_INNER: i32 = 10;
pub const GAPS_OUTER: i32 = 0;
pub const BORDER_PX: i32 = 2;
/// `true` = sem cabeçalho CSD (ServerSide, estilo Sway); `false` = com cabeçalho CSD (ClientSide)
pub const DEFAULT_SERVER_SIDE_DECORATIONS: bool = true;

// ============================================================================
// Default Applications & Startup Commands (edit here and rebuild)
// ============================================================================
pub const APP_TERMINAL: &str = "foot";
pub const APP_ALT_TERMINAL: &str = "kitty";
pub const APP_BROWSER: &str = "helium-browser";
pub const APP_MENU: &str = "rofi -show drun";
pub const APP_SEARCH: &str = "~/.config/rofi/search.sh";
pub const APP_POWERMENU: &str = "~/.local/bin/powermenu.sh";
pub const APP_CLIPMENU: &str = "cliphist list | rofi -dmenu -config ~/.config/rofi/clip.rasi | cliphist decode | wl-copy";
pub const APP_SCREENSHOT: &str = "grim -g \"$(slurp)\" - | tee ~/Pictures/Screenshots/$(date +'%Y-%m-%d-%H%M%S_grim.png') | wl-copy";

/// Commands executed automatically when starting in TTY/production mode
/// (or in nested `winit` mode when passing `--startup`).
pub const STARTUP_COMMANDS: &[&str] = &[
    "gsettings set org.gnome.desktop.interface gtk-theme 'Adwaita-dark'",
    "gsettings set org.gnome.desktop.interface color-scheme 'prefer-dark'",
    "swaybg -i /home/ow/Pictures/wall-flower.png -m fill",
    "xsettingsd",
    "/usr/lib/xdg-desktop-portal-wlr",
    "mako",
    "nm-applet --indicator",
    "blueman-applet",
    "wl-paste --type text --watch cliphist store",
    "wl-paste --type image --watch cliphist store",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Resize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Press,
    NoRepeat,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Down,
    Up,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutKind {
    SplitV,
    Stacking,
    Tabbed,
    ToggleSplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mods {
    pub super_key: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
}

impl Mods {
    pub const NONE: Self = Self {
        super_key: false,
        alt: false,
        shift: false,
        ctrl: false,
    };

    pub const SUPER: Self = Self {
        super_key: true,
        alt: false,
        shift: false,
        ctrl: false,
    };

    pub const SUPER_SHIFT: Self = Self {
        super_key: true,
        alt: false,
        shift: true,
        ctrl: false,
    };

    pub const ALT: Self = Self {
        super_key: false,
        alt: true,
        shift: false,
        ctrl: false,
    };

    pub fn matches(&self, state: &ModifiersState) -> bool {
        self.super_key == state.logo
            && self.alt == state.alt
            && self.shift == state.shift
            && self.ctrl == state.ctrl
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Spawn(&'static str),
    KillFocused,
    Focus(Direction),
    MoveWindow(Direction),
    ResizeWindow(Direction, i32),
    Workspace(u8),
    MoveToWorkspace(u8),
    WorkspaceNext,
    WorkspacePrev,
    ToggleFullscreen,
    ToggleFloating,
    ToggleDecorations,
    RestoreMinimized,
    FocusParent,
    SetLayout(LayoutKind),
    SwitchKeyboardLayout,
    EnterMode(Mode),
    SetOutputMode(&'static str, i32, i32, i32),
    ReloadConfig,
    Quit,
}

#[derive(Debug, Clone, Copy)]
pub struct Bind {
    pub mode: Mode,
    pub mods: Mods,
    pub key: Keysym,
    pub trigger: Trigger,
    pub locked: bool,
    pub action: Action,
}

const fn bind(mods: Mods, raw_key: u32, action: Action) -> Bind {
    Bind {
        mode: Mode::Normal,
        mods,
        key: Keysym::new(raw_key),
        trigger: Trigger::Press,
        locked: false,
        action,
    }
}

const fn bind_no_repeat(mods: Mods, raw_key: u32, action: Action) -> Bind {
    Bind {
        mode: Mode::Normal,
        mods,
        key: Keysym::new(raw_key),
        trigger: Trigger::NoRepeat,
        locked: false,
        action,
    }
}

const fn bind_release(mods: Mods, raw_key: u32, action: Action) -> Bind {
    Bind {
        mode: Mode::Normal,
        mods,
        key: Keysym::new(raw_key),
        trigger: Trigger::Release,
        locked: false,
        action,
    }
}

const fn bind_locked(mods: Mods, raw_key: u32, action: Action) -> Bind {
    Bind {
        mode: Mode::Normal,
        mods,
        key: Keysym::new(raw_key),
        trigger: Trigger::Press,
        locked: true,
        action,
    }
}

const fn bind_resize(mods: Mods, raw_key: u32, action: Action) -> Bind {
    Bind {
        mode: Mode::Resize,
        mods,
        key: Keysym::new(raw_key),
        trigger: Trigger::Press,
        locked: false,
        action,
    }
}

pub const DEFAULT_BINDS: &[Bind] = &[
    // Basics & launchers
    bind(Mods::SUPER, keysyms::KEY_Return, Action::Spawn(APP_TERMINAL)),
    bind(Mods::ALT, keysyms::KEY_F4, Action::Spawn(APP_POWERMENU)),
    bind(Mods::SUPER, keysyms::KEY_b, Action::Spawn(APP_BROWSER)),
    bind(Mods::SUPER, keysyms::KEY_z, Action::Spawn(APP_ALT_TERMINAL)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_g, Action::SwitchKeyboardLayout),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_q, Action::KillFocused),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_z, Action::Spawn("systemctl suspend")),
    bind(Mods::SUPER, keysyms::KEY_minus, Action::SetOutputMode("eDP-1", 1920, 1080, 60_000)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_minus, Action::SetOutputMode("eDP-1", 1280, 720, 60_000)),
    bind(Mods::SUPER, keysyms::KEY_d, Action::Spawn(APP_MENU)),
    bind(Mods::SUPER, keysyms::KEY_space, Action::Spawn(APP_SEARCH)),
    bind(Mods::SUPER, keysyms::KEY_Tab, Action::WorkspaceNext),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_Tab, Action::WorkspacePrev),
    bind(Mods::SUPER, keysyms::KEY_o, Action::Spawn("pkill waybar; waybar &")),
    bind_no_repeat(Mods::SUPER, keysyms::KEY_p, Action::Spawn("waybar")),
    bind_release(Mods::SUPER, keysyms::KEY_p, Action::Spawn("sleep 0.3 && pkill waybar")),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_n, Action::Spawn("wl-mirror --fullscreen-output HDMI-A-1 eDP-1")),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_c, Action::ReloadConfig),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_e, Action::Quit),

    // Focus movement (hjkl + arrows)
    bind(Mods::SUPER, keysyms::KEY_h, Action::Focus(Direction::Left)),
    bind(Mods::SUPER, keysyms::KEY_j, Action::Focus(Direction::Down)),
    bind(Mods::SUPER, keysyms::KEY_k, Action::Focus(Direction::Up)),
    bind(Mods::SUPER, keysyms::KEY_l, Action::Focus(Direction::Right)),
    bind(Mods::SUPER, keysyms::KEY_Left, Action::Focus(Direction::Left)),
    bind(Mods::SUPER, keysyms::KEY_Down, Action::Focus(Direction::Down)),
    bind(Mods::SUPER, keysyms::KEY_Up, Action::Focus(Direction::Up)),
    bind(Mods::SUPER, keysyms::KEY_Right, Action::Focus(Direction::Right)),

    // Move windows (Shift + hjkl + arrows)
    bind(Mods::SUPER_SHIFT, keysyms::KEY_h, Action::MoveWindow(Direction::Left)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_j, Action::MoveWindow(Direction::Down)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_k, Action::MoveWindow(Direction::Up)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_l, Action::MoveWindow(Direction::Right)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_Left, Action::MoveWindow(Direction::Left)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_Down, Action::MoveWindow(Direction::Down)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_Up, Action::MoveWindow(Direction::Up)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_Right, Action::MoveWindow(Direction::Right)),

    // Workspaces 1..10
    bind(Mods::SUPER, keysyms::KEY_1, Action::Workspace(1)),
    bind(Mods::SUPER, keysyms::KEY_2, Action::Workspace(2)),
    bind(Mods::SUPER, keysyms::KEY_3, Action::Workspace(3)),
    bind(Mods::SUPER, keysyms::KEY_4, Action::Workspace(4)),
    bind(Mods::SUPER, keysyms::KEY_5, Action::Workspace(5)),
    bind(Mods::SUPER, keysyms::KEY_6, Action::Workspace(6)),
    bind(Mods::SUPER, keysyms::KEY_7, Action::Workspace(7)),
    bind(Mods::SUPER, keysyms::KEY_8, Action::Workspace(8)),
    bind(Mods::SUPER, keysyms::KEY_9, Action::Workspace(9)),
    bind(Mods::SUPER, keysyms::KEY_0, Action::Workspace(10)),

    // Move container to workspace 1..10
    bind(Mods::SUPER_SHIFT, keysyms::KEY_1, Action::MoveToWorkspace(1)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_2, Action::MoveToWorkspace(2)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_3, Action::MoveToWorkspace(3)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_4, Action::MoveToWorkspace(4)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_5, Action::MoveToWorkspace(5)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_6, Action::MoveToWorkspace(6)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_7, Action::MoveToWorkspace(7)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_8, Action::MoveToWorkspace(8)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_9, Action::MoveToWorkspace(9)),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_0, Action::MoveToWorkspace(10)),

    // Layout
    bind(Mods::SUPER, keysyms::KEY_c, Action::SetLayout(LayoutKind::SplitV)),
    bind(Mods::SUPER, keysyms::KEY_s, Action::SetLayout(LayoutKind::Stacking)),
    bind(Mods::SUPER, keysyms::KEY_w, Action::SetLayout(LayoutKind::Tabbed)),
    bind(Mods::SUPER, keysyms::KEY_e, Action::SetLayout(LayoutKind::ToggleSplit)),
    bind(Mods::SUPER, keysyms::KEY_f, Action::ToggleFullscreen),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_space, Action::ToggleFloating),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_d, Action::ToggleDecorations),
    bind(Mods::SUPER_SHIFT, keysyms::KEY_m, Action::RestoreMinimized),
    bind(Mods::SUPER, keysyms::KEY_a, Action::FocusParent),

    // Resize mode
    bind(Mods::SUPER, keysyms::KEY_r, Action::EnterMode(Mode::Resize)),
    bind_resize(Mods::NONE, keysyms::KEY_h, Action::ResizeWindow(Direction::Left, -10)),
    bind_resize(Mods::NONE, keysyms::KEY_j, Action::ResizeWindow(Direction::Down, 10)),
    bind_resize(Mods::NONE, keysyms::KEY_k, Action::ResizeWindow(Direction::Up, -10)),
    bind_resize(Mods::NONE, keysyms::KEY_l, Action::ResizeWindow(Direction::Right, 10)),
    bind_resize(Mods::NONE, keysyms::KEY_Left, Action::ResizeWindow(Direction::Left, -10)),
    bind_resize(Mods::NONE, keysyms::KEY_Down, Action::ResizeWindow(Direction::Down, 10)),
    bind_resize(Mods::NONE, keysyms::KEY_Up, Action::ResizeWindow(Direction::Up, -10)),
    bind_resize(Mods::NONE, keysyms::KEY_Right, Action::ResizeWindow(Direction::Right, 10)),
    bind_resize(Mods::NONE, keysyms::KEY_Return, Action::EnterMode(Mode::Normal)),
    bind_resize(Mods::NONE, keysyms::KEY_Escape, Action::EnterMode(Mode::Normal)),

    // Media, brightness, screenshots, clipboard
    bind_locked(Mods::NONE, keysyms::KEY_XF86AudioMute, Action::Spawn("pactl set-sink-mute @DEFAULT_SINK@ toggle")),
    bind_locked(Mods::NONE, keysyms::KEY_XF86AudioLowerVolume, Action::Spawn("pactl set-sink-volume @DEFAULT_SINK@ -5%")),
    bind_locked(Mods::NONE, keysyms::KEY_XF86AudioRaiseVolume, Action::Spawn("pactl set-sink-volume @DEFAULT_SINK@ +5%")),
    bind_locked(Mods::NONE, keysyms::KEY_XF86AudioMicMute, Action::Spawn("pactl set-source-mute @DEFAULT_SOURCE@ toggle")),
    bind_locked(Mods::NONE, keysyms::KEY_XF86MonBrightnessDown, Action::Spawn("brightnessctl set 5%-")),
    bind_locked(Mods::NONE, keysyms::KEY_XF86MonBrightnessUp, Action::Spawn("brightnessctl set 5%+")),
    bind(Mods::NONE, keysyms::KEY_Print, Action::Spawn(APP_SCREENSHOT)),
    bind(Mods::SUPER, keysyms::KEY_v, Action::Spawn(APP_CLIPMENU)),
];

pub fn match_bind(
    mode: Mode,
    mods: &ModifiersState,
    raw_syms: &[Keysym],
    trigger: Trigger,
    locked: bool,
) -> Option<Action> {
    DEFAULT_BINDS.iter().find_map(|b| {
        if b.mode != mode || b.trigger != trigger {
            return None;
        }
        if locked && !b.locked {
            return None;
        }
        if !b.mods.matches(mods) {
            return None;
        }
        if raw_syms.contains(&b.key) {
            Some(b.action)
        } else {
            None
        }
    })
}
