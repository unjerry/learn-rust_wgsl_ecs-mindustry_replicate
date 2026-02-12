use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

fn main() {
    let event_loop: EventLoop<()> = EventLoop::new().unwrap();
    let mut app = App::new();
    event_loop.run_app(&mut app).unwrap();
}

struct App {
    window: Option<Window>,
}
impl App {
    fn new() -> Self {
        Self { window: None }
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attr = WindowAttributes::default()
                .with_title("hello window")
                .with_inner_size(PhysicalSize::new(960, 540));
            let window = event_loop.create_window(attr).unwrap();

            // 画第一帧
            window.request_redraw();

            self.window = Some(window);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                // 未来这里 render()
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // 如果你想持续渲染（游戏循环），打开下面这段：
        // if let Some(w) = &self.window { w.request_redraw(); }
    }
}
