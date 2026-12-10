use pixelfx::core::*;

/// Draws on Base every frame and on Light only in the first half of the clip.
pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fixture layers",
        geometry: fixed!(size: [32.0, 24.0], origin: [16.0, 12.0]),
        duration: 0.5,
        loop_: false,
        fps: 10.0,
        bg: "dark",
        options: r##"{}"##,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn draw(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    p.on(Layer::Base).disc(0.0, 0.0, 3.0, hex("#ff8800"), 0.9);
    if t < 0.25 {
        p.on(Layer::Light).glow(0.0, 0.0, 8.0, hex("#ffcc66"), 0.5);
    }
}
