// main.rs — Compudustry factory-proto 入口
//
// 操作说明：
//   Space   暂停 / 继续模拟
//   R       重置为新的随机状态
//   Esc     退出

mod app;
mod sim;

fn main() {
    // 启用日志（RUST_LOG=info 或 debug 查看详情）
    env_logger::init();

    let event_loop = winit::event_loop::EventLoop::new().expect("创建事件循环失败");

    // ControlFlow::Poll = 尽快处理事件（游戏循环模式）
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);

    event_loop
        .run_app(&mut app::App::default())
        .expect("事件循环异常退出");
}
