use std::time::Duration;

use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, InputEvent, KeyboardKeyEvent,
            PointerAxisEvent, PointerButtonEvent,
        },
        renderer::{
            damage::OutputDamageTracker,
            element::{
                solid::SolidColorRenderElement,
                surface::WaylandSurfaceRenderElement,
                AsRenderElements,
            },
            gles::GlesRenderer,
            Color32F,
        },
        winit::{self, WinitEvent},
    },
    desktop::layer_map_for_output,
    input::pointer::{AxisFrame, ButtonEvent, MotionEvent},
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::EventLoop,
        wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
        wayland_server::{Display, ListeningSocket},
        winit::platform::pump_events::PumpStatus,
    },
    utils::{Rectangle, Transform, SERIAL_COUNTER},
};

use crate::state::OwmState;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<OwmState> = EventLoop::try_new()?;
    let mut display: Display<OwmState> = Display::new()?;

    let listener = ListeningSocket::bind_auto("wayland", 1..33)?;
    let socket_name = listener
        .socket_name()
        .and_then(|s| s.to_str())
        .unwrap_or("wayland-1")
        .to_string();
    tracing::info!(%socket_name, "Wayland socket listening (WAYLAND_DISPLAY={socket_name})");

    let mut state = OwmState::new(display.handle(), event_loop.get_signal(), "winit", socket_name);
    let keyboard = state.seat.add_keyboard(OwmState::xkb_config(), 200, 200)?;
    let pointer = state.seat.add_pointer();
    if std::env::args().any(|a| a == "--startup") {
        state.run_startup_commands();
    }

    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;
    let size = backend.window_size();
    let initial_scale = backend.window().scale_factor();
    state.output_size = size.to_f64().to_logical(initial_scale).to_i32_round();

    let mode = Mode {
        size,
        refresh: 60_000,
    };
    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "owm".into(),
            model: "winit".into(),
        },
    );
    let _global = output.create_global::<OwmState>(&display.handle());
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(Scale::Fractional(initial_scale)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    layer_map_for_output(&output).arrange();

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    while state.running {
        let status = winit.dispatch_new_events(|event| match event {
            WinitEvent::CloseRequested => {
                state.running = false;
            }
            WinitEvent::Focus(focused) => {
                if !focused {
                    state.release_all_keys(&keyboard);
                }
            }
            WinitEvent::Resized { size, scale_factor } => {
                state.output_size = size.to_f64().to_logical(scale_factor).to_i32_round();
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    Some(Scale::Fractional(scale_factor)),
                    None,
                );
                layer_map_for_output(&output).arrange();
                state.retile();
            }
            WinitEvent::Input(event) => match event {
                InputEvent::Keyboard { event } => {
                    let key_state = event.state();
                    let keycode = event.key_code();
                    if let Some(action) = keyboard.input(
                        &mut state,
                        keycode,
                        key_state,
                        0.into(),
                        0,
                        |state, mods, keysym| {
                            let raw_syms = keysym.raw_syms();
                            tracing::trace!(
                                ?keycode,
                                ?key_state,
                                logo = mods.logo,
                                alt = mods.alt,
                                shift = mods.shift,
                                ctrl = mods.ctrl,
                                ?raw_syms,
                                "Key event"
                            );
                            state.handle_key_binding(keycode, key_state, mods, &raw_syms)
                        },
                    ) {
                        state.execute_action(action, &keyboard);
                    }
                }
                InputEvent::PointerMotionAbsolute { event } => {
                    let pos = event.position_transformed(state.output_size);
                    state.pointer_location = pos;
                    let under = state.surface_under(pos);
                    pointer.motion(
                        &mut state,
                        under,
                        &MotionEvent {
                            location: pos,
                            serial: SERIAL_COUNTER.next_serial(),
                            time: 0,
                        },
                    );
                    pointer.frame(&mut state);
                }
                InputEvent::PointerButton { event } => {
                    let button = event.button_code();
                    let button_state = event.state();
                    let serial = SERIAL_COUNTER.next_serial();

                    if button_state == ButtonState::Pressed {
                        if keyboard.modifier_state().logo {
                            if let Some((window, _)) =
                                state.space.element_under(state.pointer_location)
                            {
                                let window = window.clone();
                                if !state.workspaces.current().floating.contains(&window) {
                                    state.workspaces.toggle_floating(&window);
                                    state.retile();
                                }
                                if button == 0x110 {
                                    tracing::info!("Super+Left: start move grab");
                                    state.start_move_grab(window, button, serial);
                                    return;
                                } else if button == 0x111 {
                                    tracing::info!("Super+Right: start resize grab");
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
                        &mut state,
                        &ButtonEvent {
                            button,
                            state: button_state,
                            serial,
                            time: 0,
                        },
                    );
                    pointer.frame(&mut state);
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
                    pointer.axis(&mut state, frame);
                    pointer.frame(&mut state);
                }
                _ => {}
            },
            _ => {}
        });

        if let PumpStatus::Exit(_) = status {
            break;
        }

        if let Some(stream) = listener.accept()? {
            state.insert_client(stream);
        }

        event_loop.dispatch(Some(Duration::ZERO), &mut state)?;
        state.space.refresh();

        let focused_win = state.workspaces.current().focused.clone();
        let scale = output.current_scale().fractional_scale();

        let render_res = {
            let (renderer, mut framebuffer) = backend.bind()?;
            let mut elements: Vec<CustomElement> = Vec::new();
            let layer_map = layer_map_for_output(&output);
            let (lower_layers, upper_layers): (Vec<_>, Vec<_>) = layer_map
                .layers()
                .rev()
                .partition(|s| matches!(s.layer(), smithay::wayland::shell::wlr_layer::Layer::Background | smithay::wayland::shell::wlr_layer::Layer::Bottom));

            for layer in upper_layers {
                if let Some(geo) = layer_map.layer_geometry(layer) {
                    let phys_loc = geo.loc.to_f64().to_physical(scale).to_i32_round();
                    elements.extend(
                        layer
                            .render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
                                renderer,
                                phys_loc,
                                scale.into(),
                                1.0,
                            )
                            .into_iter()
                            .map(CustomElement::Surface),
                    );
                }
            }

            for window in state.space.elements().rev() {
                if let Some(loc) = state.space.element_location(window) {
                    // Match Space::render_location(): subtract window.geometry().loc so CSD shadows
                    // align with Space::element_under() hit-testing and element_geometry().
                    let render_loc = loc - window.geometry().loc;
                    let phys_loc = render_loc.to_f64().to_physical(scale).to_i32_round();
                    let win_elems = window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
                        renderer,
                        phys_loc,
                        scale.into(),
                        1.0,
                    );
                    elements.extend(win_elems.into_iter().map(CustomElement::Surface));
                    if state.server_side_decorations {
                        let is_focused = focused_win.as_ref() == Some(window);
                        elements.extend(
                            crate::layout::window_border_elements(
                                &state.space,
                                window,
                                is_focused,
                                scale,
                            )
                            .into_iter()
                            .map(CustomElement::Border),
                        );
                    }
                }
            }

            for layer in lower_layers {
                if let Some(geo) = layer_map.layer_geometry(layer) {
                    let phys_loc = geo.loc.to_f64().to_physical(scale).to_i32_round();
                    elements.extend(
                        layer
                            .render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
                                renderer,
                                phys_loc,
                                scale.into(),
                                1.0,
                            )
                            .into_iter()
                            .map(CustomElement::Surface),
                    );
                }
            }

            damage_tracker.render_output(
                renderer,
                &mut framebuffer,
                0,
                &elements,
                Color32F::new(0.08, 0.09, 0.12, 1.0),
            )?
        };

        state.send_frame_callbacks(&output);
        display.dispatch_clients(&mut state)?;
        display.flush_clients()?;

        let damage: Option<Vec<Rectangle<i32, _>>> = render_res.damage.map(|d| d.to_vec());
        backend.submit(damage.as_deref())?;
    }

    Ok(())
}

smithay::backend::renderer::element::render_elements! {
    pub CustomElement<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Border=SolidColorRenderElement,
}
