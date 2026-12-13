//! Procedural low-poly 3D. Every scene is built from boxes and prisms with flat-shaded faces,
//! lit per vertex by up to four point lights (torches), rendered into a small render target
//! and scaled up with nearest-neighbour filtering for a crisp pixel-art look.
//! No textures, no assets: tiny downloads and cheap on low-end GPUs.

use crate::data::Look;
use crate::game::{Scene, SceneKind};
use crate::rng::Rng;
use macroquad::prelude::*;

const VERT_CAP: usize = 12000;
const IDX_CAP: usize = 18000;

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;

varying mediump vec4 color;

uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 L0; uniform vec4 L1; uniform vec4 L2; uniform vec4 L3;
uniform vec4 C0; uniform vec4 C1; uniform vec4 C2; uniform vec4 C3;
uniform vec4 Ambient;
uniform vec4 Fog;
uniform vec4 Eye;
uniform vec4 Flash;

vec3 pl(vec4 L, vec4 C, vec3 p, vec3 n) {
    vec3 d = L.xyz - p;
    float dist = length(d);
    float lam = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.75 + 0.25;
    float att = clamp(1.0 - dist / L.w, 0.0, 1.0);
    return C.rgb * C.a * lam * att * att;
}

void main() {
    vec4 wp = Model * vec4(position, 1.0);
    gl_Position = Projection * wp;
    vec3 n = normalize((Model * vec4(normal.xyz, 0.0)).xyz);
    vec3 base = color0.rgb / 255.0;
    vec3 light = Ambient.rgb * (0.55 + 0.45 * max(n.y, 0.0))
        + pl(L0, C0, wp.xyz, n) + pl(L1, C1, wp.xyz, n) + pl(L2, C2, wp.xyz, n) + pl(L3, C3, wp.xyz, n);
    vec3 c = mix(base * light, base * 1.15, normal.w);
    c = mix(c, Flash.rgb, Flash.a);
    float f = clamp(length(wp.xyz - Eye.xyz) / Fog.a, 0.0, 1.0);
    color = vec4(mix(c, Fog.rgb, f * f), 1.0);
}
"#;

const FRAGMENT: &str = r#"#version 100
precision mediump float;
varying mediump vec4 color;
void main() {
    // 2x2 ordered dither + colour quantisation: the "pixel art" palette feel
    vec2 p = mod(floor(gl_FragCoord.xy), 2.0);
    float b = mod(p.x * 2.0 + p.y * 3.0, 4.0);
    float d = (b + 0.5) / 4.0 - 0.5;
    // quantise in a perceptual (sqrt) space so dark tones keep their detail
    vec3 s = sqrt(max(color.rgb, 0.0));
    s = floor(s * 9.0 + 0.5 + d * 0.6) / 9.0;
    gl_FragColor = vec4(s * s, 1.0);
}
"#;

// ------------------------------------------------------------------ mesh building

pub struct MeshBuilder {
    pub meshes: Vec<Mesh>,
    verts: Vec<Vertex>,
    inds: Vec<u16>,
    pub rng: Rng,
}

fn c8(c: Color) -> [u8; 4] {
    [(c.r.clamp(0.0, 1.0) * 255.0) as u8, (c.g.clamp(0.0, 1.0) * 255.0) as u8, (c.b.clamp(0.0, 1.0) * 255.0) as u8, 255]
}

pub fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}

fn shade(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, 1.0)
}

impl MeshBuilder {
    pub fn new(seed: u64) -> Self {
        MeshBuilder { meshes: vec![], verts: vec![], inds: vec![], rng: Rng::new(seed) }
    }

    fn flush(&mut self) {
        if !self.verts.is_empty() {
            self.meshes.push(Mesh { vertices: std::mem::take(&mut self.verts), indices: std::mem::take(&mut self.inds), texture: None });
        }
    }

    pub fn finish(mut self) -> Vec<Mesh> {
        self.flush();
        self.meshes
    }

