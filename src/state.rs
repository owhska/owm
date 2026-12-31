use std::{collections::HashSet, os::unix::io::OwnedFd, process::Command, sync::Arc};

use smithay::{
    backend::{
        input::KeyState,
        renderer::utils::on_commit_buffer_handler,
    },
    delegate_compositor, delegate_data_control, delegate_data_device, delegate_fractional_scale,
    delegate_layer_shell, delegate_output, delegate_pointer_constraints, delegate_relative_pointer,
    delegate_seat, delegate_shm, delegate_viewporter, delegate_xdg_decoration, delegate_xdg_shell,
    desktop::{layer_map_for_output, Space, Window, WindowSurfaceType},
    input::{
        keyboard::{FilterResult, KeyboardHandle, Keycode, Keysym, ModifiersState, XkbConfig},
        pointer::{GrabStartData as PointerGrabStartData, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    output::Output,
    reexports::{
        calloop::LoopSignal,
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1,
            shell::server::xdg_toplevel::{self, ResizeEdge},
        },
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer, wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
            Client, DisplayHandle,
        },
    },
    utils::{Logical, Point, Rectangle, Serial, Size},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        fractional_scale::{FractionalScaleHandler, FractionalScaleManagerState},
        output::OutputHandler,
        pointer_constraints::{PointerConstraintsHandler, PointerConstraintsState},
        relative_pointer::RelativePointerManagerState,
        selection::{
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
            },
            wlr_data_control::{DataControlHandler, DataControlState},
            SelectionHandler,
        },
        shell::{
            wlr_layer::{Layer, LayerSurface, WlrLayerShellHandler, WlrLayerShellState},
            xdg::{
                decoration::{XdgDecorationHandler, XdgDecorationState},
                PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            },
        },
        shm::{ShmHandler, ShmState},
        viewporter::ViewporterState,
    },
};

use crate::{
    config::{self, Action, Direction, Mode, Trigger},
    grabs::{MoveSurfaceGrab, ResizeSurfaceGrab},
    layout::WorkspaceManager,
};

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, client_id: ClientId) {
        tracing::debug!(?client_id, "Wayland client connected");
    }

    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        tracing::debug!(?client_id, ?reason, "Wayland client disconnected");
    }
}

pub struct OwmState {
    pub running: bool,
    pub locked: bool,
    pub server_side_decorations: bool,
    pub mode: Mode,
    pub socket_name: String,
    pub start_time: std::time::Instant,
    pub loop_signal: LoopSignal,
    pub display_handle: DisplayHandle,

    pub space: Space<Window>,
    pub workspaces: WorkspaceManager,
    pub output_size: Size<i32, Logical>,
    pub pointer_location: Point<f64, Logical>,
    pub modifiers: ModifiersState,
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub viewporter_state: ViewporterState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub pointer_constraints_state: PointerConstraintsState,
    pub relative_pointer_state: RelativePointerManagerState,
    pub shm_state: ShmState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    pub data_control_state: DataControlState,

    pub seat: Seat<Self>,
    pressed_keys: HashSet<u32>,
}

