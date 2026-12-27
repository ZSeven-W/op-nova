use super::*;

// Cross sections run from the caudal peduncle to the snout. All fins are
// geometry, rooted in the body, so the same spine can move the entire fish.
pub(super) fn fish(b: &mut Sculpt, large: bool) {
    if !large {
        return moonfish(b);
    }
    let body = 0xf14827;
    let rim = 0xffa12e;
    let glint = 0xffcf53;
    let dark = 0x821434;
    let rows = (0..=84)
        .map(|i| {
            let t = (i as f32 / 84. * PI).cos() * -0.5 + 0.5;
            let radius = (PI * t.powf(1.47)).sin().max(0.).powf(0.64);
            let r = radius * 0.383 + (1. - t) * 0.058 + 0.006;
            [-0.68 + 1.59 * t, r * 0.66, r, 0., 0.015 + 0.039 * (t * PI).sin() - 0.066 * t * t]
        })
        .collect::<Vec<_>>();
    let mesh = Mesh3d::loft_z(&rows, 48).unwrap();
    b.add(Matte, &mesh, yaw(FRAC_PI_2), |p, n| {
        // Broad counter-shaded stripes follow the flanks instead of a
        // screen-space texture, and stay attached to the moving spine.
        let stripe = (p.x * 3.84 - p.y * p.y * 1.55 + 0.09 * (p.y * 7. + p.x * 4.).sin()).rem_euclid(1.);
        let base = if p.y < -0.225 {
            0xffca83
        } else if p.x > 0.514 {
            0xff7734
        } else if stripe < 0.11 {
            0xbd2340
        } else if stripe < 0.37 {
            0xffedc9
        } else if stripe > 0.72 {
            0xdd2e2a
        } else {
            body
        };
        shade(base, (0.86 + n.y * 0.15 + n.z.abs() * 0.16).clamp(0.7, 1.13))
    });
    // Fan-shaped membranes follow quadratic edge curves with bright fin rays.
    let fin = |b: &mut Sculpt, root: Vec3, base: Vec3, a: Vec3, ctrl: Vec3, z: Vec3, steps: usize| {
        let rim_pt = |i: usize| {
            let t = i as f32 / steps as f32;
            let tip = a.lerp(ctrl, t).lerp(ctrl.lerp(z, t), t);
            let rib = if i.is_multiple_of(2) { 1. } else { 0.971 };
            root.lerp(base, t).lerp(tip, rib)
        };
        for i in 0..steps {
            let ra = root.lerp(base, i as f32 / steps as f32);
            let rb = root.lerp(base, (i + 1) as f32 / steps as f32);
            let (ta, tb) = (rim_pt(i), rim_pt(i + 1));
            for (j, (u, v)) in [(0., 0.38), (0.38, 0.59), (0.59, 0.89), (0.89, 1.)].into_iter().enumerate()
            {
                let (p, q, r, s) = (ra.lerp(ta, u), rb.lerp(tb, u), rb.lerp(tb, v), ra.lerp(ta, v));
                let c = [dark, body, if i % 3 == 0 { rim } else { body }, rim][j];
                b.face(Matte, c, p, q, r);
                b.face(Matte, c, p, r, s);
            }
            if i % 2 == 0 {
                b.tube(Paint, rim, ra.to_array(), ta.to_array(), 0.013, 0.003);
            }
        }
    };
    let v = Vec3::new;
    // A split, translucent-looking tail with scalloped distal edges.
    for sign in [-1., 1.] {
        fin(
            b,
            v(-0.55, 0.017, 0.),
            v(-0.612, 0., 0.),
            v(-1.074, 0.39 * sign, 0.),
            v(-1.12, 0.22 * sign, 0.07),
            v(-0.869, 0.011 * sign, 0.),
            10,
        );
        fin(
            b,
            v(0.323, 0.00, sign * 0.215),
            v(0.18, -0.084, sign * 0.22),
            v(-0.37, 0.06, sign * 0.48),
            v(-0.46, -0.31, sign * 0.56),
            v(-0.14, -0.476, sign * 0.28),
            12,
        );
        // Operculum, golden iris and two catchlights on either side.
        b.egg(
            Paint,
            shade(body, 1.07),
            place(0.461, 0.012, sign * 0.196) * roll(0.27),
            [0.188, 0.241, 0.106],
        );
        b.egg(Matte, dark, place(0.557, 0.117, sign * 0.224) * roll(-0.1), [0.125, 0.129, 0.087]);
        b.oval(Light, glint, [0.563, 0.118, sign * 0.258], [0.103, 0.111, 0.074]);
        b.oval(Glass, 0x10283a, [0.587, 0.119, sign * 0.30], [0.068, 0.084, 0.051]);
        b.oval(Light, 0xffffff, [0.611, 0.155, sign * 0.344], [0.023, 0.023, 0.014]);
        b.oval(Light, rim, [0.548, 0.096, sign * 0.344], [0.009, 0.009, 0.008]);
        for j in 0..3 {
            let x = 0.29 + j as f32 * 0.043;
            b.tube(Matte, dark, [x, 0.141, sign * 0.251], [x - 0.06, -0.027, sign * 0.286], 0.012, 0.005);
        }
        for j in 0..8 {
            let u = j as f32 / 7.;
            let x = 0.356 + 0.168 * u;
            let y = -0.087 + 0.052 * (u * PI).sin();
            b.oval(Light, glint, [x, y, sign * (0.275 + 0.031 * (u * PI).sin())], [0.012, 0.012, 0.008]);
        }
        b.egg(Paint, 0xbc2032, place(0.55, 0.226, sign * 0.23) * roll(-0.32), [0.148, 0.037, 0.067]);
        b.tube(Matte, INK, [0.672, -0.087, sign * 0.195], [0.896, -0.07, sign * 0.039], 0.015, 0.024);
    }
    fin(
        b,
        v(0.401, 0.27, 0.),
        v(-0.473, 0.115, 0.),
        v(0.263, 0.531, 0.),
        v(-0.14, 0.814, -0.025),
        v(-0.68, 0.24, 0.),
        16,
    );
    fin(
        b,
        v(0.147, -0.235, 0.),
        v(-0.397, -0.14, 0.),
        v(-0.01, -0.359, 0.),
        v(-0.382, -0.47, 0.),
        v(-0.569, -0.26, 0.),
        8,
    );
    b.oval(Paint, 0xff9e51, [0.747, -0.128, 0.], [0.179, 0.053, 0.171]);
    b.oval(Paint, body, [0.817, -0.039, 0.], [0.111, 0.044, 0.14]);
    {
        for j in 0..7 {
            let t = j as f32 / 6.;
            b.tube(
                Paint,
                0xffbd6b,
                [0.48 - t * 0.85, 0.31 - t * 0.19, 0.],
                [0.333 - t * 0.942, 0.594 + 0.19 * (t * PI).sin() - 0.19 * t, 0.],
                0.036,
                0.003,
            );
        }
        for j in 0..3 {
            b.tube(
                Matte,
                WHITE,
                [0.77 + j as f32 * 0.043, -0.093, 0.15 - j as f32 * 0.021],
                [0.788 + j as f32 * 0.043, -0.036, 0.145 - j as f32 * 0.02],
                0.023,
                0.003,
            );
        }
    }
}