    /// A flat-shaded quad (p0..p3 counter-clockwise).
    pub fn quad(&mut self, p: [Vec3; 4], col: Color, glow: f32) {
        if self.verts.len() + 4 > VERT_CAP || self.inds.len() + 6 > IDX_CAP {
            self.flush();
        }
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let base = self.verts.len() as u16;
        let c = c8(col);
        for v in p {
            self.verts.push(Vertex { position: v, uv: Vec2::ZERO, color: c, normal: vec4(n.x, n.y, n.z, glow) });
        }
        self.inds.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color, glow: f32) {
        if self.verts.len() + 3 > VERT_CAP || self.inds.len() + 3 > IDX_CAP {
            self.flush();
        }
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.verts.len() as u16;
        let cc = c8(col);
        for v in [a, b, c] {
            self.verts.push(Vertex { position: v, uv: Vec2::ZERO, color: cc, normal: vec4(n.x, n.y, n.z, glow) });
        }
        self.inds.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn vary(&mut self, c: Color, amt: f32) -> Color {
        let k = 1.0 + (self.rng.f32() - 0.5) * amt;
        shade(c, k)
    }

    /// Axis-aligned box from its centre and size, with optional corner jitter and colour variance.
    pub fn cube(&mut self, c: Vec3, s: Vec3, col: Color, jitter: f32, glow: f32) {
        let h = s * 0.5;
        let corner = |sx: f32, sy: f32, sz: f32, rng: &mut Rng| {
            let j = if jitter > 0.0 { vec3(rng.f32() - 0.5, rng.f32() - 0.5, rng.f32() - 0.5) * jitter } else { Vec3::ZERO };
            c + vec3(sx * h.x, sy * h.y, sz * h.z) + j
        };
        let mut r = Rng::new(self.rng.next_u64());
        let p = [
            corner(-1., -1., -1., &mut r),
            corner(1., -1., -1., &mut r),
            corner(1., 1., -1., &mut r),
            corner(-1., 1., -1., &mut r),
            corner(-1., -1., 1., &mut r),
            corner(1., -1., 1., &mut r),
            corner(1., 1., 1., &mut r),
            corner(-1., 1., 1., &mut r),
        ];
        let faces = [[4, 5, 6, 7], [1, 0, 3, 2], [0, 4, 7, 3], [5, 1, 2, 6], [7, 6, 2, 3], [0, 1, 5, 4]];
        for f in faces {
            let col = if glow > 0.0 { col } else { self.vary(col, 0.12) };
            self.quad([p[f[0]], p[f[1]], p[f[2]], p[f[3]]], col, glow);
        }
    }

    pub fn bx(&mut self, c: Vec3, s: Vec3, col: Color) {
        self.cube(c, s, col, 0.0, 0.0)
    }

    /// Frustum/prism/cone around the Y axis; `r1` 0 makes a cone.
    pub fn prism(&mut self, base: Vec3, r0: f32, r1: f32, h: f32, sides: usize, col: Color, glow: f32) {
        let top = base + vec3(0.0, h, 0.0);
        let rot = self.rng.f32() * 6.28;
        let pt = |i: usize, r: f32, y: Vec3| {
            let a = rot + i as f32 / sides as f32 * std::f32::consts::TAU;
            y + vec3(a.cos() * r, 0.0, a.sin() * r)
        };
        for i in 0..sides {
            let (a0, a1) = (pt(i, r0, base), pt(i + 1, r0, base));
            let (b0, b1) = (pt(i, r1, top), pt(i + 1, r1, top));
            let col = if glow > 0.0 { col } else { self.vary(col, 0.15) };
            if r1 <= 0.001 {
                self.tri(a1, a0, top, col, glow);
            } else {
                self.quad([a1, a0, b0, b1], col, glow);
                self.tri(top, b1, b0, shade(col, 1.05), glow);
            }
            if r0 > 0.001 {
                self.tri(base, a0, a1, shade(col, 0.7), glow);
            }
        }
    }

    pub fn cap(&mut self, base: Vec3, r: f32, h: f32, col: Color, glow: f32) {
        // mushroom cap: a wide low cone on a short rim
        self.prism(base, r, r * 0.95, h * 0.25, 7, col, glow);
        self.prism(base + vec3(0.0, h * 0.25, 0.0), r * 0.95, 0.0, h * 0.75, 7, col, glow);
    }
}

// ------------------------------------------------------------------ palettes

#[derive(Clone, Copy)]
pub struct Light {
    pub pos: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub power: f32,
    pub flicker: f32,
}

impl Light {
    fn new(pos: Vec3, radius: f32, color: Vec3, power: f32, flicker: f32) -> Self {
        Light { pos, radius, color, power, flicker }
    }
}

struct Pal {
    wall: Color,
    floor: Color,
    trim: Color,
    wood: Color,
    torch: Vec3,
    ambient: Vec3,
    fog: Vec3,
}

fn palette(biome: usize) -> Pal {
    match biome {
        0 => Pal {
            wall: rgb(0.46, 0.45, 0.55),
            floor: rgb(0.40, 0.37, 0.38),
            trim: rgb(0.34, 0.32, 0.40),
            wood: rgb(0.45, 0.30, 0.17),
            torch: vec3(1.0, 0.62, 0.28),
            ambient: vec3(0.24, 0.20, 0.27),
            fog: vec3(0.035, 0.028, 0.04),
        },
        1 => Pal {
            wall: rgb(0.36, 0.30, 0.38),
            floor: rgb(0.24, 0.26, 0.22),
            trim: rgb(0.30, 0.42, 0.30),
            wood: rgb(0.80, 0.75, 0.62),
            torch: vec3(0.30, 0.95, 0.85),
            ambient: vec3(0.15, 0.21, 0.24),
            fog: vec3(0.02, 0.045, 0.05),
        },
        3 => Pal {
            wall: rgb(0.44, 0.55, 0.68),
            floor: rgb(0.40, 0.48, 0.58),
            trim: rgb(0.62, 0.78, 0.92),
            wood: rgb(0.36, 0.30, 0.28),
            torch: vec3(0.62, 0.86, 1.0),
            ambient: vec3(0.15, 0.19, 0.26),
            fog: vec3(0.07, 0.09, 0.13),
        },
        4 => Pal {
            wall: rgb(0.24, 0.19, 0.19),
            floor: rgb(0.20, 0.15, 0.14),
            trim: rgb(0.38, 0.24, 0.17),
            wood: rgb(0.30, 0.20, 0.15),
            torch: vec3(1.0, 0.45, 0.12),
            ambient: vec3(0.30, 0.13, 0.09),
            fog: vec3(0.09, 0.025, 0.012),
        },
        5 => Pal {
            wall: rgb(0.50, 0.53, 0.38),
            floor: rgb(0.44, 0.41, 0.30),
            trim: rgb(0.30, 0.52, 0.34),
            wood: rgb(0.45, 0.32, 0.18),
            torch: vec3(1.0, 0.74, 0.32),
            ambient: vec3(0.20, 0.25, 0.18),
            fog: vec3(0.03, 0.05, 0.03),
        },
        _ => Pal {
            wall: rgb(0.34, 0.42, 0.42),
            floor: rgb(0.10, 0.22, 0.26),
            trim: rgb(0.28, 0.34, 0.33),
            wood: rgb(0.32, 0.28, 0.20),
            torch: vec3(0.55, 0.80, 1.0),
            ambient: vec3(0.18, 0.24, 0.28),
            fog: vec3(0.015, 0.035, 0.045),
        },
    }
}

/// Exposure settings: (ambient gain, ambient floor, fog tint from ambient, fog distance gain, light gain).
const BRIGHT: (f32, f32, f32, f32, f32) = (1.6, 0.07, 0.75, 1.35, 1.0);

pub struct SceneMesh {
    pub world: Vec<Mesh>,
    pub actor: Vec<Mesh>,
    pub actor_pos: Vec3,
    pub actor_scale: f32,
    pub lights: Vec<Light>,
    pub ambient: Vec3,
    pub fog: Vec3,
    pub fog_dist: f32,
    pub cam: Vec3,
    pub look: Vec3,
}

const W: f32 = 3.6; // half width of a room
const BACK: f32 = -13.0;
const FRONT: f32 = 5.0;

// ------------------------------------------------------------------ architecture

fn floor_tiles(mb: &mut MeshBuilder, col: Color, water: bool) {
    let mut z = FRONT;
    while z > BACK {
        let mut x = -W;
        while x < W {
            if water {
                mb.quad([vec3(x, 0.0, z), vec3(x + 1.2, 0.0, z), vec3(x + 1.2, 0.0, z - 1.2), vec3(x, 0.0, z - 1.2)], col, 0.12);
            } else {
                let h = mb.rng.f32() * 0.05;
                let c = mb.vary(col, 0.25);
                mb.cube(vec3(x + 0.6, -0.1 + h, z - 0.6), vec3(1.16, 0.2, 1.16), c, 0.04, 0.0);
            }
            x += 1.2;
        }
        z -= 1.2;
    }
}

fn brick_wall(mb: &mut MeshBuilder, x: f32, z0: f32, z1: f32, height: f32, col: Color) {
    let rows = (height / 0.5) as i32;
    for r in 0..rows {
        let y = r as f32 * 0.5 + 0.25;
        let off = if r % 2 == 0 { 0.0 } else { 0.5 };
        let mut z = z0 - off;
        while z > z1 {
            let len = (0.9 + mb.rng.f32() * 0.25).min(z - z1);
            if len > 0.15 {
                let inset = mb.rng.f32() * 0.08;
                let c = mb.vary(col, 0.3);
                mb.cube(vec3(x + x.signum() * (0.2 + inset), y, z - len * 0.5), vec3(0.4, 0.46, len - 0.06), c, 0.05, 0.0);
            }
            z -= len;
        }
    }
}

fn back_wall(mb: &mut MeshBuilder, col: Color, openings: &[(f32, f32, f32)]) {
    // openings: (centre x, half width, height); the rest is solid bricks
    for r in 0..8 {
        let y = r as f32 * 0.5 + 0.25;
        let mut x = -W - 0.4 + if r % 2 == 0 { 0.0 } else { 0.45 };
        while x < W + 0.4 {
            let len = 0.9;
            let cx = x + len * 0.5;
            let blocked = openings.iter().any(|(ox, hw, oh)| (cx - ox).abs() < hw + len * 0.4 && y < *oh);
            if !blocked {
                let c = mb.vary(col, 0.3);
                mb.cube(vec3(cx, y, BACK - 0.2), vec3(len - 0.06, 0.46, 0.4), c, 0.05, 0.0);
            }
            x += len;
        }
    }
    for (ox, hw, oh) in openings {
        // arch stones over each opening
        let steps = 7;
        for i in 0..=steps {
            let a = i as f32 / steps as f32 * std::f32::consts::PI;
            let p = vec3(ox + a.cos() * (hw + 0.15), oh - 0.6 + a.sin() * 0.7, BACK + 0.05);
            mb.cube(p, vec3(0.4, 0.35, 0.5), shade(col, 1.1), 0.03, 0.0);
        }
    }
}

fn pillar(mb: &mut MeshBuilder, x: f32, z: f32, h: f32, col: Color) {
    mb.cube(vec3(x, 0.15, z), vec3(0.9, 0.3, 0.9), shade(col, 0.9), 0.02, 0.0);
    let mut y = 0.3;
    while y < h - 0.3 {
        let c = mb.vary(col, 0.2);
        mb.cube(vec3(x, y + 0.3, z), vec3(0.65, 0.58, 0.65), c, 0.03, 0.0);
        y += 0.6;
    }
    mb.cube(vec3(x, h, z), vec3(0.95, 0.3, 0.95), shade(col, 1.1), 0.02, 0.0);
}

fn torch(mb: &mut MeshBuilder, pos: Vec3, wood: Color, flame: Vec3) {
    mb.bx(pos, vec3(0.1, 0.45, 0.1), wood);
    mb.bx(pos + vec3(0.0, 0.25, 0.0), vec3(0.18, 0.1, 0.18), rgb(0.2, 0.18, 0.16));
    mb.prism(pos + vec3(0.0, 0.3, 0.0), 0.12, 0.0, 0.35, 5, rgb(flame.x, flame.y, flame.z), 1.0);
    mb.prism(pos + vec3(0.0, 0.3, 0.0), 0.06, 0.0, 0.45, 4, rgb(1.0, 0.95, 0.7), 1.0);
}

fn candle(mb: &mut MeshBuilder, pos: Vec3, h: f32) {
    mb.bx(pos + vec3(0.0, h * 0.5, 0.0), vec3(0.09, h, 0.09), rgb(0.92, 0.88, 0.75));
    mb.prism(pos + vec3(0.0, h, 0.0), 0.04, 0.0, 0.12, 4, rgb(1.0, 0.75, 0.35), 1.0);
}

fn barrel(mb: &mut MeshBuilder, pos: Vec3, wood: Color) {
    mb.prism(pos, 0.32, 0.36, 0.4, 8, wood, 0.0);
    mb.prism(pos + vec3(0.0, 0.4, 0.0), 0.36, 0.32, 0.4, 8, wood, 0.0);
    mb.prism(pos + vec3(0.0, 0.38, 0.0), 0.37, 0.37, 0.05, 8, rgb(0.25, 0.24, 0.24), 0.0);
}

fn crate_(mb: &mut MeshBuilder, pos: Vec3, s: f32, wood: Color) {
    mb.cube(pos + vec3(0.0, s * 0.5, 0.0), Vec3::splat(s), wood, 0.03, 0.0);
    mb.bx(pos + vec3(0.0, s * 0.5, 0.0), vec3(s * 1.02, s * 0.15, s * 1.02), shade(wood, 0.7));
}

fn skull(mb: &mut MeshBuilder, pos: Vec3) {
    let bone = rgb(0.85, 0.82, 0.70);
    mb.cube(pos + vec3(0.0, 0.1, 0.0), vec3(0.2, 0.18, 0.22), bone, 0.02, 0.0);
    mb.bx(pos + vec3(0.0, 0.03, 0.05), vec3(0.14, 0.06, 0.12), bone);
    mb.bx(pos + vec3(-0.05, 0.11, 0.11), vec3(0.05, 0.05, 0.02), rgb(0.05, 0.05, 0.05));
    mb.bx(pos + vec3(0.05, 0.11, 0.11), vec3(0.05, 0.05, 0.02), rgb(0.05, 0.05, 0.05));
}

fn bones(mb: &mut MeshBuilder, pos: Vec3) {
    let bone = rgb(0.82, 0.78, 0.66);
    skull(mb, pos);
    mb.bx(pos + vec3(0.3, 0.03, 0.1), vec3(0.45, 0.06, 0.06), bone);
    mb.bx(pos + vec3(-0.2, 0.03, 0.25), vec3(0.06, 0.06, 0.4), bone);
}

fn sword(mb: &mut MeshBuilder, pos: Vec3, blade: Color, glow: f32) {
    mb.bx(pos + vec3(0.0, 0.55, 0.0), vec3(0.08, 0.9, 0.03), blade);
    if glow > 0.0 {
        mb.cube(pos + vec3(0.0, 0.55, 0.0), vec3(0.04, 0.85, 0.035), blade, 0.0, glow);
    }
    mb.bx(pos + vec3(0.0, 0.08, 0.0), vec3(0.34, 0.06, 0.06), rgb(0.55, 0.45, 0.2));
    mb.bx(pos + vec3(0.0, -0.1, 0.0), vec3(0.05, 0.3, 0.05), rgb(0.3, 0.2, 0.12));
}

/// The common room shell for each biome. Returns light anchor points along the walls.
fn room_shell(mb: &mut MeshBuilder, biome: usize, p: &Pal, openings: &[(f32, f32, f32)]) -> Vec<Vec3> {
    let mut anchors = vec![];
    match biome {
        0 => {
            floor_tiles(mb, p.floor, false);
            brick_wall(mb, -W, FRONT, BACK, 4.0, p.wall);
            brick_wall(mb, W, FRONT, BACK, 4.0, p.wall);
            back_wall(mb, p.wall, openings);
            for z in [1.0f32, -4.0, -9.0] {
                pillar(mb, -W + 0.5, z, 3.6, p.trim);
                pillar(mb, W - 0.5, z, 3.6, p.trim);
                // ceiling beam
                mb.cube(vec3(0.0, 4.0, z), vec3(2.0 * W, 0.35, 0.4), p.wood, 0.03, 0.0);
            }
            for z in [-1.5f32, -6.5] {
                torch(mb, vec3(-W + 0.45, 2.0, z), p.wood, p.torch);
                torch(mb, vec3(W - 0.45, 2.0, z), p.wood, p.torch);
                anchors.push(vec3(-W + 0.9, 2.5, z));
                anchors.push(vec3(W - 0.9, 2.5, z));
            }
        }
        1 => {
            // uneven cave floor with moss
            let mut z = FRONT;
            while z > BACK {
                let mut x = -W;
                while x < W {
                    let moss = mb.rng.chance(0.3);
                    let c = if moss { mb.vary(p.trim, 0.3) } else { mb.vary(p.floor, 0.3) };
                    let h = mb.rng.f32() * 0.15;
                    mb.cube(vec3(x + 0.7, -0.15 + h, z - 0.7), vec3(1.4, 0.3, 1.4), c, 0.25, 0.0);
                    x += 1.4;
                }
                z -= 1.4;
            }
            // rough rock walls and stalactites
            for side in [-1.0f32, 1.0] {
                let mut z = FRONT;
                while z > BACK - 1.0 {
                    let s = 1.0 + mb.rng.f32() * 1.2;
                    let y = mb.rng.f32() * 3.0;
                    let c = mb.vary(p.wall, 0.35);
                    let xo = mb.rng.f32() * 0.4;
                    mb.cube(vec3(side * (W + 0.2 + xo), y + s * 0.5, z), Vec3::splat(s), c, 0.5, 0.0);
                    z -= s * 0.6;
                }
            }
            for _ in 0..14 {
                let x = (mb.rng.f32() - 0.5) * 2.0 * W;
                let z = BACK + mb.rng.f32() * (FRONT - BACK);
                let len = 0.6 + mb.rng.f32() * 1.4;
                let c = mb.vary(p.wall, 0.2);
                mb.prism(vec3(x, 4.6, z), 0.3, 0.0, -len, 5, c, 0.0);
            }
            back_wall(mb, p.wall, openings);
            // glowing fungus clusters as light sources
            for (x, z) in [(-W + 0.6, -1.5f32), (W - 0.7, -4.0), (-W + 0.8, -7.5), (W - 0.6, -10.0)] {
                for k in 0..3 {
                    let o = vec3(k as f32 * 0.25 - 0.25, 0.0, (k % 2) as f32 * 0.3);
                    let h = 0.25 + mb.rng.f32() * 0.4;
                    mb.prism(vec3(x, 0.0, z) + o, 0.05, 0.05, h, 4, rgb(0.8, 0.85, 0.75), 0.0);
                    mb.cap(vec3(x, h, z) + o, 0.18, 0.18, rgb(p.torch.x, p.torch.y, p.torch.z), 0.9);
                }
                anchors.push(vec3(x + x.signum() * -0.4, 1.0, z));
            }
        }
        3 => {
            // the Rimefrost: ice-block halls, icicles and glowing crystal clusters
            floor_tiles(mb, p.floor, false);
            brick_wall(mb, -W, FRONT, BACK, 4.2, p.wall);
            brick_wall(mb, W, FRONT, BACK, 4.2, p.wall);
            back_wall(mb, p.wall, openings);
            for _ in 0..18 {
                let x = (mb.rng.f32() - 0.5) * 2.0 * W;
                let z = BACK + mb.rng.f32() * (FRONT - BACK);
                let len = 0.4 + mb.rng.f32() * 1.2;
                mb.prism(vec3(x, 4.4, z), 0.16, 0.0, -len, 4, p.trim, 0.25);
            }
            // snow drifts along the walls
            for side in [-1.0f32, 1.0] {
                let mut z = FRONT;
                while z > BACK {
                    let s = 0.6 + mb.rng.f32() * 0.5;
                    mb.cube(vec3(side * (W - 0.5), 0.1, z), vec3(1.0, s * 0.4, 1.3), rgb(0.70, 0.76, 0.84), 0.15, 0.0);
                    z -= 1.2;
                }
            }
            for (x, z) in [(-W + 0.7, -1.5f32), (W - 0.7, -4.0), (-W + 0.8, -7.5), (W - 0.7, -10.0)] {
                for k in 0..4 {
                    let o = vec3((k as f32 - 1.5) * 0.18, 0.0, (k % 2) as f32 * 0.2);
                    let h = 0.5 + mb.rng.f32() * 0.7;
                    mb.prism(vec3(x, 0.0, z) + o, 0.12, 0.0, h, 4, rgb(p.torch.x, p.torch.y, p.torch.z), 0.85);
                }
                anchors.push(vec3(x + x.signum() * -0.4, 1.2, z));
            }
        }
        4 => {
            // the Molten Forge: black rock, glowing lava channels and falls
            let mut z = FRONT;
            while z > BACK {
                let mut x = -W;
                while x < W {
                    let edge = x < -W + 1.0 || x > W - 2.2;
                    if edge {
                        mb.quad([vec3(x, 0.02, z), vec3(x + 1.2, 0.02, z), vec3(x + 1.2, 0.02, z - 1.2), vec3(x, 0.02, z - 1.2)], rgb(1.0, 0.42, 0.08), 0.95);
                    } else {
                        let c = mb.vary(p.floor, 0.3);
                        let h = mb.rng.f32() * 0.12;
                        mb.cube(vec3(x + 0.6, -0.1 + h, z - 0.6), vec3(1.16, 0.2, 1.16), c, 0.15, 0.0);
                        if mb.rng.chance(0.18) {
                            mb.bx(vec3(x + 0.6, 0.01 + h, z - 0.6), vec3(0.9, 0.02, 0.06), rgb(1.0, 0.5, 0.1));
                        }
                    }
                    x += 1.2;
                }
                z -= 1.2;
            }
            for side in [-1.0f32, 1.0] {
                let mut z = FRONT;
                while z > BACK - 1.0 {
                    let s = 1.0 + mb.rng.f32() * 1.3;
                    let y = mb.rng.f32() * 3.2;
                    let c = mb.vary(p.wall, 0.35);
                    let xo = mb.rng.f32() * 0.4;
                    mb.cube(vec3(side * (W + 0.3 + xo), y + s * 0.5, z), Vec3::splat(s), c, 0.5, 0.0);
                    z -= s * 0.6;
                }
            }
            back_wall(mb, p.wall, openings);
            // lava falls pouring down the walls
            for (x, z) in [(-W + 0.4, -2.0f32), (W - 0.4, -5.5), (-W + 0.4, -9.0)] {
                mb.bx(vec3(x, 2.2, z), vec3(0.25, 4.4, 0.7), rgb(1.0, 0.55, 0.12));
                mb.cube(vec3(x, 2.2, z), vec3(0.2, 4.4, 0.6), rgb(1.0, 0.7, 0.2), 0.0, 1.0);
                anchors.push(vec3(x + x.signum() * -0.8, 1.0, z));
            }
            anchors.push(vec3(W - 1.6, 0.6, -10.0));
            // obsidian spikes
            for _ in 0..8 {
                let x = (mb.rng.f32() - 0.5) * 2.0 * (W - 1.0);
                let z = BACK + 1.0 + mb.rng.f32() * 6.0;
                let h = 0.5 + mb.rng.f32() * 0.8;
                mb.prism(vec3(x, 0.0, z), 0.18, 0.0, h, 4, rgb(0.10, 0.08, 0.12), 0.0);
            }
        }
        5 => {
            // the Sunken Temple: carved stone, stepped pillars, vines and braziers
            floor_tiles(mb, p.floor, false);
            brick_wall(mb, -W, FRONT, BACK, 4.5, p.wall);
            brick_wall(mb, W, FRONT, BACK, 4.5, p.wall);
            back_wall(mb, p.wall, openings);
            for z in [1.0f32, -4.0, -9.0] {
                for side in [-1.0f32, 1.0] {
                    let x = side * (W - 0.55);
                    for k in 0..4 {
                        let w = 1.0 - k as f32 * 0.12;
                        mb.cube(vec3(x, 0.45 + k as f32 * 0.9, z), vec3(w, 0.86, w), if k % 2 == 0 { p.wall } else { p.trim }, 0.03, 0.0);
                    }
                    // serpent head carving on top
                    mb.cube(vec3(x - side * 0.2, 3.85, z + 0.25), vec3(0.5, 0.35, 0.7), p.trim, 0.03, 0.0);
                    mb.cube(vec3(x - side * 0.3, 3.95, z + 0.55), vec3(0.08, 0.08, 0.05), rgb(1.0, 0.85, 0.3), 0.0, 0.8);
                }
                mb.cube(vec3(0.0, 4.3, z), vec3(2.0 * W, 0.4, 0.5), p.wall, 0.03, 0.0);
            }
            // hanging vines
            for _ in 0..16 {
                let side = if mb.rng.chance(0.5) { -1.0 } else { 1.0 };
                let x = side * (W - 0.15 - mb.rng.f32() * 0.4);
                let z = BACK + mb.rng.f32() * (FRONT - BACK);
                let len = 0.8 + mb.rng.f32() * 2.0;
                let c = mb.vary(rgb(0.25, 0.48, 0.20), 0.3);
                mb.bx(vec3(x, 4.4 - len * 0.5, z), vec3(0.06, len, 0.06), c);
                mb.cube(vec3(x, 4.4 - len, z), vec3(0.18, 0.12, 0.18), c, 0.05, 0.0);
            }
            for z in [-1.5f32, -6.5] {
                for side in [-1.0f32, 1.0] {
                    let pos = vec3(side * (W - 1.3), 0.0, z);
                    mb.prism(pos, 0.12, 0.12, 0.9, 5, p.wall, 0.0);
                    mb.prism(pos + vec3(0.0, 0.9, 0.0), 0.15, 0.32, 0.2, 6, rgb(0.55, 0.40, 0.18), 0.0);
                    mb.prism(pos + vec3(0.0, 1.05, 0.0), 0.2, 0.0, 0.45, 5, rgb(p.torch.x, p.torch.y, p.torch.z), 1.0);
                    anchors.push(pos + vec3(0.0, 1.6, 0.3));
                }
            }
        }
        _ => {
            floor_tiles(mb, p.floor, true);
            // stepping stones through the water
            let mut z = 3.0;
            while z > BACK + 1.0 {
                let x = (mb.rng.f32() - 0.5) * 1.2;
                mb.cube(vec3(x, 0.05, z), vec3(0.9, 0.2, 0.9), p.trim, 0.1, 0.0);
                z -= 1.3;
            }
            brick_wall(mb, -W, FRONT, BACK, 4.5, p.wall);
            brick_wall(mb, W, FRONT, BACK, 4.5, p.wall);
            back_wall(mb, p.wall, openings);
            // arches across the hall
            for z in [0.5f32, -4.5, -9.5] {
                pillar(mb, -W + 0.5, z, 3.0, p.trim);
                pillar(mb, W - 0.5, z, 3.0, p.trim);
                let steps = 9;
                for i in 0..=steps {
                    let a = i as f32 / steps as f32 * std::f32::consts::PI;
                    let pos = vec3(a.cos() * (W - 0.5), 3.1 + a.sin() * 1.3, z);
                    mb.cube(pos, vec3(0.6, 0.45, 0.6), shade(p.trim, 1.05), 0.03, 0.0);
                }
            }
            for z in [-2.0f32, -7.0] {
                torch(mb, vec3(-W + 0.45, 2.0, z), p.wood, p.torch);
                torch(mb, vec3(W - 0.45, 2.0, z), p.wood, p.torch);
                anchors.push(vec3(-W + 0.9, 2.5, z));
                anchors.push(vec3(W - 0.9, 2.5, z));
            }
        }
    }
    // a little clutter along the walls
    for _ in 0..5 {
        let side = if mb.rng.chance(0.5) { -1.0 } else { 1.0 };
        let z = BACK + 2.0 + mb.rng.f32() * 12.0;
        let pos = vec3(side * (W - 1.0 - mb.rng.f32() * 0.4), 0.0, z);
        match mb.rng.range(0, 3) {
            0 => barrel(mb, pos, p.wood),
            1 => {
                let s = 0.5 + mb.rng.f32() * 0.3;
                crate_(mb, pos, s, p.wood)
            }
            2 => bones(mb, pos),
            _ => {
                for k in 0..3 {
                    candle(mb, pos + vec3(k as f32 * 0.15, 0.0, (k % 2) as f32 * 0.12), 0.15 + k as f32 * 0.08);
                }
            }
        }
    }
    anchors
}

// ------------------------------------------------------------------ figures

fn humanoid(mb: &mut MeshBuilder, at: Vec3, s: f32, body: Color, skin: Color, hunch: f32) {
    let o = |x: f32, y: f32, z: f32| at + vec3(x, y, z) * s;
    mb.cube(o(-0.15, 0.4, 0.0), vec3(0.2, 0.8, 0.22) * s, shade(body, 0.8), 0.02, 0.0);
    mb.cube(o(0.15, 0.4, 0.0), vec3(0.2, 0.8, 0.22) * s, shade(body, 0.8), 0.02, 0.0);
    mb.cube(o(0.0, 1.1, hunch * 0.2), vec3(0.55, 0.7, 0.32) * s, body, 0.04, 0.0);
    mb.cube(o(-0.38, 1.0, 0.05 + hunch * 0.2), vec3(0.16, 0.7, 0.18) * s, body, 0.03, 0.0);
    mb.cube(o(0.38, 1.0, 0.05 + hunch * 0.2), vec3(0.16, 0.7, 0.18) * s, body, 0.03, 0.0);
    mb.cube(o(0.0, 1.62 - hunch * 0.15, 0.05 + hunch * 0.35), vec3(0.3, 0.32, 0.3) * s, skin, 0.03, 0.0);
}

fn eyes(mb: &mut MeshBuilder, at: Vec3, sep: f32, col: Color) {
    mb.cube(at + vec3(-sep, 0.0, 0.0), vec3(0.06, 0.05, 0.03), col, 0.0, 1.0);
    mb.cube(at + vec3(sep, 0.0, 0.0), vec3(0.06, 0.05, 0.03), col, 0.0, 1.0);
}

/// Build an enemy at the origin facing +Z (towards the camera). Returns a light for glowing bits.
fn figure(mb: &mut MeshBuilder, look: Look, big: bool) -> Option<(Vec3, Vec3)> {
    let s = if big { 1.6 } else { 1.0 };
    let o = Vec3::ZERO;
    match look {
        Look::Beast => {
            let fur = rgb(0.78, 0.72, 0.66);
            mb.cube(vec3(0.0, 0.45, 0.0), vec3(0.6, 0.5, 1.2), fur, 0.08, 0.0);
            mb.cube(vec3(0.0, 0.55, 0.75), vec3(0.42, 0.38, 0.5), fur, 0.06, 0.0);
            mb.prism(vec3(0.0, 0.5, 0.95), 0.15, 0.0, 0.35, 4, rgb(0.9, 0.85, 0.8), 0.0);
            for (x, z) in [(-0.25, 0.4), (0.25, 0.4), (-0.25, -0.4), (0.25, -0.4)] {
                mb.bx(vec3(x, 0.15, z), vec3(0.14, 0.3, 0.14), shade(fur, 0.8));
            }
            mb.bx(vec3(0.0, 0.5, -0.9), vec3(0.08, 0.08, 0.8), rgb(0.8, 0.6, 0.6));
            eyes(mb, vec3(0.0, 0.65, 1.01), 0.12, rgb(1.0, 0.15, 0.1));
            None
        }
        Look::Skeleton => {
            let bone = rgb(0.86, 0.83, 0.72);
            humanoid(mb, o, s, rgb(0.35, 0.33, 0.32), bone, 0.0);
            for k in 0..3 {
                mb.bx(vec3(0.0, 1.0 + k as f32 * 0.15, 0.18), vec3(0.5, 0.05, 0.03), bone);
            }
            mb.cube(vec3(-0.55, 1.0, 0.25), vec3(0.08, 0.7, 0.6), rgb(0.4, 0.28, 0.16), 0.05, 0.0);
            mb.bx(vec3(0.5, 1.3, 0.2), vec3(0.06, 1.0, 0.06), rgb(0.35, 0.25, 0.15));
            mb.bx(vec3(0.5, 1.75, 0.32), vec3(0.06, 0.3, 0.25), rgb(0.55, 0.55, 0.6));
            eyes(mb, vec3(0.0, 1.66, 0.21), 0.07, rgb(0.4, 0.8, 1.0));
            None
        }
        Look::Fungal => {
            let skin = rgb(0.58, 0.62, 0.55);
            humanoid(mb, o, s, rgb(0.32, 0.30, 0.28), skin, 1.0);
            let glow = rgb(0.35, 0.95, 0.85);
            mb.cap(vec3(0.0, 1.62 * s, 0.4 * s), 0.3 * s, 0.25 * s, glow, 0.8);
            mb.cap(vec3(-0.3 * s, 1.4 * s, 0.2 * s), 0.16 * s, 0.14 * s, glow, 0.8);
            mb.cap(vec3(0.32 * s, 1.45 * s, 0.15 * s), 0.2 * s, 0.16 * s, glow, 0.8);
            for k in 0..5 {
                let x = (k as f32 - 2.0) * 0.12;
                mb.bx(vec3(x, 0.9 + (k % 2) as f32 * 0.3, 0.22), vec3(0.03, 0.5, 0.03), rgb(0.9, 0.92, 0.88));
            }
            Some((vec3(0.0, 1.8 * s, 0.6), vec3(0.3, 0.95, 0.85)))
        }
        Look::Wraith => {
            let robe = rgb(0.22, 0.22, 0.28);
            mb.prism(vec3(0.0, 0.3, 0.0), 0.55, 0.22, 1.5, 7, robe, 0.0);
            mb.cube(vec3(0.0, 1.95, 0.05), vec3(0.42, 0.45, 0.42), shade(robe, 0.8), 0.04, 0.0);
            mb.bx(vec3(0.0, 1.92, 0.22), vec3(0.28, 0.3, 0.05), rgb(0.01, 0.01, 0.02));
            eyes(mb, vec3(0.0, 1.95, 0.26), 0.07, rgb(1.0, 0.9, 0.5));
            mb.bx(vec3(0.45, 1.6, 0.3), vec3(0.03, 0.5, 0.03), rgb(0.3, 0.3, 0.3));
            mb.cube(vec3(0.45, 1.25, 0.3), vec3(0.22, 0.28, 0.22), rgb(1.0, 0.85, 0.4), 0.0, 1.0);
            Some((vec3(0.45, 1.25, 0.7), vec3(1.0, 0.8, 0.4)))
        }
        Look::Golem => {
            let stone = rgb(0.5, 0.48, 0.52);
            humanoid(mb, o, 1.7, stone, shade(stone, 1.1), 0.2);
            mb.cube(vec3(-0.8, 1.4, 0.2), vec3(0.6, 0.6, 0.6), stone, 0.1, 0.0);
            mb.cube(vec3(0.8, 1.4, 0.2), vec3(0.6, 0.6, 0.6), stone, 0.1, 0.0);
            mb.cube(vec3(0.0, 1.95, 0.35), vec3(0.3, 0.3, 0.1), rgb(1.0, 0.5, 0.15), 0.0, 1.0);
            eyes(mb, vec3(0.0, 2.75, 0.32), 0.1, rgb(1.0, 0.6, 0.2));
            Some((vec3(0.0, 2.0, 1.0), vec3(1.0, 0.5, 0.2)))
        }
        Look::Mushroom => {
            let k = if big { 2.2 } else { 1.0 };
            mb.prism(vec3(0.0, 0.0, 0.0), 0.35 * k, 0.28 * k, 1.3 * k, 7, rgb(0.85, 0.82, 0.72), 0.0);
            mb.cap(vec3(0.0, 1.25 * k, 0.0), 0.95 * k, 0.8 * k, rgb(0.35, 0.85, 0.80), 0.6);
            for i in 0..6 {
                let a = i as f32 * 1.05;
                mb.cube(vec3(a.cos() * 0.6 * k, 1.5 * k, a.sin() * 0.6 * k), Vec3::splat(0.12 * k), rgb(0.95, 0.95, 0.85), 0.0, 0.8);
            }
            eyes(mb, vec3(0.0, 0.9 * k, 0.3 * k), 0.1 * k, rgb(0.9, 1.0, 0.6));
            Some((vec3(0.0, 1.4 * k, 1.0), vec3(0.3, 0.95, 0.8)))
        }
        Look::Drowned | Look::King => {
            let skin = rgb(0.45, 0.58, 0.55);
            humanoid(mb, o, if big { 1.5 } else { 1.1 }, rgb(0.20, 0.30, 0.32), skin, 0.3);
            let h = if big { 1.5 } else { 1.1 };
            if look == Look::King {
                for i in 0..5 {
                    let x = (i as f32 - 2.0) * 0.1;
                    mb.prism(vec3(x, 1.8 * h, 0.12), 0.05, 0.0, 0.2, 4, rgb(0.9, 0.75, 0.3), 0.3);
                }
                mb.bx(vec3(0.6 * h, 1.4 * h, 0.2), vec3(0.06, 2.0 * h, 0.06), rgb(0.35, 0.55, 0.45));
                for i in 0..3 {
                    mb.prism(vec3(0.6 * h + (i as f32 - 1.0) * 0.12, 2.4 * h, 0.2), 0.04, 0.0, 0.35, 4, rgb(0.35, 0.55, 0.45), 0.0);
                }
            } else {
                mb.bx(vec3(0.5, 1.2, 0.3), vec3(0.08, 2.2, 0.08), rgb(0.35, 0.28, 0.2));
                mb.bx(vec3(0.5, 0.2, 0.3), vec3(0.3, 0.5, 0.05), rgb(0.35, 0.28, 0.2));
            }
            eyes(mb, vec3(0.0, 1.66 * h, 0.17 * h), 0.07 * h, rgb(0.6, 1.0, 0.8));
            None
        }
        Look::Wolf => {
            let fur = rgb(0.90, 0.93, 0.98);
            let dark = rgb(0.62, 0.70, 0.82);
            mb.cube(vec3(0.0, 0.6, 0.0), vec3(0.7, 0.62, 1.4), fur, 0.08, 0.0);
            mb.cube(vec3(0.0, 0.85, 0.55), vec3(0.8, 0.55, 0.5), fur, 0.1, 0.0); // ruff
            mb.cube(vec3(0.0, 0.85, 0.95), vec3(0.42, 0.38, 0.45), fur, 0.04, 0.0);
            mb.cube(vec3(0.0, 0.74, 1.25), vec3(0.24, 0.2, 0.3), dark, 0.02, 0.0);
            mb.bx(vec3(0.0, 0.8, 1.41), vec3(0.08, 0.06, 0.03), rgb(0.1, 0.1, 0.12));
            for x in [-0.14f32, 0.14] {
                mb.prism(vec3(x, 1.02, 0.9), 0.08, 0.0, 0.22, 4, dark, 0.0);
            }
            for (x, z) in [(-0.25, 0.5), (0.25, 0.5), (-0.25, -0.5), (0.25, -0.5)] {
                mb.bx(vec3(x, 0.2, z), vec3(0.16, 0.4, 0.16), dark);
            }
            mb.cube(vec3(0.0, 0.75, -0.95), vec3(0.18, 0.18, 0.6), fur, 0.06, 0.0);
            eyes(mb, vec3(0.0, 0.92, 1.18), 0.11, rgb(0.4, 0.8, 1.0));
            Some((vec3(0.0, 0.9, 1.6), vec3(0.4, 0.75, 1.0)))
        }
        Look::Thane => {
            let ice = rgb(0.60, 0.72, 0.84);
            humanoid(mb, o, 1.2, ice, rgb(0.75, 0.85, 0.95), 0.05);
            mb.cube(vec3(0.0, 1.98, 0.05), vec3(0.44, 0.42, 0.44), shade(ice, 0.8), 0.03, 0.0);
            for x in [-0.28f32, 0.28] {
                mb.prism(vec3(x, 2.1, 0.05), 0.07, 0.0, 0.35, 4, rgb(0.92, 0.95, 1.0), 0.0);
            }
            mb.cube(vec3(0.0, 1.3, 0.0), vec3(0.85, 0.2, 0.45), rgb(0.92, 0.95, 1.0), 0.1, 0.0); // frosted mantle
            mb.bx(vec3(0.6, 1.35, 0.3), vec3(0.12, 1.8, 0.05), rgb(0.80, 0.92, 1.0));
            mb.cube(vec3(0.6, 1.35, 0.3), vec3(0.06, 1.7, 0.06), rgb(0.6, 0.9, 1.0), 0.0, 0.6);
            mb.bx(vec3(0.6, 0.42, 0.3), vec3(0.4, 0.08, 0.1), rgb(0.5, 0.5, 0.55));
            eyes(mb, vec3(0.0, 1.98, 0.28), 0.08, rgb(0.5, 0.9, 1.0));
            Some((vec3(0.6, 1.4, 0.8), vec3(0.5, 0.85, 1.0)))
        }
        Look::Queen => {
            let k = if big { 1.5 } else { 1.1 };
            let robe = rgb(0.70, 0.82, 0.95);
            mb.prism(vec3(0.0, 0.0, 0.0), 0.7 * k, 0.28 * k, 1.5 * k, 8, robe, 0.0);
            mb.cube(vec3(0.0, 1.65 * k, 0.0), vec3(0.55, 0.45, 0.35) * k, shade(robe, 1.1), 0.02, 0.0);
            mb.cube(vec3(0.0, 2.05 * k, 0.03), vec3(0.3, 0.32, 0.3) * k, rgb(0.86, 0.92, 1.0), 0.02, 0.0);
            for i in 0..7 {
                let a = (i as f32 - 3.0) * 0.4;
                mb.prism(vec3(a.sin() * 0.2 * k, 2.2 * k, a.cos() * 0.15 * k - 0.05), 0.05 * k, 0.0, (0.3 + (3 - (i as i32 - 3).abs()) as f32 * 0.1) * k, 4, rgb(0.6, 0.9, 1.0), 0.9);
            }
            // collar of ice shards
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::PI;
                mb.prism(vec3(a.cos() * 0.45 * k, 1.75 * k, -0.1), 0.06 * k, 0.0, 0.45 * k, 4, rgb(0.8, 0.95, 1.0), 0.3);
            }
            mb.bx(vec3(0.55 * k, 1.3 * k, 0.25), vec3(0.06, 1.8 * k, 0.06), rgb(0.85, 0.9, 1.0));
            mb.cube(vec3(0.55 * k, 2.25 * k, 0.25), Vec3::splat(0.2 * k), rgb(0.5, 0.85, 1.0), 0.0, 1.0);
            eyes(mb, vec3(0.0, 2.08 * k, 0.19 * k), 0.07 * k, rgb(0.7, 0.95, 1.0));
            Some((vec3(0.55 * k, 2.25 * k, 0.8), vec3(0.5, 0.85, 1.0)))
        }
        Look::Imp => {
            let skin = rgb(0.78, 0.26, 0.14);
            humanoid(mb, o, 0.75, rgb(0.30, 0.12, 0.10), skin, 0.6);
            mb.cube(vec3(0.0, 0.85, 0.18), vec3(0.28, 0.28, 0.1), rgb(1.0, 0.6, 0.15), 0.0, 1.0);
            for x in [-0.1f32, 0.1] {
                mb.prism(vec3(x, 1.38, 0.35), 0.05, 0.0, 0.22, 4, rgb(0.15, 0.1, 0.1), 0.0);
            }
            for x in [-0.42f32, 0.42] {
                mb.tri(vec3(x * 0.5, 1.0, -0.1), vec3(x * 2.0, 1.5, -0.25), vec3(x * 1.8, 0.7, -0.2), rgb(0.45, 0.15, 0.12), 0.0);
                mb.tri(vec3(x * 0.5, 1.0, -0.1), vec3(x * 1.8, 0.7, -0.2), vec3(x * 2.0, 1.5, -0.25), rgb(0.45, 0.15, 0.12), 0.0);
            }
            eyes(mb, vec3(0.0, 1.25, 0.42), 0.06, rgb(1.0, 0.9, 0.3));
            Some((vec3(0.0, 1.0, 0.8), vec3(1.0, 0.5, 0.15)))
        }
        Look::Crawler => {
            let plate = rgb(0.34, 0.27, 0.26);
            let hot = rgb(1.0, 0.5, 0.12);
            for i in 0..4 {
                let z = 0.6 - i as f32 * 0.42;
                let w = 0.9 - i as f32 * 0.12;
                mb.cube(vec3(0.0, 0.45, z), vec3(w, 0.42, 0.4), plate, 0.06, 0.0);
                mb.bx(vec3(0.0, 0.67, z - 0.2), vec3(w * 0.9, 0.04, 0.05), hot);
                mb.cube(vec3(0.0, 0.67, z - 0.2), vec3(w * 0.8, 0.03, 0.04), hot, 0.0, 1.0);
                for side in [-1.0f32, 1.0] {
                    mb.bx(vec3(side * (w * 0.5 + 0.15), 0.2, z), vec3(0.3, 0.08, 0.08), plate);
                    mb.bx(vec3(side * (w * 0.5 + 0.3), 0.1, z), vec3(0.06, 0.2, 0.06), plate);
                }
            }
            mb.cube(vec3(0.0, 0.5, 0.95), vec3(0.6, 0.36, 0.36), plate, 0.04, 0.0);
            for x in [-0.22f32, 0.22] {
                mb.bx(vec3(x, 0.4, 1.25), vec3(0.08, 0.08, 0.35), shade(plate, 1.5));
            }
            eyes(mb, vec3(0.0, 0.6, 1.14), 0.12, rgb(1.0, 0.7, 0.2));
            Some((vec3(0.0, 1.0, 1.4), vec3(1.0, 0.45, 0.12)))
        }
        Look::Colossus => {
            let slag = rgb(0.18, 0.15, 0.16);
            let k = if big { 1.9 } else { 1.6 };
            humanoid(mb, o, k, slag, shade(slag, 1.2), 0.25);
            for (x, y) in [(-0.55f32, 1.2f32), (0.55, 1.2), (0.0, 1.0), (-0.15, 0.5), (0.15, 0.5)] {
                mb.cube(vec3(x * k * 0.6, y * k, 0.17 * k), vec3(0.18, 0.06, 0.03) * k, rgb(1.0, 0.55, 0.12), 0.0, 1.0);
            }
            mb.cube(vec3(-0.75 * k * 0.6, 1.5 * k, 0.1), vec3(0.4, 0.4, 0.4) * k, slag, 0.1, 0.0);
            mb.cube(vec3(0.75 * k * 0.6, 1.5 * k, 0.1), vec3(0.4, 0.4, 0.4) * k, slag, 0.1, 0.0);
            mb.cube(vec3(0.0, 1.2 * k, 0.18 * k), vec3(0.2, 0.2, 0.05) * k, rgb(1.0, 0.75, 0.25), 0.0, 1.0);
            eyes(mb, vec3(0.0, 1.64 * k, 0.17 * k), 0.06 * k, rgb(1.0, 0.8, 0.3));
            Some((vec3(0.0, 1.2 * k, 1.2), vec3(1.0, 0.5, 0.15)))
        }
        Look::Serpent => {
            let k = if big { 1.9 } else { 1.0 };
            let scale_c = if big { rgb(0.30, 0.55, 0.30) } else { rgb(0.42, 0.62, 0.25) };
            let belly = rgb(0.90, 0.82, 0.50);
            // coils on the floor
            for i in 0..3 {
                let r = (0.75 - i as f32 * 0.18) * k;
                mb.prism(vec3(0.0, i as f32 * 0.22 * k, -0.2), r, r * 0.92, 0.22 * k, 9, if i % 2 == 0 { scale_c } else { shade(scale_c, 0.8) }, 0.0);
            }
            // rising neck, curving toward the viewer
            let mut p = vec3(0.0, 0.66 * k, -0.1);
            for i in 0..6 {
                let t = i as f32 / 5.0;
                let np = vec3(0.0, (0.66 + t * 1.0) * k, (-0.1 + t * t * 0.6) * k);
                let r = (0.24 - t * 0.05) * k;
                mb.cube((p + np) * 0.5, vec3(r * 2.0, (np.y - p.y).abs() + 0.12 * k, r * 1.8), scale_c, 0.03, 0.0);
                mb.bx((p + np) * 0.5 + vec3(0.0, 0.0, r * 0.9), vec3(r * 1.2, (np.y - p.y).abs() + 0.1 * k, 0.04), belly);
                p = np;
            }
            // hood and head
            mb.cube(p + vec3(0.0, 0.0, -0.05), vec3(0.7, 0.55, 0.12) * k, shade(scale_c, 0.85), 0.03, 0.0);
            mb.cube(p + vec3(0.0, 0.15 * k, 0.2 * k), vec3(0.34, 0.22, 0.42) * k, scale_c, 0.03, 0.0);
            mb.bx(p + vec3(0.0, 0.05 * k, 0.42 * k), vec3(0.04, 0.03, 0.18) * k, rgb(0.85, 0.15, 0.2));
            let eye = if big { rgb(0.4, 1.0, 0.5) } else { rgb(1.0, 0.85, 0.2) };
            eyes(mb, p + vec3(0.0, 0.22 * k, 0.38 * k), 0.1 * k, eye);
            if big {
                for i in 0..5 {
                    mb.prism(p + vec3((i as f32 - 2.0) * 0.12 * k, 0.28 * k, 0.1 * k), 0.04 * k, 0.0, 0.18 * k, 4, rgb(0.95, 0.78, 0.3), 0.3);
                }
            }
            Some((p + vec3(0.0, 0.2, 0.9), if big { vec3(0.4, 1.0, 0.5) } else { vec3(1.0, 0.8, 0.3) }))
        }
        Look::Jade => {
            let jade = rgb(0.35, 0.68, 0.48);
            humanoid(mb, o, 1.25, jade, shade(jade, 1.15), 0.0);
            mb.cube(vec3(0.0, 2.08, 0.04), vec3(0.42, 0.18, 0.42), rgb(0.95, 0.78, 0.3), 0.02, 0.0);
            mb.prism(vec3(0.0, 2.17, 0.04), 0.15, 0.0, 0.3, 4, rgb(0.95, 0.78, 0.3), 0.2);
            mb.prism(vec3(-0.6, 1.0, 0.35), 0.42, 0.42, 0.08, 8, shade(jade, 0.8), 0.0);
            mb.bx(vec3(0.62, 1.3, 0.35), vec3(0.06, 2.2, 0.06), rgb(0.45, 0.32, 0.18));
            mb.prism(vec3(0.62, 2.4, 0.35), 0.08, 0.0, 0.35, 4, rgb(0.4, 0.75, 0.55), 0.2);
            mb.cube(vec3(0.0, 1.35, 0.21), vec3(0.2, 0.2, 0.03), rgb(0.5, 1.0, 0.6), 0.0, 0.9);
            eyes(mb, vec3(0.0, 2.0, 0.2), 0.08, rgb(0.5, 1.0, 0.6));
            Some((vec3(0.0, 1.5, 0.9), vec3(0.45, 1.0, 0.55)))
        }
        Look::Knight => {
            let steel = rgb(0.25, 0.24, 0.30);
            humanoid(mb, o, 1.15, steel, steel, 0.1);
            mb.cube(vec3(0.0, 1.9, 0.05), vec3(0.42, 0.38, 0.42), shade(steel, 0.8), 0.03, 0.0);
            eyes(mb, vec3(0.0, 1.9, 0.27), 0.08, rgb(0.8, 0.3, 1.0));
            mb.bx(vec3(0.55, 1.0, 0.35), vec3(0.06, 1.3, 0.06), rgb(0.7, 0.35, 1.0));
            mb.cube(vec3(0.55, 1.0, 0.35), vec3(0.04, 1.25, 0.07), rgb(0.7, 0.35, 1.0), 0.0, 0.9);
            Some((vec3(0.55, 1.2, 0.8), vec3(0.7, 0.3, 1.0)))
        }
    }
}

