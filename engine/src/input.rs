//! Сенсорное управление в стиле Minecraft Bedrock:
//! плавающий джойстик слева, камера справа, кнопки вверх/вниз.
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Stick,
    Look,
    Up,
    Down,
}

struct Pointer {
    id: u64,
    role: Role,
    start: Vec2,
    pos: Vec2,
    last: Vec2,
}

pub struct Input {
    pub w: f32,
    pub h: f32,
    /// Чувствительность камеры, радиан на пиксель.
    pub sens: f32,
    pointers: Vec<Pointer>,
    look_delta: Vec2,
}

#[derive(Clone, Copy)]
pub struct Button {
    pub c: Vec2,
    pub r: f32,
}

impl Button {
    fn hit(&self, p: Vec2) -> bool {
        p.distance(self.c) <= self.r * 1.25
    }
}

pub enum Phase {
    Start,
    Move,
    End,
}

impl Input {
    pub fn new() -> Self {
        Self { w: 1.0, h: 1.0, sens: 0.0045, pointers: Vec::new(), look_delta: Vec2::ZERO }
    }

    /// Базовая единица интерфейса.
    pub fn unit(&self) -> f32 {
        self.w.min(self.h) / 10.0
    }

    pub fn stick_radius(&self) -> f32 {
        self.unit() * 1.4
    }

    pub fn default_stick_center(&self) -> Vec2 {
        Vec2::new(self.unit() * 2.4, self.h - self.unit() * 2.4)
    }

    pub fn up_button(&self) -> Button {
        Button { c: Vec2::new(self.w - self.unit() * 1.4, self.h - self.unit() * 3.3), r: self.unit() * 0.8 }
    }

    pub fn down_button(&self) -> Button {
        Button { c: Vec2::new(self.w - self.unit() * 1.4, self.h - self.unit() * 1.5), r: self.unit() * 0.8 }
    }

    pub fn touch(&mut self, id: u64, phase: Phase, x: f32, y: f32) {
        let p = Vec2::new(x, y);
        match phase {
            Phase::Start => {
                let role = if self.up_button().hit(p) {
                    Role::Up
                } else if self.down_button().hit(p) {
                    Role::Down
                } else if x < self.w * 0.45 && !self.pointers.iter().any(|q| q.role == Role::Stick) {
                    Role::Stick
                } else {
                    Role::Look
                };
                self.pointers.push(Pointer { id, role, start: p, pos: p, last: p });
            }
            Phase::Move => {
                if let Some(q) = self.pointers.iter_mut().find(|q| q.id == id) {
                    q.pos = p;
                    if q.role == Role::Look {
                        self.look_delta += p - q.last;
                        q.last = p;
                    }
                }
            }
            Phase::End => self.pointers.retain(|q| q.id != id),
        }
    }

    /// Движение: x - вправо, y - вперёд, длина не больше 1.
    pub fn move_axis(&self) -> Vec2 {
        match self.stick() {
            Some((start, pos)) => {
                let d = (pos - start) / self.stick_radius();
                let d = if d.length() > 1.0 { d.normalize() } else { d };
                Vec2::new(d.x, -d.y)
            }
            None => Vec2::ZERO,
        }
    }

    /// (центр базы, положение пальца)
    pub fn stick(&self) -> Option<(Vec2, Vec2)> {
        self.pointers.iter().find(|q| q.role == Role::Stick).map(|q| (q.start, q.pos))
    }

    pub fn held(&self, role: Role) -> bool {
        self.pointers.iter().any(|q| q.role == role)
    }

    /// Накопленный поворот камеры (yaw, pitch) в радианах; сбрасывается при чтении.
    pub fn take_look(&mut self) -> (f32, f32) {
        let d = self.look_delta * self.sens;
        self.look_delta = Vec2::ZERO;
        (d.x, -d.y)
    }
}
