use smithay::{
    backend::renderer::{
        element::{solid::SolidColorRenderElement, Id, Kind},
        Color32F,
    },
    desktop::{Space, Window},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Rectangle, Size},
};

use crate::config::{Direction, LayoutKind, BORDER_PX, GAPS_INNER, GAPS_OUTER};

#[derive(Default)]
pub struct Workspace {
    pub tiled: Vec<Window>,
    pub floating: Vec<Window>,
    pub minimized: Vec<Window>,
    pub fullscreen: Option<Window>,
    pub maximized: Option<Window>,
    pub focused: Option<Window>,
    pub master_ratio: f32,
    pub layout_kind: Option<LayoutKind>,
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            tiled: Vec::new(),
            floating: Vec::new(),
            minimized: Vec::new(),
            fullscreen: None,
            maximized: None,
            focused: None,
            master_ratio: 0.5,
            layout_kind: None,
        }
    }

    pub fn contains(&self, window: &Window) -> bool {
        self.tiled.contains(window)
            || self.floating.contains(window)
            || self.minimized.contains(window)
    }

    pub fn add_window(&mut self, window: Window) {
        if !self.contains(&window) {
            self.tiled.push(window.clone());
        }
        self.focused = Some(window);
    }

    pub fn remove_window(&mut self, window: &Window) -> Option<Window> {
        let mut removed = false;
        if let Some(pos) = self.tiled.iter().position(|w| w == window) {
            self.tiled.remove(pos);
            removed = true;
        }
        if let Some(pos) = self.floating.iter().position(|w| w == window) {
            self.floating.remove(pos);
            removed = true;
        }
        if let Some(pos) = self.minimized.iter().position(|w| w == window) {
            self.minimized.remove(pos);
            removed = true;
        }
        if self.fullscreen.as_ref() == Some(window) {
            self.fullscreen = None;
        }
        if self.maximized.as_ref() == Some(window) {
            self.maximized = None;
        }
        if !removed {
            return None;
        }
        if self.focused.as_ref() == Some(window) {
            self.focused = self
                .tiled
                .last()
                .or_else(|| self.floating.last())
                .cloned();
        }
        self.focused.clone()
    }
}

pub struct WorkspaceManager {
    pub workspaces: [Workspace; 10],
    pub active: usize,
}

impl WorkspaceManager {
    pub fn new() -> Self {
        Self {
            workspaces: std::array::from_fn(|_| Workspace::new()),
            active: 0,
        }
    }

    pub fn current(&self) -> &Workspace {
        &self.workspaces[self.active]
    }

    pub fn current_mut(&mut self) -> &mut Workspace {
        &mut self.workspaces[self.active]
    }

    pub fn switch_to(&mut self, index: usize, space: &mut Space<Window>) -> Option<Window> {
        if index >= self.workspaces.len() || index == self.active {
            return self.current().focused.clone();
        }

        // Unmap old workspace windows from Space
        for w in self.workspaces[self.active]
            .tiled
            .iter()
            .chain(self.workspaces[self.active].floating.iter())
        {
            space.unmap_elem(w);
        }

        self.active = index;

        // Map new workspace windows into Space
        for w in &self.workspaces[self.active].tiled {
            space.map_element(w.clone(), (0, 0), false);
        }
        for w in &self.workspaces[self.active].floating {
            space.map_element(w.clone(), (0, 0), true);
        }

        self.workspaces[self.active].focused.clone()
    }

    pub fn move_window_to(
        &mut self,
        window: &Window,
        target: usize,
        space: &mut Space<Window>,
    ) -> Option<Window> {
        if target >= self.workspaces.len() || target == self.active {
            return self.current().focused.clone();
        }

        let was_floating = self.current().floating.contains(window);
        let new_focus = self.current_mut().remove_window(window);
        space.unmap_elem(window);

        if was_floating {
            self.workspaces[target].floating.push(window.clone());
        } else {
            self.workspaces[target].tiled.push(window.clone());
        }
        self.workspaces[target].focused = Some(window.clone());

        new_focus
    }