// ------------------------------------------------------------------ scenes

/// A chunky low-poly villager in the style of the family: big head, boots, belt and pouches,
/// with hair, beard, outfit and hat taken from their appearance presets.
fn person(mb: &mut MeshBuilder, at: Vec3, a: &crate::state::Appearance, female: bool, age: u32, head_of_family: bool) {
    const SKIN: [(f32, f32, f32); 5] = [(0.97, 0.84, 0.72), (0.95, 0.74, 0.62), (0.82, 0.64, 0.46), (0.66, 0.46, 0.31), (0.42, 0.28, 0.19)];
    const HAIR: [(f32, f32, f32); 6] = [(0.12, 0.09, 0.08), (0.38, 0.22, 0.12), (0.62, 0.28, 0.12), (0.90, 0.74, 0.40), (0.62, 0.60, 0.56), (0.92, 0.91, 0.88)];
    const CLOTH: [(f32, f32, f32); 6] = [(0.22, 0.36, 0.58), (0.62, 0.18, 0.16), (0.24, 0.45, 0.26), (0.50, 0.34, 0.20), (0.42, 0.24, 0.52), (0.45, 0.46, 0.50)];
    let c3 = |t: (f32, f32, f32)| rgb(t.0, t.1, t.2);
    let s = if age < 16 { 0.45 + age as f32 * 0.032 } else if female { 0.95 } else { 1.0 };
    let o = |x: f32, y: f32, z: f32| at + vec3(x, y, z) * s;
    let sz = |x: f32, y: f32, z: f32| vec3(x, y, z) * s;
    let skin = c3(SKIN[a.skin as usize % 5]);
    let hair = if age >= 55 { c3(HAIR[5]) } else if age >= 45 && a.hair_col < 4 { c3(HAIR[4]) } else { c3(HAIR[a.hair_col as usize % 6]) };
    let cloth = c3(CLOTH[a.outfit_col as usize % 6]);
    let cloth_lo = shade(cloth, 0.7);
    let trim = rgb(0.92, 0.86, 0.70);
    let leather = rgb(0.42, 0.26, 0.14);
    let boot = rgb(0.26, 0.16, 0.10);
    let gold = rgb(0.95, 0.75, 0.25);
    let w = if female { 0.9 } else { 1.0 };

    // boots and legs
    for x in [-0.12f32, 0.12] {
        mb.cube(o(x, 0.1, 0.03), sz(0.2, 0.2, 0.3), boot, 0.01, 0.0);
        mb.cube(o(x, 0.24, 0.0), sz(0.21, 0.08, 0.24), shade(boot, 1.3), 0.0, 0.0);
        mb.cube(o(x, 0.45, 0.0), sz(0.17, 0.36, 0.19), rgb(0.30, 0.26, 0.24), 0.0, 0.0);
    }
    // body by outfit
    match a.outfit % 5 {
        1 => {
            // robe to the floor with a trim stripe
            mb.prism(o(0.0, 0.05, 0.0), 0.40 * s * w, 0.30 * s * w, 0.95 * s, 6, cloth, 0.0);
            mb.cube(o(0.0, 0.95, 0.0), sz(0.54 * w, 0.42, 0.34), cloth, 0.0, 0.0);
            mb.cube(o(0.0, 0.62, 0.27), sz(0.12, 1.1, 0.03), trim, 0.0, 0.0);
            mb.cube(o(0.0, 0.70, 0.0), sz(0.58 * w, 0.06, 0.38), rgb(0.80, 0.70, 0.45), 0.0, 0.0);
        }
        2 => {
            // leather coat over a shirt, bandolier and pouches
            mb.prism(o(0.0, 0.28, 0.0), 0.36 * s * w, 0.31 * s * w, 0.55 * s, 6, leather, 0.0);
            mb.cube(o(0.0, 0.95, 0.0), sz(0.56 * w, 0.48, 0.34), leather, 0.0, 0.0);
            mb.cube(o(0.0, 0.95, 0.172), sz(0.18, 0.46, 0.02), cloth, 0.0, 0.0);
            for k in 0..5 {
                mb.cube(o(-0.2 + k as f32 * 0.1, 1.12 - k as f32 * 0.1, 0.18), sz(0.08, 0.08, 0.03), rgb(0.25, 0.15, 0.08), 0.0, 0.0);
            }
            mb.cube(o(0.0, 0.70, 0.0), sz(0.6 * w, 0.08, 0.38), rgb(0.25, 0.15, 0.08), 0.0, 0.0);
            mb.cube(o(0.0, 0.70, 0.195), sz(0.09, 0.07, 0.02), gold, 0.0, 0.2);
            mb.cube(o(-0.27, 0.6, 0.1), sz(0.13, 0.15, 0.12), shade(leather, 1.2), 0.0, 0.0);
            mb.cube(o(0.27, 0.6, 0.1), sz(0.13, 0.15, 0.12), shade(leather, 1.2), 0.0, 0.0);
        }
        3 => {
            // gown with bodice and apron
            mb.prism(o(0.0, 0.05, 0.0), 0.46 * s * w, 0.28 * s * w, 0.75 * s, 7, cloth, 0.0);
            mb.cube(o(0.0, 0.98, 0.0), sz(0.50 * w, 0.42, 0.32), cloth, 0.0, 0.0);
            mb.cube(o(0.0, 0.95, 0.165), sz(0.26, 0.30, 0.02), shade(cloth, 0.75), 0.0, 0.0);
            mb.cube(o(0.0, 0.45, 0.30), sz(0.34, 0.55, 0.03), trim, 0.0, 0.0);
            mb.cube(o(0.0, 0.78, 0.0), sz(0.52 * w, 0.06, 0.34), trim, 0.0, 0.0);
        }
        4 => {
            // mail shirt under a tabard
            let mail = rgb(0.58, 0.60, 0.64);
            mb.prism(o(0.0, 0.38, 0.0), 0.32 * s * w, 0.30 * s * w, 0.4 * s, 6, mail, 0.0);
            mb.cube(o(0.0, 0.95, 0.0), sz(0.58 * w, 0.5, 0.36), mail, 0.0, 0.0);
            mb.cube(o(0.0, 0.78, 0.0), sz(0.40, 0.85, 0.38), cloth, 0.0, 0.0);
            mb.cube(o(0.0, 0.90, 0.195), sz(0.10, 0.22, 0.02), trim, 0.0, 0.0);
            mb.cube(o(0.0, 0.94, 0.195), sz(0.22, 0.07, 0.02), trim, 0.0, 0.0);
            mb.cube(o(-0.33, 1.18, 0.0), sz(0.22, 0.12, 0.34), shade(mail, 0.85), 0.0, 0.0);
            mb.cube(o(0.33, 1.18, 0.0), sz(0.22, 0.12, 0.34), shade(mail, 0.85), 0.0, 0.0);
            mb.cube(o(0.0, 0.66, 0.0), sz(0.6 * w, 0.07, 0.40), leather, 0.0, 0.0);
        }
        _ => {
            // tunic with belt, buckle and a pouch
            mb.prism(o(0.0, 0.52, 0.0), 0.33 * s * w, 0.29 * s * w, 0.24 * s, 6, cloth_lo, 0.0);
            mb.cube(o(0.0, 0.94, 0.0), sz(0.56 * w, 0.52, 0.34), cloth, 0.0, 0.0);
            mb.cube(o(0.0, 1.14, 0.172), sz(0.22, 0.12, 0.02), trim, 0.0, 0.0);
            mb.cube(o(0.0, 0.70, 0.0), sz(0.6 * w, 0.08, 0.38), leather, 0.0, 0.0);
            mb.cube(o(0.0, 0.70, 0.195), sz(0.09, 0.07, 0.02), gold, 0.0, 0.2);
            mb.cube(o(0.25, 0.6, 0.12), sz(0.13, 0.15, 0.12), leather, 0.0, 0.0);
        }
    }
    // arms and hands
    let wide = matches!(a.outfit % 5, 1 | 3);
    let sleeve = match a.outfit % 5 {
        2 => leather,
        4 => rgb(0.58, 0.60, 0.64),
        _ => cloth,
    };
    for x in [-0.37f32, 0.37] {
        let x = x * w;
        mb.cube(o(x, 0.92, 0.0), sz(if wide { 0.2 } else { 0.15 }, 0.5, if wide { 0.22 } else { 0.18 }), sleeve, 0.0, 0.0);
        mb.cube(o(x, 0.62, 0.02), sz(0.13, 0.13, 0.13), skin, 0.0, 0.0);
    }
    // head and face
    mb.cube(o(0.0, 1.43, 0.0), sz(0.42, 0.42, 0.40), skin, 0.0, 0.0);
    mb.cube(o(0.0, 1.40, 0.215), sz(0.07, 0.08, 0.05), shade(skin, 0.9), 0.0, 0.0);
    for x in [-0.09f32, 0.09] {
        mb.cube(o(x, 1.47, 0.205), sz(0.06, 0.06, 0.02), rgb(0.12, 0.09, 0.08), 0.0, 0.0);
    }
    let hatted = matches!(a.hat % 5, 1 | 2 | 4);
    // hair
    match a.hair % 6 {
        0 => {
            if a.beard > 0 {
                mb.cube(o(-0.21, 1.42, -0.05), sz(0.03, 0.14, 0.24), hair, 0.0, 0.0);
                mb.cube(o(0.21, 1.42, -0.05), sz(0.03, 0.14, 0.24), hair, 0.0, 0.0);
            }
        }
        h => {
            if !hatted {
                mb.cube(o(0.0, 1.66, -0.01), sz(0.46, 0.10, 0.44), hair, 0.0, 0.0);
                mb.cube(o(0.0, 1.60, 0.19), sz(0.44, 0.08, 0.06), hair, 0.0, 0.0);
            }
            mb.cube(o(0.0, 1.48, -0.215), sz(0.44, 0.34, 0.06), hair, 0.0, 0.0);
            mb.cube(o(-0.22, 1.52, -0.03), sz(0.04, 0.24, 0.34), hair, 0.0, 0.0);
            mb.cube(o(0.22, 1.52, -0.03), sz(0.04, 0.24, 0.34), hair, 0.0, 0.0);
            match h {
                2 => {
                    mb.cube(o(0.0, 1.22, -0.23), sz(0.44, 0.5, 0.08), hair, 0.0, 0.0);
                    mb.cube(o(-0.23, 1.28, 0.02), sz(0.06, 0.4, 0.18), hair, 0.0, 0.0);
                    mb.cube(o(0.23, 1.28, 0.02), sz(0.06, 0.4, 0.18), hair, 0.0, 0.0);
                }
                3 => {
                    for x in [-0.2f32, 0.2] {
                        for k in 0..4 {
                            mb.cube(o(x, 1.28 - k as f32 * 0.12, 0.12), sz(0.09, 0.11, 0.09), shade(hair, 1.0 - k as f32 * 0.05), 0.0, 0.0);
                        }
                    }
                }
                4 => {
                    if !hatted {
                        mb.cube(o(0.0, 1.78, -0.06), sz(0.18, 0.16, 0.18), hair, 0.0, 0.0);
                    }
                }
                5 => {
                    for (dx, dy, dz) in [(-0.2, 1.68, 0.05), (0.2, 1.66, -0.08), (0.0, 1.72, -0.12), (-0.25, 1.5, -0.15), (0.26, 1.45, -0.1)] {
                        mb.cube(o(dx, dy, dz), sz(0.16, 0.14, 0.16), hair, 0.04, 0.0);
                    }
                }
                _ => {}
            }
        }
    }
    // beard
    let beard_col = shade(hair, 0.95);
    match a.beard % 5 {
        1 => mb.cube(o(0.0, 1.28, 0.2), sz(0.38, 0.12, 0.03), mix_c(skin, hair, 0.5), 0.0, 0.0),
        2 => {
            mb.cube(o(0.0, 1.29, 0.19), sz(0.40, 0.18, 0.1), beard_col, 0.0, 0.0);
            mb.cube(o(0.0, 1.37, 0.235), sz(0.2, 0.04, 0.03), beard_col, 0.0, 0.0);
        }
        3 => {
            mb.cube(o(0.0, 1.27, 0.19), sz(0.40, 0.22, 0.12), beard_col, 0.0, 0.0);
            mb.cube(o(0.0, 1.07, 0.21), sz(0.30, 0.26, 0.1), beard_col, 0.0, 0.0);
            mb.cube(o(0.0, 0.91, 0.22), sz(0.16, 0.12, 0.08), beard_col, 0.0, 0.0);
            mb.cube(o(0.0, 1.37, 0.235), sz(0.22, 0.05, 0.03), beard_col, 0.0, 0.0);
        }
        4 => {
            mb.cube(o(0.0, 1.27, 0.19), sz(0.40, 0.2, 0.12), beard_col, 0.0, 0.0);
            mb.cube(o(-0.09, 1.08, 0.21), sz(0.11, 0.24, 0.09), beard_col, 0.0, 0.0);
            mb.cube(o(0.09, 1.08, 0.21), sz(0.11, 0.24, 0.09), beard_col, 0.0, 0.0);
        }
        _ => {}
    }
    // hat
    match a.hat % 5 {
        1 => {
            let hood = shade(cloth, 0.8);
            mb.cube(o(0.0, 1.50, -0.07), sz(0.52, 0.52, 0.40), hood, 0.0, 0.0);
            mb.cube(o(-0.235, 1.44, 0.15), sz(0.06, 0.42, 0.14), hood, 0.0, 0.0);
            mb.cube(o(0.235, 1.44, 0.15), sz(0.06, 0.42, 0.14), hood, 0.0, 0.0);
            mb.cube(o(0.0, 1.71, 0.15), sz(0.52, 0.08, 0.14), hood, 0.0, 0.0);
            mb.cube(o(0.0, 1.16, -0.05), sz(0.62, 0.12, 0.44), hood, 0.0, 0.0);
        }
        2 => {
            let hat = shade(cloth, 0.85);
            mb.prism(o(0.0, 1.64, 0.0), 0.44 * s, 0.40 * s, 0.05 * s, 8, hat, 0.0);
            mb.prism(o(0.0, 1.68, 0.0), 0.24 * s, 0.17 * s, 0.12 * s, 6, leather, 0.0);
            mb.prism(o(0.0, 1.80, 0.0), 0.2 * s, 0.0, 0.62 * s, 6, hat, 0.0);
        }
        3 => {
            mb.cube(o(0.0, 1.70, 0.0), sz(0.46, 0.12, 0.44), cloth_lo, 0.0, 0.0);
            mb.cube(o(0.0, 1.66, 0.25), sz(0.40, 0.04, 0.12), cloth_lo, 0.0, 0.0);
            mb.cube(o(0.12, 1.79, -0.05), sz(0.06, 0.1, 0.06), trim, 0.0, 0.0);
        }
        4 => {
            let iron = rgb(0.56, 0.58, 0.62);
            mb.cube(o(0.0, 1.62, 0.0), sz(0.48, 0.24, 0.46), iron, 0.0, 0.0);
            mb.cube(o(0.0, 1.76, 0.0), sz(0.36, 0.06, 0.34), shade(iron, 1.15), 0.0, 0.0);
            mb.cube(o(0.0, 1.45, 0.235), sz(0.06, 0.2, 0.03), iron, 0.0, 0.0);
            mb.cube(o(-0.235, 1.44, 0.0), sz(0.04, 0.22, 0.38), iron, 0.0, 0.0);
            mb.cube(o(0.235, 1.44, 0.0), sz(0.04, 0.22, 0.38), iron, 0.0, 0.0);
        }
        _ => {}
    }
    if head_of_family {
        // the family colours, pinned at the chest
        mb.cube(o(-0.16, 1.08, 0.2), sz(0.07, 0.07, 0.02), gold, 0.0, 0.5);
    }
}

