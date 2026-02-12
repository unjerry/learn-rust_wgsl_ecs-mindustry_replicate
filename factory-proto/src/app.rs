// app.rs — winit 0.30 事件循环
//
// winit 0.30 换用了 ApplicationHandler trait（不再是旧的闭包 run() 方式）
// 关键点：
//   resumed()      — 首次可以创建窗口的时机（Android/iOS 生命周期）
//   window_event() — 键盘/鼠标/resize/redraw 等事件
//   about_to_wait()— 事件队列清空后触发，在此请求下一帧 redraw

use std::sync::Arc;

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, KeyEvent, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use crate::sim::ConwaySim;

// ── 顶层 App ────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct App {
    state: Option<AppState>,
}

impl ApplicationHandler for App {
    /// 平台就绪（桌面端 = 程序启动时）
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return; // 防止重复初始化（移动端可能多次触发）
        }

        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Compudustry — Conway's Game of Life  [Space=暂停  R=重置  Esc=退出]")
                        .with_inner_size(LogicalSize::new(800u32, 800u32)),
                )
                .expect("创建窗口失败"),
        );

        self.state = Some(AppState::new(window));
        log::info!("初始化完成，开始模拟");
    }

    /// 键盘 / 鼠标 / Resize / Redraw 等窗口事件
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(s) = &mut self.state else { return };

        match event {
            // ── 退出 ──────────────────────────────────────────────
            WindowEvent::CloseRequested => event_loop.exit(),

            // ── 键盘 ──────────────────────────────────────────────
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match key {
                KeyCode::Space => {
                    s.paused ^= true;
                    log::info!("{}", if s.paused { "暂停" } else { "继续" });
                }
                KeyCode::KeyR => {
                    s.sim.reset(&s.device, &s.queue);
                    log::info!("重置");
                }
                KeyCode::Escape => event_loop.exit(),
                _ => {}
            },

            // ── 窗口缩放 ──────────────────────────────────────────
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    s.surface_config.width  = size.width;
                    s.surface_config.height = size.height;
                    s.surface.configure(&s.device, &s.surface_config);
                }
            }

            // ── 渲染帧 ────────────────────────────────────────────
            WindowEvent::RedrawRequested => {
                if !s.paused {
                    s.sim.step(&s.device, &s.queue);
                }

                let frame = match s.surface.get_current_texture() {
                    Ok(f) => f,
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        s.surface.configure(&s.device, &s.surface_config);
                        return;
                    }
                    Err(e) => {
                        log::error!("surface 错误: {e}");
                        return;
                    }
                };

                let view = frame.texture.create_view(&Default::default());
                s.sim.render(
                    &s.device,
                    &s.queue,
                    &view,
                    s.surface_config.width,
                    s.surface_config.height,
                );
                frame.present();
            }

            _ => {}
        }
    }

    /// 事件队列清空 → 请求下一帧（驱动连续渲染）
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(s) = &self.state {
            s.window.request_redraw();
        }
    }
}

// ── GPU 状态 ────────────────────────────────────────────────────────────────

struct AppState {
    window:         Arc<Window>,
    device:         wgpu::Device,
    queue:          wgpu::Queue,
    surface:        wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    sim:            ConwaySim,
    paused:         bool,
}

impl AppState {
    fn new(window: Arc<Window>) -> Self {
        pollster::block_on(Self::init(window))
    }

    async fn init(window: Arc<Window>) -> Self {
        // ── Instance（选择后端：Vulkan / DX12 / Metal）─────────
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        // ── Surface（绑定窗口，'static 要求 window 是 Arc）──────
        let surface = instance
            .create_surface(window.clone())
            .expect("创建 surface 失败");

        // ── Adapter（选显卡）────────────────────────────────────
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference:       wgpu::PowerPreference::HighPerformance,
                compatible_surface:     Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("找不到合适的 GPU adapter");

        log::info!("GPU: {}", adapter.get_info().name);

        // ── Device + Queue ───────────────────────────────────────
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label:              Some("device"),
                    required_features:  wgpu::Features::empty(),
                    required_limits:    wgpu::Limits::default(),
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("创建 device 失败");

        // ── Surface 格式 ─────────────────────────────────────────
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        // 优先选 sRGB 格式（颜色更准），否则取第一个可用格式
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage:                        wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width:                        size.width.max(1),
            height:                       size.height.max(1),
            present_mode:                 wgpu::PresentMode::AutoVsync,
            alpha_mode:                   caps.alpha_modes[0],
            view_formats:                 vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        // ── Conway GPU 模拟 ──────────────────────────────────────
        let sim = ConwaySim::new(&device, &queue, format);

        Self {
            window,
            device,
            queue,
            surface,
            surface_config,
            sim,
            paused: false,
        }
    }
}