impl OwmState {
    pub fn new(
        display_handle: DisplayHandle,
        loop_signal: LoopSignal,
        seat_name: &str,
        socket_name: String,
    ) -> Self {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&display_handle);
        let layer_shell_state = WlrLayerShellState::new::<Self>(&display_handle);
        let viewporter_state = ViewporterState::new::<Self>(&display_handle);
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&display_handle);
        let pointer_constraints_state = PointerConstraintsState::new::<Self>(&display_handle);
        let relative_pointer_state = RelativePointerManagerState::new::<Self>(&display_handle);
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let mut seat_state = SeatState::new();
        let seat = seat_state.new_wl_seat(&display_handle, seat_name);
        let data_device_state = DataDeviceState::new::<Self>(&display_handle);
        let data_control_state = DataControlState::new::<Self, _>(&display_handle, None, |_| true);

        Self {
            running: true,
            locked: false,
            server_side_decorations: config::DEFAULT_SERVER_SIDE_DECORATIONS,
            mode: Mode::Normal,
            socket_name,
            start_time: std::time::Instant::now(),
            loop_signal,
            display_handle,
            space: Space::default(),
            workspaces: WorkspaceManager::new(),
            output_size: (1280, 720).into(),
            pointer_location: (0.0, 0.0).into(),
            modifiers: ModifiersState::default(),
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            layer_shell_state,
            viewporter_state,
            fractional_scale_state,
            pointer_constraints_state,
            relative_pointer_state,
            shm_state,
            seat_state,
            data_device_state,
            data_control_state,
            seat,
            pressed_keys: HashSet::new(),
        }
    }

    pub fn xkb_config() -> XkbConfig<'static> {
        XkbConfig {
            layout: config::XKB_LAYOUT,
            variant: config::XKB_VARIANT,
            ..Default::default()
        }
    }

    pub fn handle_key_binding(
        &mut self,
        keycode: Keycode,
        key_state: KeyState,
        mods: &ModifiersState,
        raw_syms: &[Keysym],
    ) -> FilterResult<Action> {
        self.modifiers = *mods;
        let raw = keycode.raw();
        let matched = match key_state {
            KeyState::Pressed => {
                let is_repeat = !self.pressed_keys.insert(raw);
                if !is_repeat {
                    config::match_bind(self.mode, mods, raw_syms, Trigger::NoRepeat, self.locked)
                        .or_else(|| {
                            config::match_bind(self.mode, mods, raw_syms, Trigger::Press, self.locked)
                        })
                } else {
                    config::match_bind(self.mode, mods, raw_syms, Trigger::Press, self.locked)
                }
            }
            KeyState::Released => {
                self.pressed_keys.remove(&raw);
                config::match_bind(self.mode, mods, raw_syms, Trigger::Release, self.locked)
            }
        };

        if let Some(action) = matched {
            FilterResult::Intercept(action)
        } else {
            FilterResult::Forward
        }
    }

    pub fn release_all_keys(&mut self, keyboard: &KeyboardHandle<Self>) {
        let keys: Vec<u32> = self.pressed_keys.drain().collect();
        for raw in keys {
            keyboard.input::<(), _>(
                self,
                Keycode::new(raw),
                KeyState::Released,
                0.into(),
                0,
                |_, _, _| FilterResult::Forward,
            );
        }
    }

    pub fn focus_window(&mut self, window: Option<Window>, keyboard: &KeyboardHandle<Self>) {
        let prev = self.workspaces.current().focused.clone();
        if let Some(prev_win) = prev {
            if prev_win != *window.as_ref().unwrap_or(&prev_win) {
                if let Some(toplevel) = prev_win.toplevel() {
                    toplevel.with_pending_state(|s| {
                        s.states.unset(xdg_toplevel::State::Activated);
                    });
                    toplevel.send_configure();
                }
            }
        }
        if let Some(ref win) = window {
            self.workspaces.bring_floating_to_front(win);
            if let Some(toplevel) = win.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.states.set(xdg_toplevel::State::Activated);
                });
                toplevel.send_configure();
            }
        }
        self.workspaces.current_mut().focused = window.clone();
        let surface = window.and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
        keyboard.set_focus(self, surface, 0.into());
        self.retile();
    }

    pub fn retile(&mut self) {
        let usable = self
            .space
            .outputs()
            .next()
            .map(|o| layer_map_for_output(o).non_exclusive_zone())
            .filter(|z| z.size.w > 0 && z.size.h > 0)
            .unwrap_or_else(|| Rectangle::from_size(self.output_size));
        self.workspaces
            .tile_active(&mut self.space, self.output_size, usable);
    }

    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.space.element_under(pos).and_then(|(window, loc)| {
            window
                .surface_under(pos - loc.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + loc).to_f64()))
        })
    }

    pub fn window_by_toplevel(&self, surface: &ToplevelSurface) -> Option<Window> {
        self.space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| t == surface))
            .cloned()
            .or_else(|| {
                self.workspaces
                    .workspaces
                    .iter()
                    .flat_map(|ws| {
                        ws.tiled
                            .iter()
                            .chain(ws.floating.iter())
                            .chain(ws.minimized.iter())
                    })
                    .find(|w| w.toplevel().is_some_and(|t| t == surface))
                    .cloned()
            })
    }

    pub fn start_move_grab(&mut self, window: Window, button: u32, serial: Serial) {
        self.workspaces.bring_floating_to_front(&window);
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let Some(initial_window_location) = self.space.element_location(&window) else {
            return;
        };
        let start_data = PointerGrabStartData {
            focus: pointer
                .current_focus()
                .map(|f| (f, initial_window_location.to_f64())),
            button,
            location: self.pointer_location,
        };
        let grab = MoveSurfaceGrab {
            start_data,
            window,
            initial_window_location,
        };
        pointer.set_grab(self, grab, serial, smithay::input::pointer::Focus::Clear);
    }

    pub fn start_resize_grab(
        &mut self,
        window: Window,
        button: u32,
        serial: Serial,
        edges: ResizeEdge,
    ) {
        self.workspaces.bring_floating_to_front(&window);
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let Some(initial_rect) = self.space.element_geometry(&window) else {
            return;
        };
        let start_data = PointerGrabStartData {
            focus: pointer
                .current_focus()
                .map(|f| (f, initial_rect.loc.to_f64())),
            button,
            location: self.pointer_location,
        };
        let grab = ResizeSurfaceGrab {
            start_data,
            window,
            edges,
            initial_rect,
        };
        pointer.set_grab(self, grab, serial, smithay::input::pointer::Focus::Clear);
    }

    pub fn focused_window(&self, keyboard: &KeyboardHandle<Self>) -> Option<Window> {
        keyboard
            .current_focus()
            .and_then(|surface| {
                self.space
                    .elements()
                    .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &surface))
                    .cloned()
            })
            .or_else(|| self.workspaces.current().focused.clone())
            .or_else(|| self.space.elements().last().cloned())
    }

    pub fn decoration_mode(&self) -> zxdg_toplevel_decoration_v1::Mode {
        if self.server_side_decorations {
            zxdg_toplevel_decoration_v1::Mode::ServerSide
        } else {
            zxdg_toplevel_decoration_v1::Mode::ClientSide
        }
    }

    pub fn spawn(&self, cmd: &str) {
        if let Err(err) = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .spawn()
        {
            tracing::warn!(%cmd, ?err, "Failed to spawn command");
        }
    }

    pub fn run_startup_commands(&self) {
        for cmd in config::STARTUP_COMMANDS {
            self.spawn(cmd);
        }
    }

    pub fn execute_action(&mut self, action: Action, keyboard: &KeyboardHandle<Self>) {
        tracing::info!(?action, "Executing bind action");
        match action {
            Action::Spawn(cmd) => self.spawn(cmd),
            Action::KillFocused => {
                if let Some(window) = self.focused_window(keyboard) {
                    if let Some(toplevel) = window.toplevel() {
                        toplevel.send_close();
                    }
                }
            }
            Action::Focus(dir) => {
                let target = self.workspaces.focus_direction(dir);
                self.focus_window(target, keyboard);
            }
            Action::MoveWindow(dir) => {
                self.workspaces.move_direction(dir);
                self.retile();
            }
            Action::ResizeWindow(dir, delta) => {
                let step = (delta as f32) / (self.output_size.w.max(1) as f32);
                let ws = self.workspaces.current_mut();
                match dir {
                    Direction::Left | Direction::Up => {
                        ws.master_ratio = (ws.master_ratio - step.abs()).clamp(0.15, 0.85);
                    }
                    Direction::Right | Direction::Down => {
                        ws.master_ratio = (ws.master_ratio + step.abs()).clamp(0.15, 0.85);
                    }
                }
                self.retile();
            }
            Action::Workspace(num) => {
                let idx = (num.saturating_sub(1) as usize).min(9);
                let focus = self.workspaces.switch_to(idx, &mut self.space);
                self.focus_window(focus, keyboard);
            }
            Action::MoveToWorkspace(num) => {
                if let Some(window) = self.focused_window(keyboard) {
                    let idx = (num.saturating_sub(1) as usize).min(9);
                    let focus = self.workspaces.move_window_to(&window, idx, &mut self.space);
                    self.focus_window(focus, keyboard);
                }
            }
            Action::WorkspaceNext => {
                let next = (self.workspaces.active + 1) % 10;
                let focus = self.workspaces.switch_to(next, &mut self.space);
                self.focus_window(focus, keyboard);
            }
            Action::WorkspacePrev => {
                let prev = (self.workspaces.active + 9) % 10;
                let focus = self.workspaces.switch_to(prev, &mut self.space);
                self.focus_window(focus, keyboard);
            }
            Action::ToggleFullscreen => {
                if let Some(window) = self.focused_window(keyboard) {
                    self.workspaces.toggle_fullscreen(&window);
                    self.retile();
                }
            }
            Action::ToggleFloating => {
                if let Some(window) = self.focused_window(keyboard) {
                    self.workspaces.toggle_floating(&window);
                    self.retile();
                }
            }
            Action::ToggleDecorations => {
                self.server_side_decorations = !self.server_side_decorations;
                let mode = self.decoration_mode();
                tracing::info!(?mode, "Toggled window decorations");
                for ws in &self.workspaces.workspaces {
                    for window in ws
                        .tiled
                        .iter()
                        .chain(ws.floating.iter())
                        .chain(ws.minimized.iter())
                    {
                        if let Some(toplevel) = window.toplevel() {
                            toplevel.with_pending_state(|s| {
                                s.decoration_mode = Some(mode);
                            });
                            toplevel.send_configure();
                        }
                    }
                }
                self.retile();
            }
            Action::RestoreMinimized => {
                let ws = self.workspaces.current_mut();
                if let Some(win) = ws.minimized.pop() {
                    ws.add_window(win.clone());
                    self.focus_window(Some(win), keyboard);
                }
            }
            Action::SetLayout(kind) => {
                self.workspaces.set_layout(kind);
                self.retile();
            }
            Action::SwitchKeyboardLayout => {
                keyboard.with_xkb_state(self, |mut ctx| ctx.cycle_next_layout());
            }
            Action::EnterMode(mode) => {
                tracing::info!(?mode, "Switching keybind mode");
                self.mode = mode;
            }
            Action::Quit => {
                tracing::info!("Quit requested");
                self.running = false;
                self.loop_signal.stop();
            }
            other => {
                tracing::debug!(?other, "Action not yet implemented");
            }
        }
    }

    pub fn insert_client(&mut self, stream: std::os::unix::net::UnixStream) {
        if let Err(err) = self
            .display_handle
            .insert_client(stream, Arc::new(ClientState::default()))
        {
            tracing::warn!(?err, "Failed to insert Wayland client");
        }
    }

    pub fn send_frame_callbacks(&self, output: &Output) {
        let time = self.start_time.elapsed().as_millis() as u32;
        for window in self.space.elements() {
            window.send_frame(output, std::time::Duration::from_millis(time as u64), Some(std::time::Duration::ZERO), |_, _| {
                Some(output.clone())
            });
        }
    }
}

