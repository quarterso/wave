//! Three numbers, and what is done with them.

pub type V = [f32; 3];
pub type D = [f64; 3];

pub fn d(v: V) -> D {
    v.map(f64::from)
}
pub fn f(v: D) -> V {
    v.map(|x| x as f32)
}
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> V {
    let l = len(a);
    if l > 0. { mul(a, 1. / l) } else { [0.; 3] }
}
pub fn mix(a: V, b: V, k: f32) -> V {
    add(a, mul(sub(b, a), k))
}
pub fn ddot(a: D, b: D) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn dsub(a: D, b: D) -> D {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dcross(a: D, b: D) -> D {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// Two directions at right angles to `n` and to each other.
pub fn across(n: V) -> (V, V) {
    let a = if n[0].abs() < 0.7 { [1., 0., 0.] } else { [0., 1., 0.] };
    let u = unit(cross(n, a));
    (u, cross(n, u))
}

/// The directions of a symmetric matrix, with how much lies along each, the least first.
pub fn axes(mut m: [[f64; 3]; 3]) -> [(f64, D); 3] {
    let mut v = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for _ in 0..24 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q].abs() < 1e-300 {
                continue;
            }
            let t = 0.5 * f64::atan2(2. * m[p][q], m[q][q] - m[p][p]);
            let (s, c) = t.sin_cos();
            for k in 0..3 {
                let (a, b) = (m[k][p], m[k][q]);
                (m[k][p], m[k][q]) = (c * a - s * b, s * a + c * b);
            }
            for k in 0..3 {
                let (a, b) = (m[p][k], m[q][k]);
                (m[p][k], m[q][k]) = (c * a - s * b, s * a + c * b);
                let (a, b) = (v[k][p], v[k][q]);
                (v[k][p], v[k][q]) = (c * a - s * b, s * a + c * b);
            }
        }
    }
    let mut out = [0, 1, 2].map(|i| (m[i][i], [v[0][i], v[1][i], v[2][i]]));
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