fn mix_c(a: Color, b: Color, t: f32) -> Color {
    rgb(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t)
}

/// The family home: house level sets the room, each furnishing adds its prop, and the family
/// stands together in front. Returns lights to add.
fn home_room(mb: &mut MeshBuilder, hv: &crate::game::HomeView, mirror: bool) -> Vec<Light> {
    let mut lights = vec![];
    let lvl = hv.level;
    let (w, hgt) = match lvl {
        0 | 1 => (6.5, 2.7),
        2 => (8.0, 3.0),
        _ => (11.0, 4.2),
    };
    let back = -5.0;
    let front = 2.0;
    let (wall, floor) = match lvl {
        0 => (rgb(0.46, 0.31, 0.19), rgb(0.42, 0.30, 0.19)),
        1 => (rgb(0.40, 0.27, 0.16), rgb(0.36, 0.28, 0.21)),
        2 => (rgb(0.80, 0.72, 0.58), rgb(0.50, 0.34, 0.20)),
        _ => (rgb(0.56, 0.54, 0.58), rgb(0.46, 0.31, 0.19)),
    };
    let beam = rgb(0.30, 0.19, 0.11);
    // floor
    let mut z = front;
    while z > back {
        let mut x = -w / 2.0;
        while x < w / 2.0 {
            let c = mb.vary(floor, 0.12);
            mb.quad([vec3(x, 0.0, z), vec3(x + 1.0, 0.0, z), vec3(x + 1.0, 0.0, z - 1.0), vec3(x, 0.0, z - 1.0)], c, 0.0);
            x += 1.0;
        }
        z -= 1.0;
    }
    // walls in blocks (logs, plaster or stone)
    let step = if lvl >= 3 { 0.7 } else { 0.5 };
    let mut y = 0.0;
    while y < hgt {
        let mut x = -w / 2.0;
        while x < w / 2.0 {
            let c = mb.vary(wall, if lvl == 2 { 0.05 } else { 0.15 });
            mb.quad([vec3(x, y, back), vec3(x + 1.0, y, back), vec3(x + 1.0, y + step, back), vec3(x, y + step, back)], c, 0.0);
            x += 1.0;
        }
        let mut z = back;
        while z < front {
            let c = mb.vary(wall, if lvl == 2 { 0.05 } else { 0.15 });
            mb.quad([vec3(-w / 2.0, y, z + 1.0), vec3(-w / 2.0, y, z), vec3(-w / 2.0, y + step, z), vec3(-w / 2.0, y + step, z + 1.0)], shade(c, 0.85), 0.0);
            let c = mb.vary(wall, if lvl == 2 { 0.05 } else { 0.15 });
            mb.quad([vec3(w / 2.0, y, z), vec3(w / 2.0, y, z + 1.0), vec3(w / 2.0, y + step, z + 1.0), vec3(w / 2.0, y + step, z)], shade(c, 0.85), 0.0);
            z += 1.0;
        }
        y += step;
    }
    // timber frame and ceiling beams
    for i in 0..=((w / 2.0) as i32) {
        let x = -w / 2.0 + i as f32 * 2.0;
        if lvl == 2 {
            mb.bx(vec3(x.min(w / 2.0 - 0.1), hgt / 2.0, back + 0.05), vec3(0.18, hgt, 0.1), beam);
        }
    }
    let mut z = back + 0.5;
    while z < front {
        mb.bx(vec3(0.0, hgt, z), vec3(w, 0.2, 0.22), beam);
        z += 1.6;
    }
    if lvl == 2 {
        mb.bx(vec3(0.0, 1.2, back + 0.05), vec3(w, 0.15, 0.1), beam);
    }
    // windows: moonlight
    if lvl >= 2 {
        let xs: &[f32] = if lvl >= 3 { &[-3.2, 3.2] } else { &[2.4] };
        for &x in xs {
            let wh = if lvl >= 3 { 2.0 } else { 1.0 };
            mb.cube(vec3(x, 1.6 + wh / 2.0 - 0.4, back + 0.04), vec3(1.0, wh, 0.05), rgb(0.35, 0.45, 0.75), 0.0, 0.8);
            mb.bx(vec3(x, 1.6 + wh / 2.0 - 0.4, back + 0.08), vec3(0.08, wh, 0.06), beam);
            mb.bx(vec3(x, 1.6 + wh / 2.0 - 0.4, back + 0.08), vec3(1.0, 0.08, 0.06), beam);
        }
    }
    if lvl >= 3 {
        // rug and chandelier
        mb.cube(vec3(0.0, 0.02, -1.5), vec3(5.0, 0.03, 3.4), rgb(0.55, 0.14, 0.14), 0.0, 0.0);
        mb.cube(vec3(0.0, 0.03, -1.5), vec3(4.4, 0.03, 2.8), rgb(0.70, 0.55, 0.25), 0.0, 0.0);
        mb.cube(vec3(0.0, 0.04, -1.5), vec3(4.0, 0.03, 2.4), rgb(0.50, 0.12, 0.13), 0.0, 0.0);
        mb.prism(vec3(0.0, hgt - 0.9, -1.8), 0.9, 0.9, 0.08, 8, rgb(0.25, 0.22, 0.2), 0.0);
        for i in 0..6 {
            let a = i as f32 / 6.0 * std::f32::consts::TAU;
            candle(mb, vec3(a.cos() * 0.8, hgt - 0.86, -1.8 + a.sin() * 0.8), 0.15);
        }
        lights.push(Light::new(vec3(0.0, hgt - 1.2, -1.8), 8.0, vec3(1.0, 0.8, 0.5), 1.2, 0.4));
    }
    // a bed and a table are always there
    let wood = rgb(0.45, 0.29, 0.16);
    let bx = -w / 2.0 + 1.0;
    mb.cube(vec3(bx, 0.3, back + 1.6), vec3(1.2, 0.5, 2.2), wood, 0.02, 0.0);
    mb.cube(vec3(bx, 0.6, back + 1.7), vec3(1.1, 0.2, 2.0), if lvl >= 2 { rgb(0.75, 0.70, 0.62) } else { rgb(0.80, 0.68, 0.35) }, 0.03, 0.0);
    mb.cube(vec3(bx, 0.75, back + 0.85), vec3(0.8, 0.15, 0.4), rgb(0.9, 0.88, 0.8), 0.02, 0.0);
    let tx = w / 4.0;
    mb.cube(vec3(tx, 0.75, -3.2), vec3(1.4, 0.1, 0.9), wood, 0.02, 0.0);
    for (dx, dz) in [(-0.6, -0.35), (0.6, -0.35), (-0.6, 0.35), (0.6, 0.35)] {
        mb.bx(vec3(tx + dx, 0.36, -3.2 + dz), vec3(0.08, 0.72, 0.08), shade(wood, 0.8));
    }
    candle(mb, vec3(tx, 0.8, -3.2), 0.2);
    mb.cube(vec3(tx + 0.4, 0.86, -3.1), vec3(0.25, 0.12, 0.25), rgb(0.6, 0.6, 0.62), 0.02, 0.0);
    lights.push(Light::new(vec3(tx, 1.4, -3.0), 5.5, vec3(1.0, 0.75, 0.4), 1.0, 0.6));

    let has = |i: u16| hv.furn & (1 << i) != 0;
    let stone = rgb(0.52, 0.50, 0.50);
    if has(0) {
        // hearth
        mb.cube(vec3(0.0, 0.8, back + 0.4), vec3(1.9, 1.6, 0.8), stone, 0.05, 0.0);
        mb.bx(vec3(0.0, 0.5, back + 0.8), vec3(1.1, 0.9, 0.05), rgb(0.06, 0.04, 0.03));
        mb.cube(vec3(0.0, 1.65, back + 0.45), vec3(2.2, 0.18, 1.0), shade(stone, 0.8), 0.02, 0.0);
        mb.bx(vec3(0.0, (hgt + 1.6) / 2.0, back + 0.35), vec3(0.9, hgt - 1.6, 0.6), shade(stone, 0.9));
        for i in 0..3 {
            mb.bx(vec3(-0.25 + i as f32 * 0.25, 0.12, back + 0.85), vec3(0.5, 0.1, 0.12), rgb(0.3, 0.18, 0.1));
        }
        mb.prism(vec3(0.0, 0.15, back + 0.85), 0.35, 0.0, 0.6, 5, rgb(1.0, 0.5, 0.15), 1.0);
        mb.prism(vec3(0.0, 0.15, back + 0.9), 0.18, 0.0, 0.45, 4, rgb(1.0, 0.85, 0.4), 1.0);
        lights.push(Light::new(vec3(0.0, 0.7, back + 1.6), 7.0, vec3(1.0, 0.55, 0.2), 1.6, 1.0));
    }
    if has(1) {
        // cradle on rockers
        let p = vec3(-w / 2.0 + 1.3, 0.0, -0.3);
        mb.cube(p + vec3(0.0, 0.45, 0.0), vec3(0.9, 0.4, 0.55), wood, 0.02, 0.0);
        mb.cube(p + vec3(0.0, 0.62, 0.0), vec3(0.75, 0.08, 0.42), rgb(0.85, 0.80, 0.90), 0.02, 0.0);
        mb.bx(p + vec3(-0.35, 0.15, 0.0), vec3(0.08, 0.1, 0.7), shade(wood, 0.8));
        mb.bx(p + vec3(0.35, 0.15, 0.0), vec3(0.08, 0.1, 0.7), shade(wood, 0.8));
    }
    if has(2) {
        // shrine nook with candles and a small saint
        let p = vec3(w / 2.0 - 1.0, 0.0, back + 0.5);
        mb.cube(p + vec3(0.0, 0.45, 0.0), vec3(1.0, 0.9, 0.6), shade(stone, 1.1), 0.02, 0.0);
        mb.prism(p + vec3(0.0, 0.9, 0.0), 0.16, 0.1, 0.6, 6, rgb(0.85, 0.82, 0.72), 0.0);
        mb.cube(p + vec3(0.0, 1.6, 0.0), vec3(0.16, 0.16, 0.16), rgb(0.85, 0.82, 0.72), 0.0, 0.0);
        mb.cube(p + vec3(0.0, 1.65, -0.05), vec3(0.4, 0.4, 0.02), rgb(0.95, 0.8, 0.35), 0.0, 0.7);
        candle(mb, p + vec3(-0.35, 0.9, 0.15), 0.25);
        candle(mb, p + vec3(0.35, 0.9, 0.15), 0.18);
    }
    if has(3) {
        // larder shelves
        let p = vec3(-w / 2.0 + 0.35, 0.0, -2.6);
        mb.cube(p + vec3(0.0, 0.95, 0.0), vec3(0.55, 1.9, 1.6), shade(wood, 0.9), 0.02, 0.0);
        for k in 0..3 {
            let y = 0.45 + k as f32 * 0.55;
            for j in 0..3 {
                let col = [rgb(0.7, 0.5, 0.3), rgb(0.85, 0.7, 0.35), rgb(0.6, 0.25, 0.2)][(j + k) % 3];
                mb.cube(p + vec3(0.32, y, -0.5 + j as f32 * 0.5), vec3(0.22, 0.3, 0.22), col, 0.04, 0.0);
            }
        }
        barrel(mb, p + vec3(0.7, 0.0, 1.2), wood);
        mb.cube(p + vec3(0.7, 0.3, -1.2), vec3(0.5, 0.6, 0.45), rgb(0.75, 0.65, 0.45), 0.08, 0.0);
    }
    if has(4) {
        // bookshelf
        let p = vec3(-w / 2.0 + 2.6, 0.0, back + 0.3);
        mb.cube(p + vec3(0.0, 1.1, 0.0), vec3(1.4, 2.2, 0.5), shade(wood, 0.85), 0.01, 0.0);
        for k in 0..4 {
            let y = 0.3 + k as f32 * 0.5;
            let mut x = -0.6;
            while x < 0.55 {
                let bw = 0.08 + mb.rng.f32() * 0.08;
                let bh = 0.3 + mb.rng.f32() * 0.12;
                let col = [rgb(0.6, 0.15, 0.12), rgb(0.2, 0.35, 0.55), rgb(0.25, 0.45, 0.25), rgb(0.7, 0.55, 0.25)][(mb.rng.f32() * 4.0) as usize % 4];
                mb.bx(p + vec3(x + bw / 2.0, y + bh / 2.0, 0.22), vec3(bw, bh, 0.1), col);
                x += bw + 0.02;
            }
        }
    }
    if has(5) {
        // weapon rack on the right wall
        let p = vec3(w / 2.0 - 0.1, 0.0, -2.6);
        mb.bx(p + vec3(0.0, 1.5, 0.0), vec3(0.08, 1.2, 1.8), shade(wood, 0.8));
        mb.bx(p + vec3(-0.08, 1.5, -0.45), vec3(0.06, 1.1, 0.1), rgb(0.75, 0.76, 0.8));
        mb.bx(p + vec3(-0.08, 1.0, -0.45), vec3(0.08, 0.1, 0.3), rgb(0.5, 0.35, 0.15));
        mb.bx(p + vec3(-0.08, 1.4, 0.45), vec3(0.06, 1.1, 0.07), rgb(0.45, 0.3, 0.15));
        mb.cube(p + vec3(-0.1, 1.85, 0.55), vec3(0.06, 0.4, 0.3), rgb(0.7, 0.72, 0.76), 0.0, 0.0);
    }
    if has(6) {
        // iron-bound strongbox spilling gold
        let p = vec3(w / 2.0 - 1.3, 0.0, -0.4);
        mb.cube(p + vec3(0.0, 0.3, 0.0), vec3(1.0, 0.6, 0.6), rgb(0.38, 0.24, 0.13), 0.02, 0.0);
        mb.bx(p + vec3(0.0, 0.62, 0.0), vec3(1.02, 0.08, 0.62), rgb(0.3, 0.3, 0.32));
        mb.bx(p + vec3(-0.3, 0.3, 0.31), vec3(0.08, 0.6, 0.02), rgb(0.3, 0.3, 0.32));
        mb.bx(p + vec3(0.3, 0.3, 0.31), vec3(0.08, 0.6, 0.02), rgb(0.3, 0.3, 0.32));
        for i in 0..5 {
            mb.cube(p + vec3(-0.6 + i as f32 * 0.12, 0.03, 0.45 + (i % 2) as f32 * 0.1), vec3(0.1, 0.03, 0.1), rgb(1.0, 0.8, 0.3), 0.0, 0.6);
        }
    }
    if has(7) {
        // ancestor portraits
        for (i, x) in [-2.0f32, 2.0].iter().enumerate() {
            let y = hgt * 0.62;
            mb.cube(vec3(*x, y, back + 0.05), vec3(0.9, 1.1, 0.06), rgb(0.7, 0.55, 0.2), 0.0, 0.0);
            mb.cube(vec3(*x, y, back + 0.09), vec3(0.72, 0.92, 0.02), [rgb(0.25, 0.3, 0.4), rgb(0.4, 0.25, 0.3)][i], 0.0, 0.0);
            mb.cube(vec3(*x, y + 0.12, back + 0.11), vec3(0.22, 0.26, 0.02), rgb(0.85, 0.7, 0.55), 0.0, 0.0);
            mb.cube(vec3(*x, y - 0.25, back + 0.11), vec3(0.4, 0.3, 0.02), rgb(0.2, 0.15, 0.15), 0.0, 0.0);
        }
    }

    // the family, side by side: children, the hero, the spouse
    let n = hv.n as usize;
    let mut order: Vec<usize> = (2..n).collect();
    order.push(0);
    if n > 1 {
        order.push(1);
    }
    order.retain(|&i| hv.people[i] != 0);
    if mirror {
        order = vec![0];
    }
    let gap = 1.0;
    let x0 = -(order.len() as f32 - 1.0) * gap / 2.0;
    for (slot, &i) in order.iter().enumerate() {
        let code = hv.people[i];
        let age = (code & 0x7f) as u32;
        let female = code & 0x80 != 0;
        let at = vec3(x0 + slot as f32 * gap, 0.0, if mirror { -0.6 } else { -1.4 - if i == 0 { 0.0 } else { 0.15 } });
        person(mb, at, &hv.looks[i], female, age, i == 0);
    }
    lights
}

