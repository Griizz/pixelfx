use pixelfx::core::*;

/// A small disc on Base that emits light at the strength of its `ember_glow` option.
pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fixture glow",
        canvas: fixed!(size: [48.0, 36.0], origin: [24.0, 18.0]),
        duration: 0.2,
        loop_: false,
        fps: 10.0,
        bg: "dark",
        options: r##"{ "ember_glow": 1.0 }"##,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn draw(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.on(Layer::Base).glowing(o.num("ember_glow"), |p| p.disc(0.0, 0.0, 2.0, hex("#ff8800"), 1.0));
}