    pub fn tile_active(
        &self,
        space: &mut Space<Window>,
        output_size: Size<i32, Logical>,
        usable_zone: Rectangle<i32, Logical>,
    ) {
        let ws = self.current();

        if let Some(fs) = &ws.fullscreen {
            if let Some(toplevel) = fs.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.size = Some(output_size);
                    s.states.set(xdg_toplevel::State::Fullscreen);
                    s.states.set(xdg_toplevel::State::Activated);
                });
                toplevel.send_configure();
            }
            space.map_element(fs.clone(), (0, 0), true);
            return;
        }

        if let Some(max_win) = &ws.maximized {
            if let Some(toplevel) = max_win.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.size = Some(usable_zone.size);
                    s.states.set(xdg_toplevel::State::Maximized);
                    s.states.set(xdg_toplevel::State::Activated);
                    s.states.unset(xdg_toplevel::State::Fullscreen);
                });
                toplevel.send_configure();
            }
            space.map_element(max_win.clone(), usable_zone.loc, true);
            return;
        }

        let count = ws.tiled.len();
        if count == 0 {
            return;
        }

        let edge_gap = GAPS_INNER + GAPS_OUTER;
        let base_x = usable_zone.loc.x + edge_gap;
        let base_y = usable_zone.loc.y + edge_gap;
        let usable_w = (usable_zone.size.w - 2 * edge_gap).max(1);
        let usable_h = (usable_zone.size.h - 2 * edge_gap).max(1);

        if count == 1 || matches!(ws.layout_kind, Some(LayoutKind::Tabbed | LayoutKind::Stacking)) {
            let rect = Rectangle::new((base_x, base_y).into(), (usable_w, usable_h).into());
            for window in &ws.tiled {
                let is_focused = ws.focused.as_ref() == Some(window);
                apply_tiled_rect(space, window, rect, is_focused);
            }
            if let Some(focused) = &ws.focused {
                if ws.tiled.contains(focused) {
                    space.raise_element(focused, false);
                }
            }
        } else if matches!(ws.layout_kind, Some(LayoutKind::SplitV)) {
            let n = count as i32;
            let total_gaps = (n - 1) * GAPS_INNER;
            let win_h = ((usable_h - total_gaps) / n).max(1);
            for (i, window) in ws.tiled.iter().enumerate() {
                let y = base_y + (i as i32) * (win_h + GAPS_INNER);
                let h = if i as i32 == n - 1 {
                    (base_y + usable_h - y).max(1)
                } else {
                    win_h
                };
                let rect = Rectangle::new((base_x, y).into(), (usable_w, h).into());
                apply_tiled_rect(space, window, rect, ws.focused.as_ref() == Some(window));
            }
        } else {
            let ratio = ws.master_ratio.clamp(0.15, 0.85);
            let master_w = ((usable_w - GAPS_INNER) as f32 * ratio).round() as i32;
            let stack_w = (usable_w - GAPS_INNER - master_w).max(1);

            let master_rect = Rectangle::new((base_x, base_y).into(), (master_w, usable_h).into());
            apply_tiled_rect(
                space,
                &ws.tiled[0],
                master_rect,
                ws.focused.as_ref() == Some(&ws.tiled[0]),
            );

            let stack_count = (count - 1) as i32;
            let total_stack_gaps = (stack_count - 1) * GAPS_INNER;
            let stack_h = ((usable_h - total_stack_gaps) / stack_count).max(1);
            let stack_x = base_x + master_w + GAPS_INNER;

            for (i, window) in ws.tiled.iter().skip(1).enumerate() {
                let y = base_y + (i as i32) * (stack_h + GAPS_INNER);
                let h = if i as i32 == stack_count - 1 {
                    (base_y + usable_h - y).max(1)
                } else {
                    stack_h
                };
                let rect = Rectangle::new((stack_x, y).into(), (stack_w, h).into());
                apply_tiled_rect(space, window, rect, ws.focused.as_ref() == Some(window));
            }
        }

        for window in &ws.floating {
            space.raise_element(window, false);
        }
    }

    pub fn bring_floating_to_front(&mut self, window: &Window) {
        let ws = self.current_mut();
        if let Some(pos) = ws.floating.iter().position(|w| w == window) {
            let win = ws.floating.remove(pos);
            ws.floating.push(win);
        }
    }

    pub fn focus_direction(&mut self, dir: Direction) -> Option<Window> {
        let ws = self.current_mut();
        let list = if !ws.tiled.is_empty() {
            &ws.tiled
        } else {
            &ws.floating
        };
        if list.len() <= 1 {
            return ws.focused.clone();
        }
        let idx = ws
            .focused
            .as_ref()
            .and_then(|f| list.iter().position(|w| w == f))
            .unwrap_or(0);

        let next_idx = match dir {
            Direction::Left | Direction::Up => {
                if idx == 0 {
                    list.len() - 1
                } else {
                    idx - 1
                }
            }
            Direction::Right | Direction::Down => (idx + 1) % list.len(),
        };

        let target = list[next_idx].clone();
        ws.focused = Some(target.clone());
        Some(target)
    }

    pub fn move_direction(&mut self, dir: Direction) {
        let ws = self.current_mut();
        if ws.tiled.len() <= 1 {
            return;
        }
        let Some(idx) = ws
            .focused
            .as_ref()
            .and_then(|f| ws.tiled.iter().position(|w| w == f))
        else {
            return;
        };

        let swap_idx = match dir {
            Direction::Left | Direction::Up => {
                if idx == 0 {
                    ws.tiled.len() - 1
                } else {
                    idx - 1
                }
            }
            Direction::Right | Direction::Down => (idx + 1) % ws.tiled.len(),
        };

        ws.tiled.swap(idx, swap_idx);
    }

    pub fn toggle_fullscreen(&mut self, window: &Window) {
        let ws = self.current_mut();
        if ws.fullscreen.as_ref() == Some(window) {
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Fullscreen);
                });
            }
            ws.fullscreen = None;
        } else {
            ws.fullscreen = Some(window.clone());
        }
    }

    pub fn set_fullscreen(&mut self, window: &Window, enable: bool) {
        let ws = self.current_mut();
        if enable {
            ws.fullscreen = Some(window.clone());
        } else if ws.fullscreen.as_ref() == Some(window) {
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Fullscreen);
                });
            }
            ws.fullscreen = None;
        }
    }

    pub fn set_maximized(&mut self, window: &Window, enable: bool) {
        let ws = self.current_mut();
        if enable {
            ws.maximized = Some(window.clone());
        } else if ws.maximized.as_ref() == Some(window) {
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Maximized);
                });
            }
            ws.maximized = None;
        }
    }

    pub fn minimize(&mut self, window: &Window, space: &mut Space<Window>) -> Option<Window> {
        let ws = self.current_mut();
        let next = ws.remove_window(window);
        space.unmap_elem(window);
        ws.minimized.push(window.clone());
        next
    }

    pub fn set_layout(&mut self, kind: LayoutKind) {
        let ws = self.current_mut();
        ws.layout_kind = match kind {
            LayoutKind::ToggleSplit => match ws.layout_kind {
                Some(LayoutKind::SplitV) => None,
                _ => Some(LayoutKind::SplitV),
            },
            other => Some(other),
        };
    }

    pub fn toggle_floating(&mut self, window: &Window) {
        let ws = self.current_mut();
        if let Some(pos) = ws.tiled.iter().position(|w| w == window) {
            ws.tiled.remove(pos);
            ws.floating.push(window.clone());
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::TiledLeft);
                    s.states.unset(xdg_toplevel::State::TiledRight);
                    s.states.unset(xdg_toplevel::State::TiledTop);
                    s.states.unset(xdg_toplevel::State::TiledBottom);
                    s.size = None;
                });
                toplevel.send_configure();
            }
        } else if let Some(pos) = ws.floating.iter().position(|w| w == window) {
            ws.floating.remove(pos);
            ws.tiled.push(window.clone());
        }
    }
}

