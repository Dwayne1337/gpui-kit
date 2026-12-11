use gpui::{
    Context, Modifiers, MouseButton, Render, TestAppContext, Window, div, point, prelude::*, px,
};
use velorra::{HoverOverlay, PressIconButton};
use std::{cell::Cell, rc::Rc};

struct Host {
    presses: Rc<Cell<usize>>,
    drags: Rc<Cell<usize>>,
    hovered: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let presses = self.presses.clone();
        let drags = self.drags.clone();
        div()
            .id("surface")
            .relative()
            .size(px(200.0))
            .on_hover(cx.listener(|this, over, _, cx| {
                this.hovered = *over;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, move |_, _, _| drags.set(drags.get() + 1))
            .when(self.hovered, |el| {
                el.child(HoverOverlay::new("fade", div().size_full()))
            })
            .child(
                div().absolute().left(px(60.0)).top(px(60.0)).child(
                    PressIconButton::new("press", "icons/play.svg")
                        .size(40.0)
                        .on_press(move |_, _, _| presses.set(presses.get() + 1)),
                ),
            )
    }
}

#[gpui::test]
async fn surface_control_consumes_the_press_and_keeps_parent_hover(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let drags = Rc::new(Cell::new(0));
    let p = presses.clone();
    let d = drags.clone();
    let (host, cx) = cx.add_window_view(move |_, _| Host {
        presses: p,
        drags: d,
        hovered: false,
    });
    cx.run_until_parked();
    let control = point(px(80.0), px(80.0));
    cx.simulate_mouse_move(point(px(20.0), px(20.0)), None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(control, None, Modifiers::default());
    cx.run_until_parked();
    assert!(host.read_with(cx, |h, _| h.hovered));
    cx.simulate_mouse_down(control, MouseButton::Left, Modifiers::default());
    assert_eq!(presses.get(), 1);
    assert_eq!(
        drags.get(),
        0,
        "Control presses must not start a surface drag"
    );
    cx.simulate_mouse_up(
        point(px(220.0), px(220.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(
        presses.get(),
        1,
        "Releasing must not invoke the action twice"
    );
    cx.simulate_mouse_down(control, MouseButton::Right, Modifiers::default());
    assert_eq!(presses.get(), 1);
    cx.simulate_mouse_down(
        point(px(20.0), px(20.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(drags.get(), 1);
}
