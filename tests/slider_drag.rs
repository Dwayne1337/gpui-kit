use gpui::{Context, MouseButton, Render, TestAppContext, Window, div, point, prelude::*, px};
use velorra::Slider;

struct Host {
    values: [f64; 2],
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        div()
            .w(px(200.))
            .flex()
            .flex_col()
            .children(
                self.values
                    .iter()
                    .copied()
                    .enumerate()
                    .map(move |(i, value)| {
                        let owner = owner.clone();
                        Slider::new(("slider", i), value, 0., 100.).on_change(
                            move |value, _, cx| {
                                owner.update(cx, |host, cx| {
                                    host.values[i] = value;
                                    cx.notify(); // Rebuild the slider during the active gesture.
                                });
                            },
                        )
                    }),
            )
    }
}

#[gpui::test]
async fn drag_survives_rerender_and_stays_with_its_slider(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, _| Host { values: [0., 0.] });
    cx.run_until_parked();
    let modifiers = Default::default();
    cx.simulate_mouse_down(point(px(7.), px(12.)), MouseButton::Left, modifiers);
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(100.), px(12.)), Some(MouseButton::Left), modifiers);
    cx.run_until_parked();
    host.read_with(cx, |host, _| {
        assert!((host.values[0] - 50.).abs() < 1.);
        assert_eq!(host.values[1], 0.);
    });
    // Continue outside the track after another rerender, crossing the other slider.
    cx.simulate_mouse_move(point(px(193.), px(40.)), Some(MouseButton::Left), modifiers);
    cx.run_until_parked();
    host.read_with(cx, |host, _| {
        assert_eq!(host.values, [100., 0.]);
    });
    cx.simulate_mouse_up(point(px(193.), px(40.)), MouseButton::Left, modifiers);
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(7.), px(12.)), None, modifiers);
    host.read_with(cx, |host, _| assert_eq!(host.values, [100., 0.]));
}
