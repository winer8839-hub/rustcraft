//! 2D-интерфейс: джойстик, кнопки, счётчик FPS (свой пиксельный шрифт 3x5).
use crate::input::{Input, Role};
use bytemuck::{Pod, Zeroable};
use glam::Vec2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

pub struct FpsCounter {
    frames: u32,
    acc: f32,
    pub fps: u32,
}

impl FpsCounter {
    pub fn new() -> Self {
        Self { frames: 0, acc: 0.0, fps: 0 }
    }
    pub fn tick(&mut self, dt: f32) {
        self.frames += 1;
        self.acc += dt;
        if self.acc >= 0.5 {
            self.fps = (self.frames as f32 / self.acc).round() as u32;
            self.frames = 0;
            self.acc = 0.0;
        }
    }
}

struct Painter(Vec<HudVertex>);

impl Painter {
    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, col: [f32; 4]) {
        for p in [a, b, c] {
            self.0.push(HudVertex { pos: p.to_array(), color: col });
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: [f32; 4]) {
        let (a, b, c, d) = (Vec2::new(x, y), Vec2::new(x + w, y), Vec2::new(x + w, y + h), Vec2::new(x, y + h));
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }
    fn circle(&mut self, c: Vec2, r: f32, col: [f32; 4]) {
        const N: usize = 28;
        for i in 0..N {
            let a0 = i as f32 / N as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / N as f32 * std::f32::consts::TAU;
            self.tri(c, c + Vec2::new(a0.cos(), a0.sin()) * r, c + Vec2::new(a1.cos(), a1.sin()) * r, col);
        }
    }
    fn glyph(&mut self, rows: [u8; 5], x: f32, y: f32, px: f32, col: [f32; 4]) {
        for (j, row) in rows.iter().enumerate() {
            for i in 0..3 {
                if row & (0b100 >> i) != 0 {
                    self.rect(x + i as f32 * px, y + j as f32 * px, px, px, col);
                }
            }
        }
    }
    fn text(&mut self, s: &str, x: f32, y: f32, px: f32, col: [f32; 4]) {
        let mut cx = x;
        for ch in s.chars() {
            if let Some(g) = font(ch) {
                self.glyph(g, cx, y, px, col);
            }
            cx += px * 4.0;
        }
    }
}

fn font(c: char) -> Option<[u8; 5]> {
    Some(match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' | 'S' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'F' => [7, 4, 7, 4, 4],
        'P' => [7, 5, 7, 4, 4],
        _ => return None,
    })
}

pub fn build(input: &Input, fps: u32) -> Vec<HudVertex> {
    let mut p = Painter(Vec::with_capacity(1024));
    let u = input.unit();
    let glass = [1.0, 1.0, 1.0, 0.18];
    let glass_hi = [1.0, 1.0, 1.0, 0.40];

    // FPS
    let px = (u * 0.09).max(2.0);
    p.rect(u * 0.2, u * 0.2, px * 4.0 * 8.0, px * 7.0, [0.0, 0.0, 0.0, 0.35]);
    p.text(&format!("FPS {}", fps), u * 0.2 + px, u * 0.2 + px, px, [1.0, 1.0, 1.0, 0.95]);

    // Джойстик (плавающий)
    let (base, knob) = match input.stick() {
        Some((s, k)) => {
            let d = k - s;
            let r = input.stick_radius();
            (s, if d.length() > r { s + d.normalize() * r } else { k })
        }
        None => (input.default_stick_center(), input.default_stick_center()),
    };
    p.circle(base, input.stick_radius(), glass);
    p.circle(knob, input.stick_radius() * 0.45, glass_hi);

    // Кнопки вверх / вниз
    for (b, role, up) in [(input.up_button(), Role::Up, true), (input.down_button(), Role::Down, false)] {
        p.circle(b.c, b.r, if input.held(role) { glass_hi } else { glass });
        let s = b.r * 0.45;
        let dir = if up { -1.0 } else { 1.0 };
        p.tri(
            b.c + Vec2::new(0.0, dir * s),
            b.c + Vec2::new(-s, -dir * s * 0.6),
            b.c + Vec2::new(s, -dir * s * 0.6),
            [1.0, 1.0, 1.0, 0.85],
        );
    }
    p.0
}