pub(super) fn diver(b: &mut Sculpt) {
    let yellow = 0xffbc1a;
    let teal = 0x007da2;
    b.profile(
        Paint,
        yellow,
        yaw(FRAC_PI_2),
        24,
        &[
            [-0.814, 0.111, 0.163, 0., 0.],
            [-0.626, 0.281, 0.29, 0., 0.],
            [-0.26, 0.414, 0.44, 0., 0.],
            [0.18, 0.467, 0.477, 0., 0.],
            [0.53, 0.416, 0.429, 0., 0.],
            [0.738, 0.205, 0.294, 0., 0.],
            [0.834, 0.076, 0.105, 0., 0.],
        ],
    );
    for (x, r) in [(-0.535, 0.344), (-0.422, 0.382), (0.479, 0.451)] {
        b.hoop(Alloy, STEEL, place(x, 0., 0.) * yaw(FRAC_PI_2), r, 0.029);
    }
    b.oval(Glass, 0x32c9ed, [0.638, 0.044, 0.], [0.329, 0.329, 0.404]);
    for s in [-1., 1.] {
        b.oval(Alloy, INK, [0.139, 0.034, s * 0.415], [0.355, 0.347, 0.128]);
        b.hoop(Alloy, HAZE, place(0.145, 0.042, s * 0.514), 0.277, 0.041);
        b.oval(Glass, teal, [0.145, 0.042, s * 0.53], [0.247, 0.247, 0.124]);
        b.oval(Light, 0x89feff, [0.203, 0.126, s * 0.637], [0.107, 0.051, 0.022]);
        b.oval(Light, 0xd4ffff, [0.042, 0.089, s * 0.65], [0.041, 0.034, 0.018]);
        b.tube(Alloy, INK, [-0.32, -0.451, 0.26 * s], [0.61, -0.451, 0.26 * s], 0.037, 0.033);
        for j in 0..3 {
            let x = -0.51 + j as f32 * 0.058;
            b.block(Alloy, INK, place(x, 0., (0.361 + j as f32 * 0.024) * s), [0.028, 0.18, 0.02]);
        }
    }
    b.block(Paint, 0xfc7122, place(-0.214, 0.439, 0.), [0.447, 0.187, 0.357]);
    b.tube(Alloy, STEEL, [-0.22, 0.51, 0.], [-0.22, 0.794, 0.], 0.048, 0.051);
    b.tube(Alloy, INK, [-0.22, 0.771, 0.], [-0.016, 0.771, 0.], 0.067, 0.065);
    b.oval(Light, SKY, [0., 0.771, 0.], [0.041, 0.054, 0.054]);
    b.tube(Paint, 0xff5f16, [-0.77, 0., 0.], [-0.93, 0., 0.], 0.191, 0.141);
    b.hoop(Alloy, INK, place(-0.93, 0., 0.) * yaw(FRAC_PI_2), 0.27, 0.043);
    b.egg(Alloy, HAZE, place(-0.939, 0., 0.) * pitch(0.418), [0.031, 0.237, 0.058]);
    b.tube(Alloy, STEEL, [0.455, -0.265, 0.29], [0.856, -0.229, 0.29], 0.088, 0.101);
    b.oval(Light, WHITE, [0.877, -0.225, 0.293], [0.071, 0.092, 0.089]);
}
pub(super) fn pod(b: &mut Sculpt) {
    b.oval(Paint, WHITE, [0., 0., 0.], [0.51, 0.848, 0.49]);
    b.hoop(Paint, RED, pitch(FRAC_PI_2), 0.466, 0.079);
    b.hoop(Paint, RED, place(0., -0.29, 0.) * pitch(FRAC_PI_2), 0.43, 0.075);
    b.oval(Glass, INK, [0., 0.222, 0.331], [0.347, 0.325, 0.22]);
    b.oval(Light, SKY, [0., 0.246, 0.419], [0.279, 0.261, 0.155]);
    b.block(Alloy, STEEL, place(0., -0.71, 0.), [0.698, 0.2, 0.706]);
    b.oval(Light, GOLD, [0., 0.82, 0.], [0.147, 0.189, 0.147]);
}

