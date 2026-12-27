//! 输入和目标原色都以 D65 为白点，无需色适应。透明度保持不变。
use pika_domain::ColorSpace;

type Matrix = [[f64; 3]; 3];
const SRGB_TO_XYZ: Matrix = [
    [
        0.41239079926595923,
        0.35758433938387785,
        0.18048078840183432,
    ],
    [0.21263900587151022, 0.7151686787677557, 0.07219231536073373],
    [
        0.019330818715591818,
        0.11919477979462594,
        0.9505321522496608,
    ],
];
const XYZ_TO_P3: Matrix = [
    [2.493496911941425, -0.9313836179191239, -0.4027107844507168],
    [-0.829488969561575, 1.762664060318347, 0.02362468584194359],
    [
        0.03584583024378447,
        -0.07617238926804183,
        0.9568845240076874,
    ],
];
const XYZ_TO_ADOBE: Matrix = [
    [2.041587903810747, -0.5650069742788597, -0.3447313507783297],
    [
        -0.9692436362808797,
        1.8759675015077202,
        0.041555057407175626,
    ],
    [
        0.013444280632031147,
        -0.11836239223101837,
        1.0151749943912054,
    ],
];

fn apply(m: Matrix, [r, g, b]: [f64; 3]) -> [f64; 3] {
    m.map(|[x, y, z]| x * r + y * g + z * b)
}

pub fn convert_srgb(rgb: [f64; 3], target: ColorSpace) -> [f64; 3] {
    let matrix = match target {
        ColorSpace::Srgb => return rgb,
        ColorSpace::DisplayP3 => XYZ_TO_P3,
        ColorSpace::AdobeRgb => XYZ_TO_ADOBE,
    };
    let linear = rgb.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let xyz = apply(SRGB_TO_XYZ, linear);
    apply(matrix, xyz).map(|v| {
        let x = v.clamp(0., 1.);
        if target == ColorSpace::AdobeRgb {
            x.powf(256. / 563.)
        } else if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * x.powf(1. / 2.4) - 0.055
        }
    })
}
