use std::time::Duration;

use smithay::{
    backend::{
        input::{
            Axis, AxisSource, ButtonState, InputEvent, KeyboardKeyEvent, PointerAxisEvent,
            PointerButtonEvent, PointerMotionEvent,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        session::{libseat::LibSeatSession, Session, Event as SessionEvent},
        udev::{primary_gpu, UdevBackend, UdevEvent},
    },
    input::pointer::{AxisFrame, ButtonEvent, MotionEvent},
    reexports::{
        calloop::EventLoop,
        input::Libinput,
        wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
        wayland_server::{Display, ListeningSocket},
    },
    utils::SERIAL_COUNTER,
};

use crate::state::OwmState;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<OwmState> = EventLoop::try_new()?;
    let mut display: Display<OwmState> = Display::new()?;

    let (session, notifier) = LibSeatSession::new()?;
    let seat_name = session.seat();

    let listener = ListeningSocket::bind_auto("wayland", 1..33)?;
    let socket_name = listener
        .socket_name()
        .and_then(|s| s.to_str())
        .unwrap_or("wayland-1")
        .to_string();
    tracing::info!(%socket_name, "Wayland socket listening (WAYLAND_DISPLAY={socket_name})");

    let mut state = OwmState::new(display.handle(), event_loop.get_signal(), &seat_name, socket_name);
    let keyboard = state.seat.add_keyboard(OwmState::xkb_config(), 200, 200)?;
    let pointer = state.seat.add_pointer();
    state.run_startup_commands();

    let mut libinput_context =
        Libinput::new_with_udev(LibinputSessionInterface::from(session.clone()));
    libinput_context
        .udev_assign_seat(&seat_name)
        .map_err(|()| "Failed to assign seat to libinput")?;
    let libinput_backend = LibinputInputBackend::new(libinput_context.clone());

    let udev_backend = UdevBackend::new(&seat_name)?;
    let primary = primary_gpu(&seat_name).ok().flatten();
    tracing::info!(?primary, "Detected primary GPU");

    let mut libinput_for_session = libinput_context;
    event_loop
        .handle()
        .insert_source(notifier, move |event, _, _state| match event {
            SessionEvent::PauseSession => {
                tracing::info!("Pausing session");
                libinput_for_session.suspend();
            }
            SessionEvent::ActivateSession => {
                tracing::info!("Resuming session");
                if let Err(err) = libinput_for_session.resume() {
                    tracing::warn!(?err, "Failed to resume libinput");
                }
            }
        })?;

    event_loop
        .handle()
        .insert_source(libinput_backend, move |event, _, state| match event {
            InputEvent::DeviceAdded { device } => {
                let mut dev = device;
                if dev.has_capability(smithay::reexports::input::DeviceCapability::Pointer)
                    && dev.config_tap_finger_count() > 0
                {
                    let _ = dev.config_dwt_set_enabled(true);
                    let _ = dev.config_tap_set_enabled(true);
                    let _ = dev.config_scroll_set_natural_scroll_enabled(true);
                    let _ = dev.config_middle_emulation_set_enabled(true);
                    let _ = dev.config_tap_set_drag_lock_enabled(true);
                    tracing::info!(name = dev.name(), "Configured touchpad defaults");
                }
            }
            InputEvent::Keyboard { event } => {
                let key_state = event.state();
                let keycode = event.key_code();
                if let Some(action) = keyboard.input(
                    state,
                    keycode,
                    key_state,
                    SERIAL_COUNTER.next_serial(),
                    0,
                    |state, mods, keysym| {
                        let raw_syms = keysym.raw_syms();
                        state.handle_key_binding(keycode, key_state, mods, &raw_syms)
                    },
                ) {
                    state.execute_action(action, &keyboard);
                }
            }
            InputEvent::PointerMotion { event } => {
                let delta = event.delta();
                state.pointer_location.x =
                    (state.pointer_location.x + delta.x).clamp(0.0, state.output_size.w as f64);
                state.pointer_location.y =
                    (state.pointer_location.y + delta.y).clamp(0.0, state.output_size.h as f64);
                let pos = state.pointer_location;
                let under = state.surface_under(pos);
                pointer.motion(
                    state,
                    under,
                    &MotionEvent {
                        location: pos,
                        serial: SERIAL_COUNTER.next_serial(),
                        time: 0,
                    },
                );
                pointer.frame(state);
            }
            InputEvent::PointerButton { event } => {
                let button = event.button_code();
                let button_state = event.state();
                let serial = SERIAL_COUNTER.next_serial();

                if button_state == ButtonState::Pressed {
                    if keyboard.modifier_state().logo {
                        if let Some((window, _)) = state.space.element_under(state.pointer_location)
                        {
                            let window = window.clone();
                            if !state.workspaces.current().floating.contains(&window) {
                                state.workspaces.toggle_floating(&window);
                                state.retile();
                            }
                            if button == 0x110 {
                                state.start_move_grab(window, button, serial);
                                return;
                            } else if button == 0x111 {
                                state.start_resize_grab(
                                    window,
                                    button,
                                    serial,
                                    ResizeEdge::BottomRight,
                                );
                                return;
                            }
                        }
                    } else if let Some((window, _)) =
                        state.space.element_under(state.pointer_location)
                    {
                        let window = window.clone();
                        state.focus_window(Some(window), &keyboard);
                    }
                }

                pointer.button(
                    state,
                    &ButtonEvent {
                        button,
                        state: button_state,
                        serial,
                        time: 0,
                    },
                );
                pointer.frame(state);
            }
            InputEvent::PointerAxis { event } => {
                let source = event.source();
                let horizontal = event.amount(Axis::Horizontal).unwrap_or(0.0);
                let vertical = event.amount(Axis::Vertical).unwrap_or(0.0);
                let mut frame = AxisFrame::new(0).source(source);
                if horizontal != 0.0 {
                    frame = frame.value(Axis::Horizontal, horizontal);
                }
                if vertical != 0.0 {
                    frame = frame.value(Axis::Vertical, vertical);
                }
                if source == AxisSource::Finger {
                    if event.amount(Axis::Horizontal) == Some(0.0) {
                        frame = frame.stop(Axis::Horizontal);
                    }
                    if event.amount(Axis::Vertical) == Some(0.0) {
                        frame = frame.stop(Axis::Vertical);
                    }
                }
                pointer.axis(state, frame);
                pointer.frame(state);
            }
            _ => {}
        })?;

    event_loop
        .handle()
        .insert_source(udev_backend, |event, _, _state| match event {
            UdevEvent::Added { device_id, path } => {
                tracing::info!(?device_id, ?path, "GPU device added");
            }
            UdevEvent::Changed { device_id } => {
                tracing::info!(?device_id, "GPU device changed");
            }
            UdevEvent::Removed { device_id } => {
                tracing::info!(?device_id, "GPU device removed");
            }
        })?;

    while state.running {
        if let Some(stream) = listener.accept()? {
            state.insert_client(stream);
        }
        event_loop.dispatch(Some(Duration::from_millis(16)), &mut state)?;
        state.space.refresh();
        display.dispatch_clients(&mut state)?;
        display.flush_clients()?;
    }

    Ok(())
}