fn apply_tiled_rect(
    space: &mut Space<Window>,
    window: &Window,
    rect: Rectangle<i32, Logical>,
    is_focused: bool,
) {
    if let Some(toplevel) = window.toplevel() {
        toplevel.with_pending_state(|s| {
            s.size = Some(rect.size);
            s.states.unset(xdg_toplevel::State::Fullscreen);
            s.states.unset(xdg_toplevel::State::Maximized);
            s.states.set(xdg_toplevel::State::TiledLeft);
            s.states.set(xdg_toplevel::State::TiledRight);
            s.states.set(xdg_toplevel::State::TiledTop);
            s.states.set(xdg_toplevel::State::TiledBottom);
            if is_focused {
                s.states.set(xdg_toplevel::State::Activated);
            } else {
                s.states.unset(xdg_toplevel::State::Activated);
            }
        });
        toplevel.send_configure();
    }
    space.map_element(window.clone(), rect.loc, false);
}

struct BorderIds([Id; 4]);

pub fn window_border_elements(
    space: &Space<Window>,
    window: &Window,
    is_focused: bool,
    scale: f64,
) -> [SolidColorRenderElement; 4] {
    let focused_color = Color32F::new(0.267, 0.267, 0.267, 1.0); // #444444
    let unfocused_color = Color32F::new(0.133, 0.133, 0.133, 1.0); // #222222
    let color = if is_focused {
        focused_color
    } else {
        unfocused_color
    };

    let ids = window
        .user_data()
        .get_or_insert(|| BorderIds([Id::new(), Id::new(), Id::new(), Id::new()]))
        .0
        .clone();

    let geo = space.element_geometry(window).unwrap_or_default();
    let phys = geo.to_f64().to_physical(scale).to_i32_round();
    let bp = ((BORDER_PX as f64) * scale).round().max(1.0) as i32;

    let strips = [
        Rectangle::new((phys.loc.x - bp, phys.loc.y - bp).into(), (phys.size.w + 2 * bp, bp).into()),
        Rectangle::new((phys.loc.x - bp, phys.loc.y + phys.size.h).into(), (phys.size.w + 2 * bp, bp).into()),
        Rectangle::new((phys.loc.x - bp, phys.loc.y).into(), (bp, phys.size.h).into()),
        Rectangle::new((phys.loc.x + phys.size.w, phys.loc.y).into(), (bp, phys.size.h).into()),
    ];

    [0, 1, 2, 3].map(|i| {
        SolidColorRenderElement::new(ids[i].clone(), strips[i], 0, color, Kind::Unspecified)
    })
}
