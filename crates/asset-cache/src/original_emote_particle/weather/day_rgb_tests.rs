use super::*;
use crate::weather::checkpoint::{Reader, Writer};

#[test]
// Preserve the clean-spec recovered source literals at their recorded precision.
#[allow(clippy::excessive_precision)]
fn weather_day_rgb_separate_registers_overwrite_bytes_and_cold_resume_indefinite_identity() {
    let mut source = (*tests::rain()).clone();
    source.curves = [
        [0.07999995350837708, 0.6199995279312134],
        [0.07999998331069946, 0.6199995875358582],
        [0.1199999675154686, 0.6399995684623718],
    ]
    .map(|[a, b]| CurvePoints {
        points: vec![[0., a], [0.5, b], [1., a]],
    })
    .to_vec();
    let g = &mut source.generators[0];
    g.flags = (1 << 12) | GEN_KEEP_ONE;
    g.create.flags = 0;
    g.create.life = 0;
    g.create.life_random = 0;
    g.ops = [
        vec![],
        vec![Op {
            code: 0x16,
            reg: 0,
            args: vec![0x4e808080],
        }],
        vec![],
        vec![],
    ];
    for (channel, reg) in [(0, 4), (1, 2), (2, 0)] {
        g.ops[1].push(Op {
            code: 0x60 + channel,
            reg,
            args: vec![0, u32::from(channel) + 1, 0],
        });
        g.ops[2].push(Op {
            code: 0x3c + channel,
            reg,
            args: vec![],
        });
    }
    g.ops[2].push(Op {
        code: 0x27,
        reg: 0,
        args: vec![0.001f32.to_bits()],
    });
    let source = Arc::new(source);
    let camera = Camera {
        view: Mat4::IDENTITY,
        distance: 100.,
    };
    let mut sim = WeatherSimulation::new(source.clone(), &[0], 1).unwrap();
    sim.advance_to_at(1, camera, None, 0.).unwrap();
    assert_eq!(sim.simulation.particles[0].colour, [20, 20, 30, 78]);
    let id = sim.simulation.particles[0].id;
    sim.advance_to_at(100, camera, None, 0.5).unwrap();
    assert_eq!(sim.live_particles(), 1);
    assert_eq!(sim.simulation.particles[0].id, id);
    assert_eq!(sim.simulation.particles[0].colour, [158, 158, 163, 78]);
    let mut w = Writer::default();
    sim.encode_state(&mut w).unwrap();
    let mut cold = WeatherSimulation::decode_state(&mut Reader::new(&w.0), source, &[0]).unwrap();
    assert_eq!(
        sim.draws(camera, 1.).unwrap(),
        cold.draws(camera, 1.).unwrap()
    );
    cold.advance_to_at(100, camera, None, 0.).unwrap();
    let mut paused = Writer::default();
    cold.encode_state(&mut paused).unwrap();
    assert_eq!(
        w.0, paused.0,
        "same host tick preserves day RGB and UV state"
    );
    sim.advance_to_at(120, camera, None, 0.).unwrap();
    cold.advance_to_at(120, camera, None, 0.).unwrap();
    assert_eq!(cold.simulation.particles[0].colour, [20, 20, 30, 78]);
    assert_eq!(cold.simulation.particles[0].id, id);
    let mut a = Writer::default();
    let mut b = Writer::default();
    sim.encode_state(&mut a).unwrap();
    cold.encode_state(&mut b).unwrap();
    assert_eq!(a.0, b.0);
}

#[test]
fn weather_day_rgb_missing_curve_negative_wrap_and_no_alpha_repeat_multiplier() {
    let mut source = (*tests::rain()).clone();
    source.curves = vec![CurvePoints {
        points: vec![[0., 0.], [1., 1.]],
    }];
    let mut regs = [0; REGISTERS];
    regs[0] = 1;
    regs[1] = 2 << 5;
    assert_eq!(visibility::day_rgb(&source, &regs, 0, 0.5), 127);
    assert_eq!(visibility::day_factor(&source, &regs, 0, 0.5), 0.);
    source.curves[0].points = vec![[0., -1.], [1., -1.]];
    assert_eq!(visibility::day_rgb(&source, &regs, 0, 0.5), 0);
    source.curves[0].points = vec![[0., 2.], [1., 2.]];
    assert_eq!(
        visibility::day_rgb(&source, &regs, 0, 0.5),
        254,
        "positive255 overflow wraps, not saturates"
    );
    regs[0] = 0;
    assert_eq!(visibility::day_rgb(&source, &regs, 0, 0.5), 0);
}
