// sim.rs — Conway 模拟的 GPU 资源管理
//
// 核心概念：Ping-pong buffer
//   buffers[0] = buffer A
//   buffers[1] = buffer B
//   current    = 当前"最新状态"在哪个 buffer（0 或 1）
//
//   每次 step()：
//     compute 读 buffers[current] → 写 buffers[1-current]
//     然后 current ^= 1（翻转）
//   render() 读 buffers[current]（即刚写好的那个）

use wgpu::util::DeviceExt;

// Grid 尺寸（必须是 workgroup_size=16 的倍数）
pub const GRID_W: u32 = 256;
pub const GRID_H: u32 = 256;

pub struct ConwaySim {
    buffers:              [wgpu::Buffer; 2],
    current:              usize,

    compute_pipeline:     wgpu::ComputePipeline,
    compute_bind_groups:  [wgpu::BindGroup; 2],  // [A→B, B→A]

    render_pipeline:      wgpu::RenderPipeline,
    render_bind_groups:   [wgpu::BindGroup; 2],  // [read A, read B]

    render_params_buf:    wgpu::Buffer,
}

impl ConwaySim {
    pub fn new(
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        // ── 初始状态（随机）─────────────────────────────────────
        let initial = random_grid();

        // ── 创建两个 ping-pong storage buffer ───────────────────
        let buf_a = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:    Some("buf_a"),
            contents: bytemuck::cast_slice(&initial),
            usage:    wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let buf_b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:    Some("buf_b"),
            contents: bytemuck::cast_slice(&initial),
            usage:    wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });

        // ── Compute uniform：grid 尺寸 ──────────────────────────
        let compute_params: [u32; 2] = [GRID_W, GRID_H];
        let compute_params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:    Some("compute_params"),
            contents: bytemuck::cast_slice(&compute_params),
            usage:    wgpu::BufferUsages::UNIFORM,
        });

        // ── Render uniform：grid + screen 尺寸（每帧更新）──────
        let render_params: [u32; 4] = [GRID_W, GRID_H, 800, 800];
        let render_params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:    Some("render_params"),
            contents: bytemuck::cast_slice(&render_params),
            usage:    wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // ── Compute bind group layout ────────────────────────────
        //   binding 0: src  (storage read-only)
        //   binding 1: dst  (storage read-write)
        //   binding 2: params (uniform)
        let compute_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label:   Some("compute_bgl"),
            entries: &[
                storage_entry(0, wgpu::ShaderStages::COMPUTE, true),
                storage_entry(1, wgpu::ShaderStages::COMPUTE, false),
                uniform_entry(2, wgpu::ShaderStages::COMPUTE),
            ],
        });

        let compute_bg_ab = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("compute_bg_ab"),
            layout:  &compute_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf_a.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: buf_b.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: compute_params_buf.as_entire_binding() },
            ],
        });
        let compute_bg_ba = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("compute_bg_ba"),
            layout:  &compute_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf_b.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: buf_a.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: compute_params_buf.as_entire_binding() },
            ],
        });

        // ── Compute pipeline ─────────────────────────────────────
        let compute_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label:  Some("compute_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/compute.wgsl").into()),
        });
        let compute_pl = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label:               Some("compute_pipeline"),
            layout:              Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label:                Some("compute_pl_layout"),
                bind_group_layouts:   &[&compute_bgl],
                push_constant_ranges: &[],
            })),
            module:              &compute_shader,
            entry_point:         Some("main"),
            compilation_options: Default::default(),
            cache:               None,
        });

        // ── Render bind group layout ─────────────────────────────
        //   binding 0: world (storage read-only, fragment)
        //   binding 1: params (uniform, fragment)
        let render_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label:   Some("render_bgl"),
            entries: &[
                storage_entry(0, wgpu::ShaderStages::FRAGMENT, true),
                uniform_entry(1, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        let render_bg_a = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("render_bg_a"),
            layout:  &render_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf_a.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: render_params_buf.as_entire_binding() },
            ],
        });
        let render_bg_b = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("render_bg_b"),
            layout:  &render_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf_b.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: render_params_buf.as_entire_binding() },
            ],
        });

        // ── Render pipeline ──────────────────────────────────────
        let render_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label:  Some("render_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/render.wgsl").into()),
        });
        let render_pl = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label:  Some("render_pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label:                Some("render_pl_layout"),
                bind_group_layouts:   &[&render_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module:              &render_shader,
                entry_point:         Some("vs_main"),
                buffers:             &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module:              &render_shader,
                entry_point:         Some("fs_main"),
                targets:             &[Some(wgpu::ColorTargetState {
                    format:     surface_format,
                    blend:      Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive:    wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample:   wgpu::MultisampleState::default(),
            multiview:     None,
            cache:         None,
        });

        Self {
            buffers:             [buf_a, buf_b],
            current:             0,
            compute_pipeline:    compute_pl,
            compute_bind_groups: [compute_bg_ab, compute_bg_ba],
            render_pipeline:     render_pl,
            render_bind_groups:  [render_bg_a, render_bg_b],
            render_params_buf,
        }
    }

    /// 执行一步 Conway 模拟（dispatch compute shader）
    pub fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label:            Some("conway_step"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.compute_pipeline);
            // current=0 → 使用 bg[0]=A→B；current=1 → 使用 bg[1]=B→A
            pass.set_bind_group(0, &self.compute_bind_groups[self.current], &[]);
            let gx = (GRID_W + 15) / 16;
            let gy = (GRID_H + 15) / 16;
            pass.dispatch_workgroups(gx, gy, 1);
        }
        queue.submit(std::iter::once(encoder.finish()));
        // 翻转：写好的那个变成下次渲染读取的 current
        self.current ^= 1;
    }

    /// 渲染当前状态到 surface texture view
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue:  &wgpu::Queue,
        view:   &wgpu::TextureView,
        screen_w: u32,
        screen_h: u32,
    ) {
        // 更新 render uniform（屏幕尺寸可能随窗口 resize 变化）
        let params: [u32; 4] = [GRID_W, GRID_H, screen_w, screen_h];
        queue.write_buffer(&self.render_params_buf, 0, bytemuck::cast_slice(&params));

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("conway_render"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes:         None,
                occlusion_query_set:      None,
            });
            pass.set_pipeline(&self.render_pipeline);
            // 渲染 current buffer（step() 已经指向最新状态）
            pass.set_bind_group(0, &self.render_bind_groups[self.current], &[]);
            pass.draw(0..3, 0..1);  // 全屏三角形，3 个顶点，1 个实例
        }
        queue.submit(std::iter::once(encoder.finish()));
    }

    /// 重置为新的随机状态
    pub fn reset(&mut self, _device: &wgpu::Device, queue: &wgpu::Queue) {
        let data = random_grid();
        queue.write_buffer(&self.buffers[0], 0, bytemuck::cast_slice(&data));
        queue.write_buffer(&self.buffers[1], 0, bytemuck::cast_slice(&data));
        self.current = 0;
    }
}

// ── 辅助函数 ────────────────────────────────────────────────────────────────

fn storage_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size:   None,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size:   None,
        },
        count: None,
    }
}

/// 生成随机初始状态（约 33% 存活）—— 用 LCG 避免引入 rand 依赖
fn random_grid() -> Vec<u32> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();

    let mut s = seed;
    let mut lcg = move || -> u32 {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s
    };

    (0..(GRID_W * GRID_H) as usize)
        .map(|_| (lcg() % 3 == 0) as u32)  // ~33% 存活
        .collect()
}
