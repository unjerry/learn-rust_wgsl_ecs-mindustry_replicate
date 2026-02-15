// app.rs — winit 0.30 事件循环 + egui UI
//
// winit 0.30 换用了 ApplicationHandler trait（不再是旧的闭包 run() 方式）
// 关键点：
//   resumed()      — 首次可以创建窗口的时机（Android/iOS 生命周期）
//   window_event() — 键盘/鼠标/resize/redraw 等事件
//   about_to_wait()— 事件队列清空后触发，在此请求下一帧 redraw

use std::sync::Arc;
use std::time::Instant;

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, KeyEvent, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use crate::sim::{self, ConwaySim};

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
                        .with_title("Compudustry — Conway's Game of Life")
                        .with_inner_size(LogicalSize::new(1000u32, 800u32)),
                )
                .expect("创建窗口失败"),
        );

        self.state = Some(AppState::new(window, event_loop));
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

        // 先让 egui 处理事件
        let egui_response = s.egui_state.on_window_event(&s.window, &event);

        match event {
            // ── 退出 ──────────────────────────────────────────────
            WindowEvent::CloseRequested => event_loop.exit(),

            // ── 键盘（仅当 egui 未消费时处理）─────────────────────
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } if !egui_response.consumed => match key {
                KeyCode::Space => {
                    s.paused ^= true;
                    log::info!("{}", if s.paused { "暂停" } else { "继续" });
                }
                KeyCode::KeyR => {
                    s.sim.reset(&s.device, &s.queue);
                    s.generation = 0;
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
                s.redraw();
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

    // egui
    egui_ctx:       egui::Context,
    egui_state:     egui_winit::State,
    egui_renderer:  egui_wgpu::Renderer,

    // UI 状态
    sim_speed:      f32,
    generation:     u64,
    last_frame:     Instant,
    fps:            f64,
}

impl AppState {
    fn new(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Self {
        pollster::block_on(Self::init(window, event_loop))
    }

    async fn init(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Self {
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

        // ── egui 初始化 ──────────────────────────────────────────
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None, // theme
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            format,
            None,  // depth format
            1,     // msaa samples
            false, // dithering
        );

        Self {
            window,
            device,
            queue,
            surface,
            surface_config,
            sim,
            paused: false,
            egui_ctx,
            egui_state,
            egui_renderer,
            sim_speed: 1.0,
            generation: 0,
            last_frame: Instant::now(),
            fps: 0.0,
        }
    }

    fn redraw(&mut self) {
        // ── FPS 计算 ─────────────────────────────────────────────
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;
        // 指数平滑
        self.fps = self.fps * 0.9 + (1.0 / dt.max(0.001)) * 0.1;

        // ── Compute pass（模拟步进）──────────────────────────────
        if !self.paused {
            // sim_speed 控制每帧执行多少步
            let steps = self.sim_speed.round().max(0.0) as u32;
            for _ in 0..steps {
                self.sim.step(&self.device, &self.queue);
                self.generation += 1;
            }
        }

        // ── 获取 surface texture ─────────────────────────────────
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.surface_config);
                return;
            }
            Err(e) => {
                log::error!("surface 错误: {e}");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let width = self.surface_config.width;
        let height = self.surface_config.height;

        // ── egui: 构建 UI ────────────────────────────────────────
        let raw_input = self.egui_state.take_egui_input(&self.window);

        // 提取 UI 需要读/写的状态（避免在闭包中借用 self）
        let mut paused = self.paused;
        let mut sim_speed = self.sim_speed;
        let mut do_reset = false;
        let generation = self.generation;
        let fps = self.fps;

        let egui_ctx = self.egui_ctx.clone(); // Context 内部是 Arc，clone 很廉价
        let full_output = egui_ctx.run(raw_input, |ctx| {
            egui::SidePanel::left("control_panel")
                .default_width(180.0)
                .show(ctx, |ui| {
                    ui.heading("控制面板");
                    ui.separator();

                    // ── 暂停 / 继续 ─────────────────────────────
                    if ui
                        .button(if paused { "▶ 继续" } else { "⏸ 暂停" })
                        .clicked()
                    {
                        paused ^= true;
                    }

                    ui.add_space(8.0);

                    // ── 速度滑块 ─────────────────────────────────
                    ui.label("模拟速度");
                    ui.add(egui::Slider::new(&mut sim_speed, 0.0..=10.0).step_by(1.0));

                    ui.add_space(8.0);

                    // ── 重置 ─────────────────────────────────────
                    if ui.button("重置").clicked() {
                        do_reset = true;
                    }

                    ui.separator();

                    // ── 信息显示 ─────────────────────────────────
                    ui.label(format!("网格: {}×{}", sim::GRID_W, sim::GRID_H));
                    ui.label(format!("代数: {}", generation));
                    ui.label(format!("FPS: {:.0}", fps));

                    ui.separator();
                    ui.small("快捷键:");
                    ui.small("  Space  暂停/继续");
                    ui.small("  R      重置");
                    ui.small("  Esc    退出");
                });
        });

        // 写回 UI 状态
        self.paused = paused;
        self.sim_speed = sim_speed;
        if do_reset {
            self.sim.reset(&self.device, &self.queue);
            self.generation = 0;
        }

        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);

        let clipped_primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: full_output.pixels_per_point,
        };

        // ── 更新 egui 纹理 ──────────────────────────────────────
        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, image_delta);
        }

        // ── 编码渲染命令 ─────────────────────────────────────────
        let mut encoder = self
            .device
            .create_command_encoder(&Default::default());

        // 更新 egui buffers
        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &clipped_primitives,
            &screen_descriptor,
        );

        // 1) Conway render pass（Clear → Store）
        self.sim.render(&mut encoder, &self.queue, &view, width, height);

        // 2) egui render pass（Load → Store，叠加在 Conway 之上）
        {
            let mut render_pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui_render"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load:  wgpu::LoadOp::Load, // 保留 Conway 画面
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime(); // egui-wgpu 需要 RenderPass<'static>
            self.egui_renderer
                .render(&mut render_pass, &clipped_primitives, &screen_descriptor);
        }

        // ── 提交 & 呈现 ─────────────────────────────────────────
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();

        // ── 释放 egui 纹理 ──────────────────────────────────────
        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
    }

}
