//! Original editable industrial design studies in OP Studio units.
use crate::i18n::tr;
use op_editor_core::model3d::{
    Model3d, Part,
    Solid::{self, *},
};
type V = [i32; 3];
const INK: u32 = 0x202332;
const STEEL: u32 = 0x505564;
const WHITE: u32 = 0xeeeae1;
const AMBER: u32 = 0xff8c09;
const BLUE: u32 = 0x32eafa;
#[derive(Default)]
struct Kit(Vec<Part>);
impl Kit {
    fn add(&mut self, name: &str, kind: Solid, at: V, size: V, color: u32, ang: V) {
        let id = if self.0.iter().any(|p| p.id == name) {
            format!("{name} {:02}", self.0.len())
        } else {
            name.into()
        };
        let mut p = Part::new(id, kind);
        p.group = name.into();
        p.color = format!("#{color:06x}");
        p.at = at.map(|v| v as f32);
        p.size = size.map(|v| v as f32);
        p.rotate = ang.map(|v| v as f32);
        p.metallic = if color == STEEL || color == INK { 0.59 } else { 0.22 };
        p.roughness = 0.32;
        p.clearcoat = 0.62;
        p.specular = 0.72;
        if color == BLUE || color == 0xffbe39 {
            p.emission = 0.92;
        }
        self.0.push(p)
    }
    fn p(&mut self, n: &str, k: Solid, a: V, s: V, c: u32) {
        self.add(n, k, a, s, c, [0; 3]);
    }
    fn face(&mut self, n: &str, k: Solid, z: i32, d: i32, h: i32, c: u32) {
        self.add(n, k, [0, 0, z], [d, h, d], c, [90, 0, 0]);
    }
    fn finish(self) -> Model3d {
        Model3d {
            parts: self.0,
            softbox: true,
            shadows: false,
            fill_light: 0.56,
            yaw: 28.,
            pitch: 12.,
            zoom: 0.91,
            ..Default::default()
        }
    }
}
pub fn probe() -> Model3d {
    let mut k = Kit::default();
    k.p(tr("琥珀装甲", "Amber armor"), Sphere, [0, 0, 14], [173, 165, 153], AMBER);
    k.p(tr("内骨骼", "Frame"), Sphere, [0, 0, 0], [180, 167, 176], INK);
    k.p(tr("陶瓷机身", "Ceramic body"), Sphere, [0, 0, -9], [183, 170, 171], WHITE);
    k.p(tr("尾部护罩", "Rear shell"), Sphere, [0, 0, -56], [153, 142, 91], AMBER);
    k.face(tr("后盖", "Back cover"), Cylinder, -93, 85, 11, INK);
    for (i, (z, d, h, c)) in [
        (65, 129, 14, INK),
        (73, 124, 8, STEEL),
        (77, 118, 9, WHITE),
        (81, 111, 10, INK),
        (87, 105, 6, 0x414759),
        (91, 100, 6, 0x101528),
    ]
    .into_iter()
    .enumerate()
    {
        k.face(
            &tr_format!("镜头环 {0}", "Lens ring {0}", format_args!("{:02}", i + 1)),
            Cylinder,
            z,
            d,
            h,
            c,
        );
    }
    k.p(tr("光学玻璃", "Optical glass"), Sphere, [0, 0, 91], [97, 97, 34], 0x09132a);
    for (r, z, c) in [
        (42, 100, 0x2e4359),
        (36, 103, 0x086587),
        (31, 105, 0x133457),
        (25, 107, BLUE),
        (21, 108, 0x117391),
        (17, 109, 0x050d20),
    ] {
        k.face(tr("虹膜", "Iris"), Cylinder, z, r * 2, 2, c);
    }
    for j in 0..40 {
        let a = j * 9;
        let (s, c) = (a as f32).to_radians().sin_cos();
        k.add(
            tr("刻度", "Tick"),
            Box,
            [(s * 39.).round() as i32, (c * 39.).round() as i32, 102],
            [1, if j % 5 == 0 { 5 } else { 3 }, 1],
            if j % 5 == 0 { BLUE } else { STEEL },
            [0, 0, -a],
        );
    }
    k.p(tr("高光", "Highlight"), Sphere, [-21, 25, 105], [8, 4, 2], 0xc0edff);
    k.p(tr("高光", "Highlight"), Sphere, [-15, 31, 104], [4, 3, 2], 0x6394ca);
    for s in [-1, 1] {
        for (x, r, w, c) in [
            (85, 79, 19, INK),
            (96, 70, 9, STEEL),
            (102, 72, 9, INK),
            (112, 74, 15, AMBER),
            (125, 71, 17, WHITE),
            (134, 63, 6, STEEL),
            (138, 55, 4, INK),
            (141, 39, 4, 0x334464),
            (144, 28, 3, BLUE),
            (146, 23, 3, INK),
        ] {
            k.add(tr("推进器", "Thruster"), Cylinder, [x * s, 0, -9], [r, w, r], c, [0, 0, 90]);
        }
        for j in 0..12 {
            let a = j * 30;
            let (sn, cs) = (a as f32).to_radians().sin_cos();
            k.add(
                tr("涡轮", "Turbine"),
                Box,
                [141 * s, (cs * 21.) as i32, (sn * 21.) as i32 - 9],
                [3, 8, 3],
                STEEL,
                [a + 18, 0, 0],
            );
        }
        for z in [-1, 1] {
            k.add(tr("关节", "Joint"), Cylinder, [s * 45, -62, 37 * z], [29, 28, 29], INK, [0, 0, 33 * s]);
            k.add(
                tr("支架", "Strut"),
                Capsule,
                [s * 55, -79, 46 * z],
                [16, 43, 18],
                STEEL,
                [-z * 26, 0, s * 23],
            );
            k.add(
                tr("起落架", "Landing gear"),
                Capsule,
                [s * 62, -88, 50 * z],
                [15, 39, 17],
                WHITE,
                [-z * 22, 0, s * 18],
            );
            k.add(tr("脚垫", "Foot pad"), Sphere, [s * 68, -104, z * 57], [14, 14, 15], AMBER, [0; 3]);
        }
        k.add(tr("散热盖", "Vent cover"), Box, [s * 44, 52, 49], [28, 11, 34], STEEL, [36, 0, -s * 29]);
        for i in 0..3 {
            k.add(
                tr("散热槽", "Vent"),
                Box,
                [s * (37 + 6 * i), 60 - i * 3, 53],
                [3, 5, 22],
                INK,
                [36, 0, -s * 29],
            );
        }
        k.add(tr("识别条", "ID strip"), Box, [s * 72, 37, 25], [20, 9, 3], INK, [0, s * 69, s * 17]);
        for j in 0..2 {
            k.add(
                tr("状态灯", "Status light"),
                Box,
                [s * (73 + 3 * j), 37, 29 - 8 * j],
                [6, 3, 5],
                BLUE,
                [0, s * 69, 0],
            );
        }
    }
    k.p(tr("底座", "Base"), Cylinder, [0, -82, 0], [76, 16, 76], STEEL);
    k.p(tr("下视灯", "Downlight"), Cylinder, [0, -91, 0], [48, 6, 48], BLUE);
    k.p(tr("天线座", "Antenna mount"), Cylinder, [31, 79, -19], [22, 14, 22], INK);
    k.p(tr("接头", "Connector"), Cylinder, [31, 89, -19], [13, 10, 13], AMBER);
    k.add(tr("天线", "Antenna"), Cylinder, [35, 111, -19], [3, 43, 3], STEEL, [0, 0, -11]);
    k.p(tr("信标", "Beacon"), Sphere, [39, 132, -19], [7; 3], 0xffbe39);
    k.p(tr("舱盖", "Hatch"), Box, [0, 81, 9], [46, 9, 47], 0x454859);
    for i in -2..=2 {
        k.p(tr("排气孔", "Exhaust"), Box, [i * 7, 86, 9], [3, 2, 29], INK);
    }
    k.finish()
}
pub fn reactor() -> Model3d {
    let mut k = Kit::default();
    k.p(tr("能量芯", "Power core"), Cylinder, [0, 0, 0], [51, 151, 51], 0xffbe39);
    for s in [-1, 1] {
        for (y, d, h, c) in [
            (89, 126, 28, STEEL),
            (70, 131, 9, AMBER),
            (108, 93, 12, INK),
            (54, 68, 16, AMBER),
            (43, 65, 7, INK),
        ] {
            k.p(tr("电极", "Electrode"), Cylinder, [0, y * s, 0], [d, h, d], c);
        }
    }
    for i in 0..7 {
        let (a, b) = (i as f32 * std::f32::consts::TAU / 7.).sin_cos();
        k.p(
            tr("钛合金框架", "Titanium frame"),
            Cylinder,
            [(a * 55.) as i32, 0, (b * 55.) as i32],
            [8, 159, 8],
            STEEL,
        );
        k.p(tr("铜线圈", "Copper coil"), Torus, [0, (i - 3) * 12, 0], [75, 4, 75], 0xd96922);
    }
    k.finish()
}
pub fn camera() -> Model3d {
    let mut k = Kit::default();
    k.p(tr("机身", "Body"), Box, [0, 0, 0], [210, 127, 83], 0x323441);
    k.p(tr("机顶", "Top plate"), Box, [0, 51, 0], [211, 32, 86], WHITE);
    k.p(tr("底板", "Base plate"), Box, [0, -57, 0], [212, 15, 85], STEEL);
    k.p(tr("取景器", "Viewfinder"), Box, [-69, 52, 44], [43, 23, 5], INK);
    k.p(tr("镜片", "Lens glass"), Box, [-69, 52, 48], [29, 15, 4], 0x5584b6);
    k.p(tr("快门", "Shutter"), Cylinder, [80, 72, 9], [32, 14, 32], AMBER);
    k.p(tr("转轮", "Dial"), Cylinder, [-56, 73, 6], [49, 15, 49], STEEL);
    for (z, d, h, c) in [
        (45, 117, 15, STEEL),
        (61, 105, 22, INK),
        (77, 109, 8, AMBER),
        (85, 105, 9, INK),
        (91, 98, 5, STEEL),
        (95, 85, 6, 0x0e152b),
        (98, 58, 4, 0x2c447a),
        (101, 48, 3, 0x101625),
    ] {
        k.face(tr("光圈", "Aperture"), Cylinder, z, d, h, c);
    }
    k.p(tr("反光", "Reflection"), Sphere, [-9, 14, 102], [10, 6, 2], BLUE);
    k.finish()
}
pub fn satellite() -> Model3d {
    let mut k = Kit::default();
    k.p(tr("中继舱", "Relay pod"), Cylinder, [0, 0, 0], [68, 127, 68], WHITE);
    for s in [-1, 1] {
        k.p(tr("接口", "Port"), Cylinder, [0, s * 61, 0], [74, 12, 74], STEEL);
        k.p(tr("太阳翼", "Solar array"), Box, [s * 98, 0, 0], [121, 69, 7], 0x394d99);
        for i in 0..7 {
            k.p(tr("纵梁", "Spar"), Box, [s * (39 + i * 20), 0, 5], [2, 71, 3], 0x8595b6);
        }
        for i in -2..3 {
            k.p(tr("横梁", "Crossbar"), Box, [s * 99, 17 * i, 5], [122, 2, 3], 0x929ab1);
        }
        k.p(tr("金箔", "Gold foil"), Cylinder, [0, 40 * s, 0], [70, 21, 70], AMBER);
    }
    k.p(tr("天线", "Antenna"), Sphere, [0, 78, 0], [112, 23, 112], 0x939db9);
    k.p(tr("信号端", "Transmitter"), Cylinder, [0, 98, 0], [4, 33, 4], WHITE);
    k.p(tr("指示灯", "Indicator"), Sphere, [0, 114, 0], [11; 3], BLUE);
    k.finish()
}

