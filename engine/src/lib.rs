//! RustCraft - ядро. Точки входа: `run` (ПК) и `android_main` (Android).
mod camera;
mod hud;
mod input;
mod renderer;
mod world;

use glam::Vec3;
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

static LOG_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Запись диагностики: в logcat и в файл info.log (его показывает лаунчер).
pub(crate) fn note(s: &str) {
    log::info!("{s}");
    if let Some(d) = LOG_DIR.get() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("info.log")) {
            let _ = writeln!(f, "{s}");
        }
    }
}

/// Маркер выбранного бэкенда: "<имя>:trying" (запуск начат) или "<имя>:ok" (кадры рисуются).
/// Если остался "trying" - прошлый запуск упал нативно (драйвер), и бэкенд меняется.
pub(crate) fn state_read() -> Option<String> {
    LOG_DIR.get().and_then(|d| std::fs::read_to_string(d.join("backend.txt")).ok())
}

pub(crate) fn state_write(s: &str) {
    if let Some(d) = LOG_DIR.get() {
        let _ = std::fs::write(d.join("backend.txt"), s);
    }
}

/// Логгер: предупреждения/ошибки и сообщения wgpu пишутся в info.log, чтобы лаунчер показал их на экране.
struct FileLogger;

impl log::Log for FileLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        if r.level() <= log::Level::Warn || r.target().starts_with("wgpu") {
            if let Some(d) = LOG_DIR.get() {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("info.log")) {
                    let _ = writeln!(f, "[{} {}] {}", r.level(), r.target(), r.args());
                }
            }
        }
    }
    fn flush(&self) {}
}

fn write_crash(s: &str) {
    log::error!("{s}");
    if let Some(d) = LOG_DIR.get() {
        let _ = std::fs::write(d.join("crash.log"), s);
    }
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| write_crash(&format!("PANIC: {info}"))));
}

const MOVE_SPEED: f32 = 9.0;
const MOUSE_ID: u64 = u64::MAX;

struct Game {
    window: Option<Arc<Window>>,
    gfx: Option<renderer::Renderer>,
    cam: camera::Camera,
    input: input::Input,
    fps: hud::FpsCounter,
    last: Instant,
    ok_frames: u32,
    mouse: (f32, f32),
}

impl Game {
    fn new() -> Self {
        Self {
            window: None,
            gfx: None,
            cam: camera::Camera::new(),
            input: input::Input::new(),
            fps: hud::FpsCounter::new(),
            last: Instant::now(),
            ok_frames: 0,
            mouse: (0.0, 0.0),
        }
    }

    fn set_size(&mut self, s: PhysicalSize<u32>) {
        self.input.w = s.width.max(1) as f32;
        self.input.h = s.height.max(1) as f32;
        if let Some(g) = self.gfx.as_mut() {
            g.resize(s.width, s.height);
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;

        let (dyaw, dpitch) = self.input.take_look();
        self.cam.rotate(dyaw, dpitch);
        let m = self.input.move_axis();
        let mut vel = self.cam.forward_flat() * m.y + self.cam.right() * m.x;
        if self.input.held(input::Role::Up) {
            vel += Vec3::Y;
        }
        if self.input.held(input::Role::Down) {
            vel -= Vec3::Y;
        }
        self.cam.pos += vel * MOVE_SPEED * dt;
        self.fps.tick(dt);

        let hud = hud::build(&self.input, self.fps.fps);
        if let Some(g) = self.gfx.as_mut() {
            match g.render(&self.cam, &hud) {
                Ok(()) => {
                    self.ok_frames += 1;
                    if self.ok_frames == 1 {
                        note("первый кадр нарисован");
                    }
                    if self.ok_frames == 60 {
                        state_write(&format!("{}:ok", g.backend));
                        note("60 кадров без сбоев");
                    }
                }
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => g.reconfigure(),
                Err(wgpu::SurfaceError::OutOfMemory) => event_loop.exit(),
                Err(e) => log::warn!("render: {e:?}"),
            }
        }
    }
}

impl ApplicationHandler for Game {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        note("событие: resumed");
        if self.gfx.is_some() {
            return;
        }
        let window = Arc::new(
            event_loop
                .create_window(Window::default_attributes().with_title("RustCraft"))
                .expect("window"),
        );
        match renderer::Renderer::new(window.clone()) {
            Ok(r) => self.gfx = Some(r),
            Err(e) => {
                write_crash(&format!("Не удалось запустить графику:\n{e}"));
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window.clone());
        self.set_size(window.inner_size());
        self.last = Instant::now();
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        note("событие: suspended");
        // Android уничтожает поверхность при сворачивании: освобождаем GPU-ресурсы.
        self.gfx = None;
        self.window = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                note("событие: CloseRequested");
                event_loop.exit()
            }
            WindowEvent::Destroyed => note("событие: Destroyed"),
            WindowEvent::Resized(s) => {
                note(&format!("событие: Resized {}x{}", s.width, s.height));
                self.set_size(s)
            }
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    TouchPhase::Started => input::Phase::Start,
                    TouchPhase::Moved => input::Phase::Move,
                    TouchPhase::Ended | TouchPhase::Cancelled => input::Phase::End,
                };
                self.input.touch(t.id, phase, t.location.x as f32, t.location.y as f32);
            }
            // Мышь эмулирует палец (для отладки на ПК).
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as f32, position.y as f32);
                self.input.touch(MOUSE_ID, input::Phase::Move, self.mouse.0, self.mouse.1);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let phase = if state == ElementState::Pressed { input::Phase::Start } else { input::Phase::End };
                self.input.touch(MOUSE_ID, phase, self.mouse.0, self.mouse.1);
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

pub fn run(event_loop: EventLoop<()>) {
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut game = Game::new();
    event_loop.run_app(&mut game).expect("event loop");
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    if let Some(dir) = app.internal_data_path() {
        let _ = std::fs::remove_file(dir.join("crash.log"));
        if std::fs::metadata(dir.join("info.log")).map(|m| m.len() > 20_000).unwrap_or(false) {
            let _ = std::fs::remove_file(dir.join("info.log"));
        }
        let _ = LOG_DIR.set(dir);
    }
    let _ = log::set_logger(&FileLogger);
    log::set_max_level(log::LevelFilter::Info);
    install_panic_hook();
    note("=== новый запуск ===");
    let event_loop = match EventLoop::builder().with_android_app(app).build() {
        Ok(l) => l,
        Err(e) => {
            write_crash(&format!("Не удалось создать event loop: {e}"));
            std::process::exit(1);
        }
    };
    run(event_loop);
    note("игра завершена, процесс закрывается");
    // winit не умеет пересоздавать цикл событий в том же процессе: завершаем процесс игры.
    std::process::exit(0);
}