pub fn build(scene: &Scene) -> SceneMesh {
    let mut mb = MeshBuilder::new(scene.seed);
    let mut actor = MeshBuilder::new(scene.seed ^ 0xA5A5);
    let biome = scene.biome.min(5);
    let p = palette(biome);
    let mut lights: Vec<Light> = vec![];
    let mut ambient = p.ambient;
    let mut fog = p.fog;
    let mut fog_dist = 20.0;
    let mut cam = vec3(0.0, 1.7, 4.0);
    let mut look = vec3(0.0, 1.3, -6.0);
    let mut actor_pos = vec3(0.0, 0.0, -4.5);
    let mut actor_scale = 1.0;
    let tl = p.torch;

    let openings: Vec<(f32, f32, f32)> = match scene.kind {
        SceneKind::Fork => vec![(-1.9, 0.9, 2.6), (1.9, 0.9, 2.6)],
        SceneKind::Door | SceneKind::Gate | SceneKind::Shrine | SceneKind::Village | SceneKind::Title => vec![],
        _ => vec![(0.0, 1.0, 2.8)],
    };

    let anchors = if matches!(scene.kind, SceneKind::Village | SceneKind::Home) { vec![] } else { room_shell(&mut mb, biome, &p, &openings) };
    for a in anchors.iter().take(4) {
        lights.push(Light::new(*a, 9.5, tl, 1.9, 1.0));
    }

    let centre = vec3(0.0, 0.0, -5.5);
    match scene.kind {
        SceneKind::Village => {
            // dusk outside the dungeon mouth
            // golden late afternoon rather than gloomy dusk
            fog = vec3(0.78, 0.62, 0.55);
            ambient = vec3(0.62, 0.55, 0.50);
            fog_dist = 30.0;
            let grass = rgb(0.30, 0.42, 0.25);
            let mut z = 8.0;
            while z > -24.0 {
                let mut x = -12.0;
                while x < 12.0 {
                    let c = mb.vary(grass, 0.25);
                    mb.quad([vec3(x, 0.0, z), vec3(x + 2.0, 0.0, z), vec3(x + 2.0, 0.0, z - 2.0), vec3(x, 0.0, z - 2.0)], c, 0.0);
                    x += 2.0;
                }
                z -= 2.0;
            }
            // path
            for i in 0..12 {
                let xo = (mb.rng.f32() - 0.5) * 0.6;
                mb.cube(vec3(xo, 0.02, 3.0 - i as f32 * 1.4), vec3(1.4, 0.05, 1.2), rgb(0.5, 0.42, 0.32), 0.05, 0.0);
            }
            // hill with the dungeon mouth
            for i in 0..18 {
                let a = i as f32 / 18.0 * std::f32::consts::PI;
                let pos = vec3(a.cos() * 6.0, 0.0, -16.0 + a.sin() * 1.5);
                let s = 2.0 + mb.rng.f32() * 2.5;
                mb.cube(pos + vec3(0.0, s * 0.4, 0.0), vec3(s, s, s), rgb(0.38, 0.40, 0.36), 0.6, 0.0);
            }
            mb.cube(vec3(0.0, 3.5, -17.5), vec3(9.0, 7.0, 3.0), rgb(0.36, 0.38, 0.34), 0.8, 0.0);
            mb.bx(vec3(0.0, 1.3, -15.9), vec3(2.0, 2.6, 0.2), rgb(0.02, 0.02, 0.02));
            for i in 0..=8 {
                let a = i as f32 / 8.0 * std::f32::consts::PI;
                mb.cube(vec3(a.cos() * 1.25, 2.4 + a.sin() * 0.8, -15.7), vec3(0.45, 0.45, 0.5), rgb(0.55, 0.53, 0.58), 0.04, 0.0);
            }
            pillar(&mut mb, -1.5, -15.6, 2.4, rgb(0.55, 0.53, 0.58));
            pillar(&mut mb, 1.5, -15.6, 2.4, rgb(0.55, 0.53, 0.58));
            torch(&mut mb, vec3(-1.6, 2.6, -15.2), rgb(0.45, 0.3, 0.17), vec3(1.0, 0.6, 0.25));
            torch(&mut mb, vec3(1.6, 2.6, -15.2), rgb(0.45, 0.3, 0.17), vec3(1.0, 0.6, 0.25));
            lights.push(Light::new(vec3(0.0, 3.0, -14.5), 9.0, vec3(1.0, 0.6, 0.3), 1.4, 1.0));
            // houses
            for (x, z) in [(-6.0, -4.0), (6.5, -6.0), (-7.0, -10.0), (7.0, 0.0)] {
                let wall = rgb(0.75, 0.68, 0.55);
                mb.cube(vec3(x, 1.0, z), vec3(3.0, 2.0, 2.6), wall, 0.05, 0.0);
                let roof = rgb(0.55, 0.25, 0.18);
                let h = 1.5;
                let (a, b, c, d) = (vec3(x - 1.7, 2.0, z + 1.5), vec3(x + 1.7, 2.0, z + 1.5), vec3(x + 1.7, 2.0, z - 1.5), vec3(x - 1.7, 2.0, z - 1.5));
                let (ra, rb) = (vec3(x - 1.7, 2.0 + h, z), vec3(x + 1.7, 2.0 + h, z));
                mb.quad([a, b, rb, ra], roof, 0.0);
                mb.quad([c, d, ra, rb], shade(roof, 0.8), 0.0);
                mb.tri(a, ra, d, shade(wall, 0.9), 0.0);
                mb.tri(b, c, rb, shade(wall, 0.9), 0.0);
                mb.bx(vec3(x + x.signum() * -1.51, 1.1, z + 0.4), vec3(0.05, 0.6, 0.6), rgb(1.0, 0.8, 0.4));
                mb.cube(vec3(x + x.signum() * -1.52, 1.1, z + 0.4), vec3(0.03, 0.5, 0.5), rgb(1.0, 0.8, 0.45), 0.0, 1.0);
            }
            lights.push(Light::new(vec3(-3.5, 1.5, -3.5), 6.0, vec3(1.0, 0.75, 0.4), 0.8, 0.5));
            lights.push(Light::new(vec3(3.8, 1.5, -5.0), 6.0, vec3(1.0, 0.75, 0.4), 0.8, 0.5));
            // market stall
            let w = rgb(0.45, 0.3, 0.17);
            mb.bx(vec3(-3.0, 0.5, 0.0), vec3(1.8, 1.0, 0.8), w);
            for (dx, dz) in [(-0.8, -0.35), (0.8, -0.35), (-0.8, 0.35), (0.8, 0.35)] {
                mb.bx(vec3(-3.0 + dx, 1.3, dz), vec3(0.08, 1.6, 0.08), w);
            }
            mb.cube(vec3(-3.0, 2.15, 0.0), vec3(2.0, 0.12, 1.1), rgb(0.7, 0.2, 0.2), 0.0, 0.0);
            for i in 0..4 {
                mb.cube(vec3(-3.6 + i as f32 * 0.4, 1.1, 0.1), Vec3::splat(0.22), [rgb(0.9, 0.5, 0.2), rgb(0.8, 0.8, 0.3), rgb(0.5, 0.3, 0.6), rgb(0.6, 0.8, 0.4)][i], 0.03, 0.0);
            }
            for _ in 0..8 {
                let x = (mb.rng.f32() - 0.5) * 22.0;
                let z = -22.0 + mb.rng.f32() * 10.0;
                if x.abs() < 5.0 {
                    continue;
                }
                mb.prism(vec3(x, 0.0, z), 0.15, 0.15, 1.0, 5, rgb(0.35, 0.25, 0.15), 0.0);
                mb.prism(vec3(x, 0.8, z), 1.0, 0.0, 2.5, 6, rgb(0.18, 0.32, 0.20), 0.0);
            }
            cam = vec3(0.0, 2.2, 6.0);
            look = vec3(0.0, 1.6, -8.0);
        }
        SceneKind::Title => {
            // a candle-lit crypt hall
            for z in [-2.0f32, -5.0, -8.0, -11.0] {
                for side in [-1.0f32, 1.0] {
                    mb.bx(vec3(side * (W - 0.6), 1.0, z), vec3(0.8, 0.1, 1.6), p.trim);
                    for k in 0..4 {
                        let (xo, hh) = ((mb.rng.f32() - 0.5) * 0.4, 0.15 + mb.rng.f32() * 0.25);
                        candle(&mut mb, vec3(side * (W - 0.6) + xo, 1.05, z - 0.6 + k as f32 * 0.4), hh);
                    }
                }
            }
            barrel(&mut mb, vec3(-2.0, 0.0, 0.5), p.wood);
            skull(&mut mb, vec3(-2.0, 0.8, 0.5));
            candle(&mut mb, vec3(-1.8, 0.8, 0.3), 0.25);
            // portcullis at the end
            for i in 0..7 {
                mb.bx(vec3(-1.2 + i as f32 * 0.4, 1.4, BACK + 0.3), vec3(0.08, 2.8, 0.08), rgb(0.2, 0.2, 0.22));
            }
            for j in 0..5 {
                mb.bx(vec3(0.0, 0.4 + j as f32 * 0.55, BACK + 0.3), vec3(2.6, 0.07, 0.07), rgb(0.2, 0.2, 0.22));
            }
            lights.clear();
            lights.push(Light::new(vec3(-2.6, 1.6, -3.5), 6.5, vec3(1.0, 0.7, 0.35), 1.3, 1.0));
            lights.push(Light::new(vec3(2.6, 1.6, -6.5), 6.5, vec3(1.0, 0.7, 0.35), 1.3, 1.0));
            lights.push(Light::new(vec3(-1.5, 1.4, 1.0), 4.0, vec3(1.0, 0.75, 0.4), 1.0, 1.0));
            lights.push(Light::new(vec3(0.0, 2.0, BACK + 1.5), 5.0, vec3(0.55, 0.65, 0.9), 0.9, 0.2));
        }
        SceneKind::Fork => {
            pillar(&mut mb, 0.0, BACK + 0.6, 3.2, p.trim);
        }
        SceneKind::Door => {
            let wood = p.wood;
            for i in 0..5 {
                mb.cube(vec3(-0.8 + i as f32 * 0.4, 1.3, BACK + 0.05), vec3(0.38, 2.6, 0.15), wood, 0.02, 0.0);
            }
            for y in [0.5f32, 1.3, 2.1] {
                mb.bx(vec3(0.0, y, BACK + 0.16), vec3(2.05, 0.12, 0.05), rgb(0.12, 0.12, 0.13));
            }
            mb.bx(vec3(0.5, 1.3, BACK + 0.2), vec3(0.2, 0.3, 0.08), rgb(0.6, 0.5, 0.25));
        }
        SceneKind::Altar => {
            mb.cube(centre + vec3(0.0, 0.5, 0.0), vec3(1.6, 1.0, 0.9), rgb(0.18, 0.16, 0.2), 0.02, 0.0);
            mb.cube(centre + vec3(0.0, 1.05, 0.0), vec3(1.8, 0.12, 1.0), rgb(0.25, 0.22, 0.28), 0.02, 0.0);
            sword(&mut actor, vec3(0.0, 1.4, 0.0), rgb(0.75, 0.45, 1.0), 0.7);
            actor_pos = centre;
            for k in 0..6 {
                let a = k as f32 * 1.05;
                candle(&mut mb, centre + vec3(a.cos() * 1.3, 0.0, a.sin() * 0.9), 0.2 + (k % 3) as f32 * 0.1);
            }
            lights.truncate(3);
            lights.push(Light::new(centre + vec3(0.0, 2.0, 1.0), 5.0, vec3(0.7, 0.35, 1.0), 1.4, 0.6));
        }
        SceneKind::Tree => {
            let bark = rgb(0.38, 0.26, 0.18);
            mb.prism(centre, 0.45, 0.28, 2.0, 6, bark, 0.0);
            for (dx, dy, dz) in [(-0.8, 2.2, 0.0), (0.8, 2.3, 0.2), (0.0, 2.5, -0.6)] {
                mb.cube(centre + vec3(dx * 0.5, dy - 0.2, dz * 0.5), vec3(0.2, 0.7, 0.2), bark, 0.05, 0.0);
                mb.cube(centre + vec3(dx, dy + 0.4, dz), vec3(1.6, 1.1, 1.4), rgb(0.25, 0.45, 0.22), 0.4, 0.0);
            }
            for i in 0..scene.count {
                let a = i as f32 * 1.3;
                actor.cube(vec3(a.cos() * 0.9, 2.1 + (i % 2) as f32 * 0.5, a.sin() * 0.7 + 0.4), Vec3::splat(0.18), rgb(1.0, 0.55, 0.15), 0.0, 1.0);
            }
            actor_pos = centre;
            mb.cube(centre + vec3(0.0, 0.05, 0.0), vec3(2.4, 0.1, 2.4), rgb(0.3, 0.45, 0.25), 0.1, 0.0);
            lights.truncate(2);
            lights.push(Light::new(centre + vec3(0.0, 6.0, 0.5), 9.0, vec3(1.0, 0.95, 0.8), 1.6, 0.0));
        }
        SceneKind::Mushrooms => {
            for i in 0..scene.count.max(1) {
                let a = i as f32 * 2.1;
                let pos = centre + vec3(a.cos() * 1.4, 0.0, a.sin() * 1.0);
                let h = 0.4 + (i % 3) as f32 * 0.3;
                if scene.count == 0 {
                    mb.cube(pos, vec3(0.3, 0.1, 0.3), rgb(0.1, 0.1, 0.1), 0.1, 0.0);
                    continue;
                }
                mb.prism(pos, 0.08, 0.07, h, 5, rgb(0.85, 0.85, 0.78), 0.0);
                mb.cap(pos + vec3(0.0, h, 0.0), 0.3, 0.25, rgb(0.3, 0.95, 0.85), 0.85);
            }
            if scene.count > 0 {
                lights.push(Light::new(centre + vec3(0.0, 1.2, 1.0), 6.0, vec3(0.3, 0.95, 0.85), 1.3, 0.3));
            }
        }
        SceneKind::Vein => {
            mb.cube(vec3(-W + 0.6, 1.5, -5.5), vec3(1.0, 3.0, 3.0), shade(p.wall, 0.8), 0.4, 0.0);
            for i in 0..scene.count {
                mb.cube(vec3(-W + 1.1, 0.8 + i as f32 * 0.5, -6.5 + i as f32 * 0.6), vec3(0.3, 0.2, 0.5), rgb(0.85, 0.88, 0.95), 0.05, 0.45);
            }
        }
        SceneKind::Pearls | SceneKind::Pool => {
            mb.quad([centre + vec3(-1.6, 0.08, 1.2), centre + vec3(1.6, 0.08, 1.2), centre + vec3(1.6, 0.08, -1.2), centre + vec3(-1.6, 0.08, -1.2)], rgb(0.05, 0.12, 0.18), 0.3);
            for i in 0..10 {
                let a = i as f32 / 10.0 * std::f32::consts::TAU;
                mb.cube(centre + vec3(a.cos() * 1.9, 0.1, a.sin() * 1.4), vec3(0.6, 0.3, 0.5), p.trim, 0.1, 0.0);
            }
            let n = if scene.kind == SceneKind::Pearls { scene.count } else { 5 };
            for i in 0..n {
                let a = i as f32 * 2.3;
                let c = if scene.kind == SceneKind::Pearls { rgb(0.85, 0.95, 0.9) } else { rgb(0.95, 0.8, 0.3) };
                mb.cube(centre + vec3(a.cos() * 0.8, 0.12, a.sin() * 0.6), Vec3::splat(0.1), c, 0.0, 0.8);
            }
        }
        SceneKind::Hive => {
            let comb = rgb(0.9, 0.85, 0.6);
            if scene.count > 0 {
                for i in 0..5 {
                    let r = 0.6 - (i as f32 - 2.0).abs() * 0.15;
                    actor.prism(vec3(0.0, 3.5 - i as f32 * 0.35, 0.0), r, r * 0.9, 0.33, 7, comb, 0.25);
                }
                for _ in 0..8 {
                    let v = vec3(actor.rng.f32() - 0.5, actor.rng.f32() - 0.5, actor.rng.f32() - 0.5) * 2.0;
                    actor.cube(vec3(0.0, 2.8, 0.0) + v, Vec3::splat(0.06), rgb(1.0, 1.0, 0.95), 0.0, 1.0);
                }
            } else {
                mb.cube(centre + vec3(0.0, 3.3, 0.0), vec3(0.6, 0.8, 0.6), shade(comb, 0.5), 0.3, 0.0);
            }
            actor_pos = centre;
        }
        SceneKind::Corpse => {
            let cloak = rgb(0.45, 0.18, 0.15);
            mb.cube(centre + vec3(0.0, 0.08, 0.0), vec3(0.9, 0.15, 1.7), cloak, 0.15, 0.0);
            skull(&mut mb, centre + vec3(0.0, 0.12, 1.0));
            for k in 0..4 {
                mb.bx(centre + vec3(0.0, 0.2, 0.5 - k as f32 * 0.18), vec3(0.6, 0.05, 0.05), rgb(0.82, 0.78, 0.66));
            }
            sword(&mut mb, centre + vec3(0.7, 0.1, 0.0), rgb(0.6, 0.6, 0.65), 0.0);
            for k in 0..3 {
                candle(&mut mb, centre + vec3(-0.9 + k as f32 * 0.2, 0.0, 1.1), 0.2);
            }
        }
        SceneKind::Chest => {
            let wood = p.wood;
            mb.cube(centre + vec3(0.0, 0.35, 0.0), vec3(1.2, 0.7, 0.8), wood, 0.02, 0.0);
            mb.prism(centre + vec3(0.0, 0.7, 0.0), 0.62, 0.5, 0.25, 4, shade(wood, 1.1), 0.0);
            for x in [-0.4f32, 0.4] {
                mb.bx(centre + vec3(x, 0.45, 0.0), vec3(0.1, 0.95, 0.85), rgb(0.7, 0.55, 0.2));
            }
            mb.bx(centre + vec3(0.0, 0.55, 0.42), vec3(0.18, 0.22, 0.05), rgb(0.85, 0.7, 0.3));
            lights.push(Light::new(centre + vec3(0.0, 1.0, 1.0), 3.0, vec3(1.0, 0.85, 0.4), 0.6, 0.0));
        }
        SceneKind::Prisoner => {
            humanoid(&mut actor, vec3(0.0, -0.3, 0.0), 0.9, rgb(0.5, 0.35, 0.5), rgb(0.8, 0.65, 0.55), 1.2);
            actor_pos = vec3(0.0, 0.0, BACK + 1.0);
            for x in [-0.8f32, 0.8] {
                mb.bx(vec3(x * 0.8, 1.3, BACK + 0.7), vec3(0.05, 0.05, 0.9), rgb(0.25, 0.25, 0.28));
                mb.bx(vec3(x, 1.6, BACK + 0.15), vec3(0.15, 0.3, 0.1), rgb(0.25, 0.25, 0.28));
            }
        }
        SceneKind::Merchant => {
            humanoid(&mut actor, Vec3::ZERO, 1.0, rgb(0.55, 0.42, 0.25), rgb(0.85, 0.7, 0.55), 0.0);
            actor_pos = centre + vec3(0.0, 0.0, -0.9);
            mb.bx(centre + vec3(0.0, 0.45, 0.2), vec3(2.0, 0.9, 0.7), p.wood);
            mb.bx(centre + vec3(0.0, 0.92, 0.2), vec3(2.2, 0.06, 0.8), rgb(0.5, 0.2, 0.2));
            for i in 0..5 {
                let c = [rgb(0.8, 0.3, 0.3), rgb(0.9, 0.8, 0.4), rgb(0.4, 0.6, 0.9), rgb(0.5, 0.8, 0.4), rgb(0.9, 0.6, 0.3)][i];
                mb.cube(centre + vec3(-0.8 + i as f32 * 0.4, 1.05, 0.2), vec3(0.18, 0.22, 0.18), c, 0.02, 0.0);
            }
            mb.cube(centre + vec3(1.2, 1.3, 0.3), vec3(0.2, 0.3, 0.2), rgb(1.0, 0.8, 0.4), 0.0, 1.0);
            lights.push(Light::new(centre + vec3(1.0, 1.6, 1.2), 5.0, vec3(1.0, 0.75, 0.4), if scene.count > 0 { 1.5 } else { 1.0 }, 0.6));
        }
        SceneKind::Stairs => {
            for i in 0..8 {
                let z = -6.0 - i as f32 * 0.6;
                mb.cube(vec3(0.0, -0.1 - i as f32 * 0.35, z), vec3(2.2, 0.3, 0.6), shade(p.trim, 1.0 - i as f32 * 0.08), 0.03, 0.0);
            }
            mb.quad([vec3(-1.2, 0.01, -5.7), vec3(1.2, 0.01, -5.7), vec3(1.2, 0.01, -11.0), vec3(-1.2, 0.01, -11.0)], rgb(0.0, 0.0, 0.0), 1.0);
            for i in 0..8 {
                let z = -6.0 - i as f32 * 0.6;
                mb.cube(vec3(0.0, -0.1 - i as f32 * 0.35, z), vec3(2.2, 0.3, 0.6), shade(p.trim, 0.8 - i as f32 * 0.09), 0.03, 0.0);
            }
            // shaft
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                mb.cube(vec3(2.2 + a.cos() * 0.7, 0.1, -3.0 + a.sin() * 0.7), vec3(0.35, 0.25, 0.35), p.trim, 0.05, 0.0);
            }
            mb.quad([vec3(1.7, 0.02, -2.5), vec3(2.7, 0.02, -2.5), vec3(2.7, 0.02, -3.5), vec3(1.7, 0.02, -3.5)], rgb(0.0, 0.0, 0.0), 1.0);
        }
        SceneKind::Shrine => {
            mb.cube(vec3(0.0, 1.8, BACK + 0.6), vec3(1.8, 3.6, 0.8), shade(p.wall, 0.7), 0.02, 0.0);
            humanoid(&mut mb, vec3(0.0, 0.9, BACK + 1.1), 0.9, rgb(0.6, 0.6, 0.62), rgb(0.65, 0.65, 0.67), 0.0);
            mb.bx(vec3(0.0, 0.45, BACK + 1.2), vec3(1.4, 0.9, 1.0), shade(p.trim, 1.1));
            mb.cube(vec3(0.0, 1.0, BACK + 1.7), vec3(0.25, 0.3, 0.25), rgb(0.95, 0.75, 0.25), 0.0, 0.5);
            for k in 0..9 {
                candle(&mut mb, vec3(-1.4 + k as f32 * 0.35, 0.0, BACK + 2.2 + (k % 2) as f32 * 0.3), 0.15 + (k % 3) as f32 * 0.12);
            }
            lights.truncate(3);
            lights.push(Light::new(vec3(0.0, 1.5, BACK + 3.5), 6.0, vec3(1.0, 0.75, 0.4), 1.4, 1.0));
        }
        SceneKind::Rubble => {
            for _ in 0..40 {
                let x = (mb.rng.f32() - 0.5) * 2.0 * W;
                let y = mb.rng.f32() * 2.5 * (1.0 - x.abs() / (W * 1.6));
                let z = -7.0 - mb.rng.f32() * 2.0;
                let s = 0.4 + mb.rng.f32() * 0.7;
                let c = mb.vary(p.wall, 0.3);
                mb.cube(vec3(x, y + s * 0.4, z), Vec3::splat(s), c, 0.25, 0.0);
            }
        }
        SceneKind::Library => {
            for side in [-1.0f32, 1.0] {
                for z in [-3.0f32, -5.5, -8.0] {
                    let x = side * (W - 0.8);
                    mb.bx(vec3(x, 1.4, z), vec3(0.6, 2.8, 2.0), shade(p.wood, 0.7));
                    for shelf in 0..4 {
                        let y = 0.4 + shelf as f32 * 0.65;
                        let mut zz = z - 0.9;
                        while zz < z + 0.9 {
                            let w = 0.08 + mb.rng.f32() * 0.1;
                            let h = 0.35 + mb.rng.f32() * 0.2;
                            let c = [rgb(0.55, 0.2, 0.2), rgb(0.2, 0.35, 0.5), rgb(0.3, 0.45, 0.25), rgb(0.6, 0.5, 0.3)][mb.rng.range(0, 3) as usize];
                            mb.bx(vec3(x - side * 0.32, y + h * 0.5, zz + w * 0.5), vec3(0.3, h, w), c);
                            zz += w + 0.01;
                        }
                    }
                }
            }
        }
        SceneKind::Dark => {
            lights.clear();
            for _ in 0..12 {
                let v = vec3((mb.rng.f32() - 0.5) * 6.0, mb.rng.f32() * 0.3, -3.0 - mb.rng.f32() * 8.0);
                mb.cube(v, Vec3::splat(0.05), rgb(0.95, 0.85, 0.5), 0.0, 1.0);
            }
            // dim, not black: the glittering things give off a faint glow
            lights.push(Light::new(vec3(0.0, 0.6, -6.0), 8.0, vec3(0.9, 0.8, 0.5), 0.5, 0.4));
            ambient *= 0.75;
        }
        SceneKind::SporeTunnel => {
            for _ in 0..60 {
                let v = vec3((actor.rng.f32() - 0.5) * 6.5, actor.rng.f32() * 3.5, (actor.rng.f32() - 0.5) * 12.0);
                let s = 0.05 + actor.rng.f32() * 0.04;
                actor.cube(v, Vec3::splat(s), rgb(0.6, 1.0, 0.85), 0.0, 1.0);
            }
            actor_pos = vec3(0.0, 0.0, -4.0);
            fog = vec3(0.06, 0.12, 0.11);
            fog_dist = 11.0;
        }
        SceneKind::Gate => {
            for x in [-2.4f32, 2.4] {
                for k in 0..6 {
                    mb.cube(vec3(x, 0.4 + k as f32 * 0.75, BACK + 0.8), vec3(1.3, 0.72, 1.3), shade(p.trim, 0.9), 0.05, 0.0);
                }
            }
            mb.cube(vec3(0.0, 4.5, BACK + 0.8), vec3(6.2, 0.9, 1.4), shade(p.trim, 0.8), 0.05, 0.0);
            for i in 0..9 {
                mb.bx(vec3(-1.6 + i as f32 * 0.4, 2.0, BACK + 0.6), vec3(0.1, 4.0, 0.1), rgb(0.15, 0.15, 0.17));
            }
            for k in 0..3 {
                mb.cube(vec3(-0.6 + k as f32 * 0.6, 4.5, BACK + 1.55), vec3(0.3, 0.3, 0.05), rgb(1.0, 0.5, 0.2), 0.0, 1.0);
            }
            if let Some(l) = scene.look {
                let big = scene.count > 0;
                if let Some((lp, lc)) = figure(&mut actor, l, big) {
                    lights.truncate(3);
                    lights.push(Light::new(lp + vec3(0.0, 0.0, -6.0), 5.0, lc, 1.4, 0.3));
                }
                actor_pos = vec3(0.0, 0.0, -6.0);
            }
        }
        SceneKind::Enemy => {
            if let Some(l) = scene.look {
                // foes stand close, filling the view; small beasts are scaled up
                actor_scale = match l {
                    Look::Beast => 1.7,
                    Look::Crawler => 1.3,
                    Look::Imp => 1.2,
                    _ => 1.0,
                };
                actor_pos = vec3(0.0, 0.0, if scene.count > 0 { -1.2 } else { 0.0 });
                if let Some((lp, lc)) = figure(&mut actor, l, scene.count > 0) {
                    lights.truncate(3);
                    lights.push(Light::new(lp * actor_scale + actor_pos, 4.5, lc, 1.3, 0.3));
                }
            } else {
                actor_pos = vec3(0.0, 0.0, -4.5);
            }
        }
        SceneKind::IceTomb => {
            // a figure frozen in a translucent block, lilies at its feet
            let at = vec3(-1.4, 0.0, -5.5);
            let hv = crate::state::Appearance::from_seed(scene.seed, scene.seed % 2 == 0);
            person(&mut mb, at + vec3(0.0, 0.05, 0.0), &hv, scene.seed % 2 == 0, 30, false);
            mb.cube(at + vec3(0.0, 1.0, 0.0), vec3(1.2, 2.1, 1.0), rgb(0.70, 0.88, 1.0), 0.08, 0.25);
            for i in 0..scene.count {
                let o = vec3(0.6 + i as f32 * 0.35, 0.0, 0.5 - (i % 2) as f32 * 0.3);
                mb.bx(at + o + vec3(0.0, 0.15, 0.0), vec3(0.04, 0.3, 0.04), rgb(0.3, 0.6, 0.4));
                mb.prism(at + o + vec3(0.0, 0.3, 0.0), 0.12, 0.02, 0.12, 5, rgb(0.85, 0.95, 1.0), 0.6);
            }
        }
        SceneKind::LavaFlow => {
            mb.quad([centre + vec3(-2.6, 0.05, 1.4), centre + vec3(2.6, 0.05, 1.4), centre + vec3(2.6, 0.05, -1.4), centre + vec3(-2.6, 0.05, -1.4)], rgb(1.0, 0.45, 0.1), 1.0);
            for _ in 0..7 {
                let x = (mb.rng.f32() - 0.5) * 4.6;
                let z = (mb.rng.f32() - 0.5) * 2.4;
                let s = 0.4 + mb.rng.f32() * 0.5;
                mb.cube(centre + vec3(x, 0.07, z), vec3(s, 0.08, s), rgb(0.12, 0.09, 0.09), 0.1, 0.0);
            }
            for i in 0..scene.count {
                let x = -1.5 + i as f32 * 1.0;
                mb.prism(centre + vec3(x, 0.05, (i % 2) as f32 * 0.6 - 0.3), 0.18, 0.0, 0.9, 4, rgb(0.14, 0.10, 0.20), 0.15);
            }
            lights.truncate(3);
            lights.push(Light::new(centre + vec3(0.0, 1.0, 0.0), 6.0, vec3(1.0, 0.45, 0.12), 1.6, 0.6));
        }
        SceneKind::TrapHall => {
            // carved floor plates leading to altars with idols
            for zi in 0..5 {
                for xi in 0..3 {
                    let c = if (xi + zi) % 2 == 0 { p.trim } else { shade(p.floor, 1.2) };
                    mb.cube(vec3(-1.1 + xi as f32 * 1.1, 0.03, -1.5 - zi as f32 * 1.1), vec3(1.0, 0.08, 1.0), c, 0.02, 0.0);
                }
            }
            for k in 0..2 {
                let x = -1.2 + k as f32 * 2.4;
                mb.cube(vec3(x, 0.5, -8.5), vec3(1.0, 1.0, 1.0), p.wall, 0.03, 0.0);
                if (k as u32) < scene.count {
                    mb.cube(vec3(x, 1.25, -8.5), vec3(0.35, 0.5, 0.3), rgb(0.35, 0.75, 0.45), 0.02, 0.2);
                    mb.cube(vec3(x, 1.4, -8.33), vec3(0.06, 0.06, 0.02), rgb(1.0, 0.85, 0.3), 0.0, 0.9);
                }
            }
            for i in 0..8 {
                let z = -1.5 - i as f32 * 0.9;
                for side in [-1.0f32, 1.0] {
                    mb.bx(vec3(side * (W - 0.02), 0.5, z), vec3(0.05, 0.08, 0.08), rgb(0.08, 0.06, 0.05));
                }
            }
        }
        SceneKind::Hall => {}
        SceneKind::Home => {
            lights = home_room(&mut mb, &scene.home, scene.count == 1);
            lights.truncate(4);
            ambient = vec3(0.42, 0.34, 0.30);
            fog = vec3(0.10, 0.07, 0.06);
            fog_dist = 26.0;
            let wide = if scene.home.level >= 3 { 1.2 } else { 0.0 };
            cam = vec3(0.0, 1.7 + wide * 0.3, 3.6 + wide);
            look = vec3(0.0, 1.15, -4.0);
            if scene.count == 1 {
                // the creator's close-up
                cam = vec3(0.0, 1.2, 2.7);
                look = vec3(0.0, 0.9, -0.6);
                lights.truncate(3);
                lights.push(Light::new(vec3(0.8, 1.8, 0.8), 4.0, vec3(1.0, 0.9, 0.75), 1.3, 0.0));
            }
        }
    }

    if !scene.lit {
        // the Drowned Vault without a torch: only the faintest glimmer
        for l in lights.iter_mut() {
            l.power *= 0.3;
        }
        ambient *= 0.5;
    }
    if biome == 2 && scene.lit && !matches!(scene.kind, SceneKind::Village | SceneKind::Title | SceneKind::Home) {
        // the player's own torch
        lights.truncate(3);
        lights.push(Light::new(cam + vec3(0.6, -0.3, -1.5), 7.0, vec3(1.0, 0.65, 0.3), 1.1, 1.0));
    }

    if scene.kind == SceneKind::Title {
        ambient += Vec3::splat(0.08);
    }
    // Overall exposure: a brighter, more readable look. Ambient is raised with a floor so no
    // surface goes pitch black, the fog takes on the realm's own tint instead of black, it sits
    // further back, and torches reach further.
    let base_amb = ambient;
    ambient = ambient * BRIGHT.0 + Vec3::splat(BRIGHT.1) * if scene.lit { 1.0 } else { 0.4 };
    if !matches!(scene.kind, SceneKind::Village) {
        fog = fog * 0.35 + base_amb * BRIGHT.2 * if scene.lit { 1.0 } else { 0.5 };
    }
    fog_dist *= BRIGHT.3;
    for l in lights.iter_mut() {
        l.radius *= 1.2;
        l.power *= BRIGHT.4;
    }

    SceneMesh { world: mb.finish(), actor: actor.finish(), actor_pos, actor_scale, lights, ambient, fog, fog_dist, cam, look }
}

