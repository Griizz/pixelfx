use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fixture reach",
        canvas: reach!(extent, fit: [1.2, 1.0]),
        duration: 0.3,
        loop_: false,
        fps: 10.0,
        options: r##"{ "radius": 10.0, "wide": 4.0 }"##,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn extent(o: &Opts) -> Extent {
    Extent::ZERO.grow(o.num("radius"))
}

fn draw(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.disc(0.0, 0.0, o.num("radius"), hex("#ff8800"), 1.0);
    // a satellite `wide` px right of the reach's edge: it lies inside the box only when `wide` is small
    p.disc(o.num("radius") + o.num("wide"), 0.0, 3.0, hex("#00ccff"), 1.0);
}