/// Swept-wing jammer and twin-hull command ship. All parts remain editable.
pub fn interceptor() -> Model3d {
    let mut k = Kit::default();
    let purple = 0x9b52ff;
    k.p(tr("推进舱", "Engine pod"), Sphere, [0, 0, -27], [109, 78, 169], INK);
    k.p(tr("偏转甲", "Deflector"), Sphere, [0, 7, 4], [96, 74, 141], purple);
    for side in [-1, 1] {
        k.add(tr("翼根", "Wing root"), Box, [57 * side, 0, -8], [89, 29, 67], STEEL, [0, -19 * side, 0]);
        k.add(
            tr("前掠翼", "Swept wing"),
            Box,
            [96 * side, 6, 33],
            [40, 23, 140],
            purple,
            [5, -18 * side, -13 * side],
        );
        k.add(
            tr("离子刃", "Ion blade"),
            Box,
            [82 * side, 6, 95],
            [14, 12, 87],
            BLUE,
            [5, -18 * side, -13 * side],
        );
        k.add(
            tr("侧翼端盖", "Wing cap"),
            Box,
            [104 * side, 10, 2],
            [29, 25, 95],
            INK,
            [5, -18 * side, -13 * side],
        );
        k.add(tr("垂直翼", "Fin"), Box, [53 * side, 29, -59], [12, 70, 51], purple, [-25, 0, -27 * side]);
        k.add(tr("引擎", "Engine"), Cylinder, [48 * side, 0, -64], [42, 88, 42], INK, [90, 0, 0]);
        k.add(tr("涡轮", "Turbine"), Cylinder, [48 * side, 0, -108], [33, 8, 33], BLUE, [90, 0, 0]);
        for i in 0..4 {
            k.p(tr("翼灯", "Wing light"), Box, [76 * side, 19, -9 + i * 12], [14, 3, 5], BLUE);
        }
    }
    k.face(tr("眼罩", "Visor"), Cylinder, 63, 61, 31, INK);
    k.face(tr("透镜", "Lens"), Cylinder, 81, 53, 9, BLUE);
    k.face(tr("感光阵列", "Sensor"), Cylinder, 87, 39, 6, 0x15163f);
    k.p(tr("核心", "Core"), Sphere, [0, 0, 91], [26, 26, 19], BLUE);
    k.finish()
}
pub fn dreadnought() -> Model3d {
    let mut k = Kit::default();
    let red = 0xf03625;
    let amber = 0xffbe39;
    k.p(tr("中枢", "Hub"), Box, [0, 0, -23], [197, 91, 99], INK);
    k.p(tr("核心护甲", "Core armor"), Sphere, [0, 0, 10], [149, 148, 127], STEEL);
    for (z, d, h, c) in [
        (51, 148, 20, INK),
        (65, 131, 10, red),
        (73, 115, 13, STEEL),
        (81, 102, 12, INK),
        (88, 87, 4, amber),
    ] {
        k.face(tr("磁约束环", "Magnetic ring"), Cylinder, z, d, h, c);
    }
    k.p(tr("赤曜恒星", "Crimson sun"), Sphere, [0, 0, 92], [77, 77, 48], 0xff7405);
    k.p(tr("星核", "Star core"), Sphere, [0, 0, 107], [58, 58, 32], amber);
    for i in 0..16 {
        let a = i as f32 * std::f32::consts::TAU / 16.;
        k.add(
            tr("环形阵列", "Ring array"),
            Box,
            [(a.sin() * 57.) as i32, (a.cos() * 57.) as i32, 82],
            [10, 8, 6],
            if i % 2 == 0 { amber } else { STEEL },
            [0, 0, -i * 360 / 16],
        );
    }
    for s in [-1, 1] {
        k.p(tr("舰体", "Hull"), Box, [92 * s, 0, -8], [61, 97, 184], 0x353747);
        for side in [-1, 1] {
            k.add(
                tr("侧舷装甲", "Side armor"),
                Box,
                [88 * s, 49 * side, -5],
                [61, 31, 160],
                red,
                [0, 0, 12 * s * side],
            );
            k.add(
                tr("舷窗", "Porthole"),
                Box,
                [104 * s, 29 * side, 79],
                [39, 10, 11],
                amber,
                [0, 0, 15 * s * side],
            );
            k.add(
                tr("冲角", "Ram"),
                Box,
                [94 * s, 43 * side, 84],
                [36, 26, 75],
                INK,
                [-12 * side, -10 * s, 0],
            );
            k.add(
                tr("主炮", "Main gun"),
                Cylinder,
                [84 * s, 15 * side, 99],
                [19, 66, 19],
                STEEL,
                [90, 0, 0],
            );
            k.add(tr("炮口", "Muzzle"), Cylinder, [84 * s, 15 * side, 133], [14, 3, 14], amber, [90, 0, 0]);
            k.add(
                tr("尾翼", "Tail fin"),
                Box,
                [104 * s, 64 * side, -77],
                [21, 53, 79],
                red,
                [20 * side, 0, -25 * s * side],
            );
            for j in 0..4 {
                k.p(
                    tr("冷却栅", "Cooling grille"),
                    Box,
                    [124 * s, 18 * side, -61 + j * 26],
                    [5, 22, 10],
                    if j % 2 == 0 { amber } else { INK },
                );
            }
        }
        k.add(tr("主引擎", "Main engine"), Cylinder, [95 * s, 0, -113], [68, 56, 68], INK, [90, 0, 0]);
        k.add(tr("喷口", "Nozzle"), Cylinder, [95 * s, 0, -143], [55, 6, 55], amber, [90, 0, 0]);
    }
    k.finish()
}