impl BufferHandler for OwmState {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl CompositorHandler for OwmState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client
            .get_data::<ClientState>()
            .expect("ClientState missing")
            .compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if let Some(window) = self
            .space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == surface))
            .cloned()
        {
            window.on_commit();
        }
        for output in self.space.outputs().cloned().collect::<Vec<_>>() {
            let mut map = layer_map_for_output(&output);
            if map.layers().any(|l| l.wl_surface() == surface) {
                map.arrange();
                drop(map);
                self.retile();
                break;
            }
        }
    }
}

impl XdgShellHandler for OwmState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        tracing::info!("New toplevel window mapped");
        let mode = self.decoration_mode();
        surface.with_pending_state(|s| {
            s.decoration_mode = Some(mode);
        });
        let wl_surface = surface.wl_surface().clone();
        let window = Window::new_wayland_window(surface);
        self.workspaces.current_mut().add_window(window);
        self.retile();

        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, Some(wl_surface), 0.into());
        }
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let window = self
            .space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| t == &surface))
            .cloned()
            .or_else(|| {
                self.workspaces
                    .workspaces
                    .iter()
                    .flat_map(|ws| ws.tiled.iter().chain(ws.floating.iter()))
                    .find(|w| w.toplevel().is_some_and(|t| t == &surface))
                    .cloned()
            });

        if let Some(window) = window {
            self.space.unmap_elem(&window);
            let mut new_focus = None;
            for (idx, ws) in self.workspaces.workspaces.iter_mut().enumerate() {
                if let Some(next) = ws.remove_window(&window) {
                    if idx == self.workspaces.active {
                        new_focus = Some(next);
                    }
                }
            }
            if let Some(keyboard) = self.seat.get_keyboard() {
                let surf = new_focus.and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
                keyboard.set_focus(self, surf, 0.into());
            }
            self.retile();
        }
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            let already_max = self.workspaces.current().maximized.as_ref() == Some(&window);
            self.workspaces.set_maximized(&window, !already_max);
            self.retile();
        } else {
            surface.send_configure();
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            self.workspaces.set_maximized(&window, false);
            self.retile();
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            self.workspaces.set_fullscreen(&window, true);
            self.retile();
        } else {
            surface.send_configure();
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            self.workspaces.set_fullscreen(&window, false);
            self.retile();
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            let next = self.workspaces.minimize(&window, &mut self.space);
            if let Some(keyboard) = self.seat.get_keyboard() {
                self.focus_window(next, &keyboard);
            } else {
                self.retile();
            }
        }
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: wl_seat::WlSeat, serial: Serial) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            if !self.workspaces.current().floating.contains(&window) {
                self.workspaces.toggle_floating(&window);
                self.retile();
            }
            self.start_move_grab(window, 0x110, serial);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: wl_seat::WlSeat,
        serial: Serial,
        edges: ResizeEdge,
    ) {
        if let Some(window) = self.window_by_toplevel(&surface) {
            if !self.workspaces.current().floating.contains(&window) {
                self.workspaces.toggle_floating(&window);
                self.retile();
            }
            self.start_resize_grab(window, 0x111, serial, edges);
        }
    }
}

