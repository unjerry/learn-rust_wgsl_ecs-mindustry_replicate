use std::{i8, i32};

use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

fn main() {
    println!("Hello, world!");

    let x: i32 = i32::MAX;
    let y: i32 = i32::MIN;
    println!("i32 : {:?}", x);
    println!("i32 : {:b}", x);
    println!("i32 : {:?}", y);
    println!("i32 : {:b}", y);

    let x: i8 = i8::MAX;
    let y: i8 = i8::MIN;
    println!("i32 : {:?}", x);
    println!("i32 : {:08b}", x);
    println!("i32 : {:?}", y);
    println!("i32 : {:08b}", y);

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
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_none() {
            let attr = WindowAttributes::default()
                .with_title("hello window")
                .with_inner_size(PhysicalSize::new(1920, 1080));
            let window = event_loop.create_window(attr).unwrap();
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
            WindowEvent::CloseRequested => {
                println!("The close button was pressed; stopping");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                // Redraw the application.
                //
                // It's preferable for applications that do not render continuously to render in
                // this event rather than in AboutToWait, since rendering in here allows
                // the program to gracefully handle redraws requested by the OS.

                // Draw.

                // Queue a RedrawRequested event.
                //
                // You only need to call this if you've determined that you need to redraw in
                // applications which do not always need to. Applications that redraw continuously
                // can render here instead.
                self.window.as_ref().unwrap().request_redraw();
            }
            _ => (),
        }
    }
}
