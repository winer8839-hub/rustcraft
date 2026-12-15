// Запуск на ПК для отладки: cargo run --example desktop
// Мышь эмулирует палец: левая половина окна - джойстик, правая - камера.
fn main() {
    env_logger::init();
    let event_loop = winit::event_loop::EventLoop::new().unwrap();
    rustcraft::run(event_loop);
}