// A lighter, fork-tailed shoaling fish. Its separate profile also keeps
// distant swimmers inexpensive when a school crosses the camera.
fn moonfish(b: &mut Sculpt) {
    let mut rows = vec![];
    for i in 0..=27 {
        let t = i as f32 / 27.;
        let r = (PI * t.powf(1.27)).sin().max(0.).powf(0.66) * 0.29 + 0.034 * (1. - t) + 0.012;
        rows.push([-0.604 + t * 1.5, r * 0.59, r, 0., 0.032 * (t * PI).sin()]);
    }
    let m = Mesh3d::loft_z(&rows, 18).unwrap();
    b.add(Matte, &m, yaw(FRAC_PI_2), |p, _| {
        if p.y > 0.128 {
            0x06489f
        } else if p.y > 0.051 {
            0x15d9ff
        } else if p.y > -0.005 {
            0x66fffa
        } else if p.y > -0.089 {
            0x0677e6
        } else {
            0xb2fbff
        }
    });
    let side = pitch(FRAC_PI_2);
    for s in [-1., 1.] {
        b.plate(
            Paint,
            GOLD,
            side * Mat4::from_scale(Vec3::new(1., 1., s)),
            0.031,
            &[[-0.502, -0.024], [-1.087, -0.385], [-0.805, 0.005], [-0.553, 0.026]],
        );
        b.oval(Alloy, INK, [0.623, 0.07, 0.107 * s], [0.081, 0.072, 0.061]);
        b.oval(Light, WHITE, [0.643, 0.091, 0.16 * s], [0.029, 0.03, 0.021]);
        b.egg(Paint, 0xffbd29, place(0.152, -0.052, 0.181 * s) * roll(0.28), [0.24, 0.066, 0.028]);
    }
    b.plate(
        Paint,
        0x0ba2ee,
        side,
        0.049,
        &[[-0.344, -0.19], [-0.256, -0.439], [0.484, -0.235], [0.11, -0.144]],
    );
}