impl WlrLayerShellHandler for OwmState {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: LayerSurface,
        output: Option<WlOutput>,
        _layer: Layer,
        _namespace: String,
    ) {
        let output = output
            .as_ref()
            .and_then(Output::from_resource)
            .or_else(|| self.space.outputs().next().cloned());
        if let Some(output) = output {
            let mut map = layer_map_for_output(&output);
            let _ = map.map_layer(&smithay::desktop::LayerSurface::new(surface.clone(), "owm".into()));
            drop(map);
            surface.send_configure();
            self.retile();
        }
    }

    fn layer_destroyed(&mut self, surface: LayerSurface) {
        let output = self.space.outputs().next().cloned();
        if let Some(output) = output {
            let mut map = layer_map_for_output(&output);
            let found = map
                .layers()
                .find(|l| l.layer_surface() == &surface)
                .cloned();
            if let Some(layer) = found {
                map.unmap_layer(&layer);
            }
            drop(map);
            self.retile();
        }
    }
}

impl XdgDecorationHandler for OwmState {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        let mode = self.decoration_mode();
        toplevel.with_pending_state(|s| {
            s.decoration_mode = Some(mode);
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }

    fn request_mode(
        &mut self,
        toplevel: ToplevelSurface,
        _mode: zxdg_toplevel_decoration_v1::Mode,
    ) {
        let mode = self.decoration_mode();
        toplevel.with_pending_state(|s| {
            s.decoration_mode = Some(mode);
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        let mode = self.decoration_mode();
        toplevel.with_pending_state(|s| {
            s.decoration_mode = Some(mode);
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }
}

impl ShmHandler for OwmState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for OwmState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {}

    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

impl SelectionHandler for OwmState {
    type SelectionUserData = ();
}

impl DataDeviceHandler for OwmState {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for OwmState {}

impl ServerDndGrabHandler for OwmState {
    fn send(&mut self, _mime_type: String, _fd: OwnedFd, _seat: Seat<Self>) {}
}

impl DataControlHandler for OwmState {
    fn data_control_state(&self) -> &DataControlState {
        &self.data_control_state
    }
}

impl FractionalScaleHandler for OwmState {}

impl PointerConstraintsHandler for OwmState {
    fn new_constraint(&mut self, _surface: &WlSurface, _pointer: &PointerHandle<Self>) {}

    fn cursor_position_hint(
        &mut self,
        _surface: &WlSurface,
        _pointer: &PointerHandle<Self>,
        _location: Point<f64, Logical>,
    ) {
    }
}

impl OutputHandler for OwmState {}

delegate_compositor!(OwmState);
delegate_xdg_shell!(OwmState);
delegate_xdg_decoration!(OwmState);
delegate_layer_shell!(OwmState);
delegate_viewporter!(OwmState);
delegate_fractional_scale!(OwmState);
delegate_pointer_constraints!(OwmState);
delegate_relative_pointer!(OwmState);
delegate_shm!(OwmState);
delegate_seat!(OwmState);
delegate_data_device!(OwmState);
delegate_data_control!(OwmState);
delegate_output!(OwmState);
