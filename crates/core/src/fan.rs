pub const SIDE: usize = 4;
pub const DISTANCE: f32 = 2.2;
pub const STRIDE: f32 = FIRST * DISTANCE / (DISTANCE + BACK);
const TURN: f32 = 48.0;
const FIRST: f32 = 0.9;
const STEP: f32 = 0.3;
const BACK: f32 = 0.8;
const DEEPER: f32 = 0.15;
const SHADE: (f32, f32) = (0.14, 0.1);
const RAISED: (f32, f32) = (34.0, 0.25);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    pub slid: f32,
    pub lift: f32,
    pub held: bool,
}

pub fn pose(away: isize) -> Pose {
    let n = away.unsigned_abs().min(SIDE + 1);
    if n == 0 {
        return Pose { x: 0.0, z: 0.0, turn: 0.0, shade: 0.0, alpha: 1.0 };
    }
    let (side, more) = (away.signum() as f32, (n - 1) as f32);
    Pose { x: side * (FIRST + STEP * more), z: -(BACK + DEEPER * more), turn: -side * TURN, shade: SHADE.0 + SHADE.1 * more, alpha: (n <= SIDE) as u8 as f32 }
}

fn mix(a: Pose, b: Pose, on: f32) -> Pose {
    let mix = |a: f32, b: f32| a + (b - a) * on;
    Pose { x: mix(a.x, b.x), z: mix(a.z, b.z), turn: mix(a.turn, b.turn), shade: mix(a.shade, b.shade), alpha: mix(a.alpha, b.alpha) }
}

pub fn swung(away: isize, up: bool, s: Swing) -> Pose {
    let at = away as f32 - s.slid;
    let flat = mix(pose(at.floor() as isize), pose(at.floor() as isize + 1), at - at.floor());
    match up {
        true if s.held => mix(flat, raised(away), s.lift),
        true => raised(away),
        false => flat,
    }
}

pub fn pulled(from: f32, by: f32, n: usize) -> (usize, f32) {
    let to = (from - by).clamp(0.0, n.saturating_sub(1) as f32);
    (to.round() as usize, to - to.round())
}

pub fn raised(away: isize) -> Pose {
    if away == 0 {
        return pose(0);
    }
    let (p, side) = (pose(away), away.signum() as f32);
    let up = Pose { z: p.z + RAISED.1, turn: -side * RAISED.0, shade: 0.0, ..p };
    let (half, near) = outer(&up);
    Pose { x: side * (edge(away.unsigned_abs()).0 / near - half), ..up }
}

fn outer(p: &Pose) -> (f32, f32) {
    let (sin, cos) = p.turn.abs().to_radians().sin_cos();
    (cos / 2.0, DISTANCE / (DISTANCE - p.z - sin / 2.0))
}
pub fn edge(n: usize) -> (f32, f32) {
    let p = pose(n as isize);
    let (half, near) = outer(&p);
    ((p.x + half) * near, near)
}
