use super::*;

pub(super) fn tram(b: &mut Sculpt) {
    let red = 0xbe332b;
    let green = 0x056e61;
    b.block(Alloy, INK, place(0., 0.106, 0.), [1.139, 0.317, 2.03]);
    b.block(Paint, green, place(0., 0.325, 0.), [1.114, 0.465, 1.912]);
    b.block(Paint, WHITE, place(0., 0.756, 0.), [1.088, 0.539, 1.878]);
    for s in [-1., 1.] {
        for n in 0..4 {
            let z = (n as f32 - 1.5) * 0.432;
            b.block(Glass, 0x1d4054, place(0.548 * s, 0.743, z), [0.041, 0.47, 0.375]);
            b.block(Light, 0xffbb56, place(0.574 * s, 0.747, z), [0.02, 0.38, 0.31]);
        }
        for n in [-1., 1.] {
            b.tube(Alloy, STEEL, [0.404 * s, 0., 0.66 * n], [0.587 * s, 0., 0.66 * n], 0.157, 0.159);
            b.block(Paint, red, place(0.52 * s, 0.78, n * 0.899), [0.087, 0.556, 0.096]);
            b.oval(Light, GOLD, [0.373 * s, 0.364, n * 0.942], [0.082, 0.082, 0.072]);
        }
        b.block(Alloy, GOLD, place(0.55 * s, 0.486, 0.), [0.048, 0.043, 1.86]);
        b.block(Glass, 0x144457, place(0.231 * s, 0.756, 0.94), [0.411, 0.426, 0.043]);
        b.block(Light, 0xffdb7c, place(0.231 * s, 0.71, 0.963), [0.347, 0.252, 0.043]);
    }
    b.block(Paint, red, place(0., 1.013, 0.), [1.26, 0.172, 2.104]);
    b.block(Paint, 0xe85832, place(0., 1.128, 0.), [1.116, 0.136, 1.967]);
    b.block(Alloy, 0x514053, place(0., 1.254, -0.19), [0.632, 0.159, 1.297]);
    for j in 0..6 {
        b.block(Alloy, HAZE, place(0., 1.335, -0.691 + j as f32 * 0.171), [0.575, 0.068, 0.074]);
    }
    for s in [-1., 1.] {
        b.tube(Alloy, GOLD, [0.417 * s, 1.199, -0.867], [0.417 * s, 1.199, 0.859], 0.019, 0.02);
        b.tube(Alloy, INK, [s * 0.285, 1.19, 0.532], [0., 1.553, 0.676], 0.036, 0.039);
    }
    b.tube(Alloy, GOLD, [-0.42, 1.553, 0.676], [0.42, 1.553, 0.676], 0.032, 0.032);
    b.oval(Alloy, INK, [0., 0.347, 0.983], [0.157, 0.157, 0.08]);
    b.oval(Light, 0xffed91, [0., 0.347, 1.035], [0.114, 0.114, 0.105]);
    b.block(Alloy, GOLD, place(0., 1.115, 0.98), [0.625, 0.208, 0.087]);
    b.block(Alloy, INK, place(0., 1.123, 1.036), [0.571, 0.153, 0.045]);
    b.block(Light, WHITE, place(0., 1.119, 1.063), [0.417, 0.057, 0.041]);
}
pub(super) fn rabbit(b: &mut Sculpt) {
    let peach = 0xff907c;
    b.oval(Matte, 0xffdeb0, [0., 0., 0.], [0.524, 0.581, 0.465]);
    b.oval(Matte, WHITE, [0., 0.357, 0.119], [0.716, 0.612, 0.576]);
    for s in [-1., 1.] {
        b.egg(Matte, WHITE, place(0.34 * s, 1.02, 0.) * roll(-s * 0.206), [0.193, 0.562, 0.186]);
        b.egg(Matte, peach, place(0.34 * s, 1.084, 0.15) * roll(-s * 0.206), [0.102, 0.395, 0.046]);
        b.oval(Glass, 0x332039, [0.268 * s, 0.408, 0.642], [0.078, 0.102, 0.039]);
        b.oval(Light, 0xffffff, [0.268 * s - 0.021, 0.445, 0.677], [0.022, 0.024, 0.016]);
        b.oval(Matte, peach, [0.393 * s, 0.257, 0.569], [0.106, 0.06, 0.044]);
        b.oval(Matte, WHITE, [0.309 * s, -0.454, 0.242], [0.223, 0.129, 0.226]);
    }
    b.oval(Matte, 0x602938, [0., 0.275, 0.697], [0.074, 0.05, 0.039]);
    b.oval(Matte, RED, [0., -0.103, 0.204], [0.566, 0.136, 0.478]);
    b.egg(Matte, RED, place(0.367, -0.298, 0.654) * roll(0.47), [0.096, 0.252, 0.074]);
}
pub(super) fn gate(b: &mut Sculpt) {
    for s in [-1., 1.] {
        b.block(Paint, 0x693327, place(s * 0.62, 0.05, 0.), [0.192, 0.91, 0.224]);
        b.block(Alloy, INK, place(s * 0.62, -0.288, 0.082), [0.373, 0.196, 0.519]);
        b.oval(Light, RED, [0.62 * s, 0.528, 0.], [0.109, 0.11, 0.109]);
    }
    b.block(Paint, 0xc32423, place(0., 0.16, 0.), [1.915, 0.46, 0.271]);
    for n in -2..=2 {
        b.block(Paint, WHITE, place(n as f32 * 0.344, 0.16, 0.146) * roll(-0.425), [0.172, 0.433, 0.03]);
    }
}
