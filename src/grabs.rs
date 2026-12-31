use smithay::{
    desktop::Window,
    input::pointer::{
        AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
        GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData as PointerGrabStartData,
        MotionEvent, PointerGrab, PointerInnerHandle, RelativeMotionEvent,
    },
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::state::OwmState;

pub struct MoveSurfaceGrab {
    pub start_data: PointerGrabStartData<OwmState>,
    pub window: Window,
    pub initial_window_location: Point<i32, Logical>,
}

impl PointerGrab<OwmState> for MoveSurfaceGrab {
    fn motion(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        _focus: Option<(<OwmState as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let delta = event.location - self.start_data.location;
        let new_loc = (
            self.initial_window_location.x + delta.x.round() as i32,
            self.initial_window_location.y + delta.y.round() as i32,
        );
        data.space.map_element(self.window.clone(), new_loc, true);
    }

    fn relative_motion(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        focus: Option<(<OwmState as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &ButtonEvent,
    ) {
        handle.button(data, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        details: AxisFrame,
    ) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut OwmState, handle: &mut PointerInnerHandle<'_, OwmState>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &PointerGrabStartData<OwmState> {
        &self.start_data
    }

    fn unset(&mut self, _data: &mut OwmState) {}
}

pub struct ResizeSurfaceGrab {
    pub start_data: PointerGrabStartData<OwmState>,
    pub window: Window,
    pub edges: ResizeEdge,
    pub initial_rect: Rectangle<i32, Logical>,
}

impl PointerGrab<OwmState> for ResizeSurfaceGrab {
    fn motion(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        _focus: Option<(<OwmState as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let delta = event.location - self.start_data.location;
        let dx = delta.x.round() as i32;
        let dy = delta.y.round() as i32;

        let mut new_x = self.initial_rect.loc.x;
        let mut new_y = self.initial_rect.loc.y;
        let mut new_w = self.initial_rect.size.w;
        let mut new_h = self.initial_rect.size.h;

        match self.edges {
            ResizeEdge::Left | ResizeEdge::TopLeft | ResizeEdge::BottomLeft => {
                new_w = (self.initial_rect.size.w - dx).max(100);
                new_x = self.initial_rect.loc.x + (self.initial_rect.size.w - new_w);
            }
            ResizeEdge::Right | ResizeEdge::TopRight | ResizeEdge::BottomRight => {
                new_w = (self.initial_rect.size.w + dx).max(100);
            }
            _ => {}
        }

        match self.edges {
            ResizeEdge::Top | ResizeEdge::TopLeft | ResizeEdge::TopRight => {
                new_h = (self.initial_rect.size.h - dy).max(80);
                new_y = self.initial_rect.loc.y + (self.initial_rect.size.h - new_h);
            }
            ResizeEdge::Bottom | ResizeEdge::BottomLeft | ResizeEdge::BottomRight => {
                new_h = (self.initial_rect.size.h + dy).max(80);
            }
            _ => {}
        }

        if let Some(toplevel) = self.window.toplevel() {
            toplevel.with_pending_state(|s| {
                s.size = Some(Size::from((new_w, new_h)));
            });
            toplevel.send_configure();
        }
        data.space
            .map_element(self.window.clone(), (new_x, new_y), false);
    }

    fn relative_motion(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        focus: Option<(<OwmState as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &ButtonEvent,
    ) {
        handle.button(data, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        details: AxisFrame,
    ) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut OwmState, handle: &mut PointerInnerHandle<'_, OwmState>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut OwmState,
        handle: &mut PointerInnerHandle<'_, OwmState>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &PointerGrabStartData<OwmState> {
        &self.start_data
    }

    fn unset(&mut self, _data: &mut OwmState) {}
}