// ------------------------------------------------------------------ renderer

pub struct Renderer {
    material: Material,
    target: Option<RenderTarget>,
    retired: Option<RenderTarget>,
    target_size: (u32, u32),
    built_for: u64,
    mesh: Option<SceneMesh>,
    time: f32,
}

impl Renderer {
    pub fn new() -> Self {
        let names = ["L0", "L1", "L2", "L3", "C0", "C1", "C2", "C3", "Ambient", "Fog", "Eye", "Flash"];
        let material = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                uniforms: names.iter().map(|n| UniformDesc::new(n, UniformType::Float4)).collect(),
                pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, ..Default::default() },
                ..Default::default()
            },
        )
        .expect("shader");
        Renderer { material, target: None, retired: None, target_size: (0, 0), built_for: u64::MAX, mesh: None, time: 0.0 }
    }

    /// Draw the scene into `view` (screen pixels). `pixel` is the size of one art pixel.
    pub fn draw(&mut self, scene: &Scene, view: Rect, pixel: f32, fx: &crate::game::Fx, dt: f32) {
        self.time += dt;
        let hv = &scene.home;
        let home_key = (hv.level as u64) << 40 ^ (hv.furn as u64) << 24 ^ hv.people.iter().fold(hv.n as u64, |a, p| a.wrapping_mul(131) ^ *p as u64) ^ hv.looks.iter().fold(0u64, |a, l| a.wrapping_mul(1_000_003) ^ [l.hair, l.hair_col, l.beard, l.outfit, l.outfit_col, l.hat, l.skin].iter().fold(0u64, |b, v| b * 8 + *v as u64)) ^ (scene.count as u64) << 20;
        let key = scene.seed ^ (scene.kind as u64) << 56 ^ (scene.lit as u64) << 60 ^ home_key;
        if key != self.built_for {
            self.mesh = Some(build(scene));
            self.built_for = key;
        }
        let w = ((view.w / pixel).round() as u32).max(16);
        let h = ((view.h / pixel).round() as u32).max(16);
        if self.target.is_none() || self.target_size != (w, h) {
            let t = render_target_ex(w, h, RenderTargetParams { sample_count: 1, depth: true });
            t.texture.set_filter(FilterMode::Nearest);
            // keep the old target alive a little longer: draws queued this frame may still use it
            self.retired = self.target.replace(t);
            self.target_size = (w, h);
        }
        let target = self.target.clone().unwrap();
        let m = self.mesh.as_ref().unwrap();
        let t = self.time;
        let sway = vec3((t * 0.4).sin() * 0.08, (t * 0.9).sin() * 0.03, 0.0);
        let shake = if fx.hurt > 0.0 { vec3((t * 70.0).sin(), (t * 53.0).cos(), 0.0) * fx.hurt * 0.08 } else { Vec3::ZERO };
        let eye = m.cam + sway + shake;
        set_camera(&Camera3D {
            position: eye,
            target: m.look + sway * 0.5,
            up: Vec3::Y,
            fovy: 1.0,
            aspect: Some(w as f32 / h as f32),
            render_target: Some(target.clone()),
            ..Default::default()
        });
        clear_background(Color::new(m.fog.x, m.fog.y, m.fog.z, 1.0));

        let mat = &self.material;
        for i in 0..4 {
            let (lp, lc) = match m.lights.get(i) {
                Some(l) => {
                    let fl = 1.0 - l.flicker * (0.12 * (t * 9.0 + i as f32 * 1.7).sin().abs() + 0.06 * (t * 23.0 + i as f32).sin());
                    (vec4(l.pos.x, l.pos.y, l.pos.z, l.radius), vec4(l.color.x, l.color.y, l.color.z, l.power * fl))
                }
                None => (vec4(0.0, -100.0, 0.0, 1.0), Vec4::ZERO),
            };
            mat.set_uniform(&format!("L{i}"), lp);
            mat.set_uniform(&format!("C{i}"), lc);
        }
        mat.set_uniform("Ambient", vec4(m.ambient.x, m.ambient.y, m.ambient.z, 0.0));
        mat.set_uniform("Fog", vec4(m.fog.x, m.fog.y, m.fog.z, m.fog_dist));
        mat.set_uniform("Eye", vec4(eye.x, eye.y, eye.z, 0.0));
        mat.set_uniform("Flash", Vec4::ZERO);
        gl_use_material(mat);
        for mesh in &m.world {
            draw_mesh(mesh);
        }
        // the actor (enemy, fruit, hive...) bobs, lunges and flashes
        let bob = (t * 2.0).sin() * 0.05;
        let lunge = fx.lunge * fx.lunge * 2.2;
        // a telegraphed attack: each kind has its own pose and glow, so it reads at a glance
        let (mut off, mut lean, mut turn, mut grow) = (Vec3::ZERO, 0.0, (t * 0.7).sin() * 0.08, 1.0);
        let mut glow = Vec4::ZERO;
        if scene.kind == crate::game::SceneKind::Enemy && fx.hit < 0.05 && fx.lunge < 0.05 {
            let pulse = 0.14 + 0.10 * (t * 5.0).sin();
            match fx.tell {
                1 => {
                    // heavy: rears up and back, swelling
                    off = vec3(0.0, 0.18 + 0.06 * (t * 3.0).sin(), -0.2);
                    lean = -0.18;
                    grow = 1.06;
                    glow = vec4(0.95, 0.25, 0.15, pulse);
                }
                2 => {
                    // quick: twitching, low and ready
                    off = vec3((t * 23.0).sin() * 0.05, -0.06, 0.0);
                    glow = vec4(1.0, 0.85, 0.25, pulse);
                }
                3 => {
                    // feint: weaving side to side
                    off = vec3((t * 2.4).sin() * 0.4, 0.0, 0.0);
                    turn = (t * 2.4).cos() * 0.35;
                    glow = vec4(0.45, 0.70, 1.0, pulse);
                }
                4 => {
                    // grab: leaning in, reaching for you
                    off = vec3(0.0, 0.0, 0.45 + (t * 4.0).sin() * 0.12);
                    lean = 0.2;
                    glow = vec4(0.45, 0.85, 0.35, pulse);
                }
                5 => {
                    // curse: rising, hovering
                    off = vec3(0.0, 0.32 + (t * 1.6).sin() * 0.1, 0.0);
                    turn = (t * 1.1).sin() * 0.5;
                    glow = vec4(0.70, 0.35, 0.95, pulse);
                }
                _ => {}
            }
        }
        let pos = m.actor_pos + vec3(0.0, bob, lunge) + off;
        mat.set_uniform("Flash", if fx.hit > 0.0 { vec4(1.0, 1.0, 1.0, fx.hit * 0.8) } else { glow });
        let gl = unsafe { get_internal_gl() };
        gl.quad_gl.push_model_matrix(
            Mat4::from_translation(pos) * Mat4::from_rotation_y(turn) * Mat4::from_rotation_x(lean) * Mat4::from_scale(Vec3::splat(m.actor_scale * grow)),
        );
        for mesh in &m.actor {
            draw_mesh(mesh);
        }
        gl.quad_gl.pop_model_matrix();
        gl_use_default_material();

        set_default_camera();
        draw_texture_ex(&target.texture, view.x, view.y, WHITE, DrawTextureParams { dest_size: Some(vec2(view.w, view.h)), flip_y: true, ..Default::default() });
        if fx.hurt > 0.0 {
            draw_rectangle(view.x, view.y, view.w, view.h, Color::new(0.8, 0.0, 0.0, fx.hurt * 0.35));
        }
    }
}
