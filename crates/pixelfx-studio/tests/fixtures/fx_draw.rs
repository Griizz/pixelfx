use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fixture draw",
        size: [32.0, 24.0],
        origin: [16.0, 12.0],
        duration: 0.5,
        loop_: false,
        fps: 10.0,
        bg: "dark",
        options: r##"{ "boom": 0, "spin": 0, "sleep": 0, "radius": 3.0, "tint": "#ff8800" }"##,
        layers: &[Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn draw(p: &mut Painter<'_>, t: f64, o: &Opts) {
    if o.num("sleep") > 0.0 {
        std::thread::sleep(std::time::Duration::from_millis(o.num("sleep") as u64));
    }
    if o.num("spin") > 0.0 {
        loop {
            std::hint::black_box(t);
        }
    }
    if o.num("boom") > 0.0 {
        let v: Vec<u8> = Vec::new();
        let i = (t * 100.0) as usize;
        p.px(0.0, 0.0, u32::from(v[i]));
    }
    p.disc(0.0, 0.0, o.num("radius") + t * 8.0, o.color("tint"), 0.9);
    p.glow(0.0, 0.0, 10.0, hex("#ffcc66"), 0.5);
}
