use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fixture sim",
        size: [40.0, 8.0],
        origin: [0.0, 4.0],
        duration: 0.5,
        loop_: false,
        fps: 10.0,
        options: r#"{ "seed": 1 }"#,
        layers: &[Layer::Base],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// a dot that moves two pixels a frame: frame i shows it at column 2i only if the frames are painted in order
struct Dot {
    x: f64,
}

impl Sim for Dot {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.x += dt * 20.0;
    }
    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(js::round(self.x), 0.0, 0xffff_ffff);
    }
}

fn create(_o: &Opts) -> Box<dyn Sim> {
    Box::new(Dot { x: 0.0 })
}
