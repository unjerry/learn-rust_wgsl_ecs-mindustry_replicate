// render.wgsl — 全屏渲染 world buffer
//
// 技巧：用一个覆盖全屏的大三角形（3顶点），避免两个三角形的 seam
//   顶点 0: (-1, -1)
//   顶点 1: ( 3, -1)   ← 超出屏幕右侧
//   顶点 2: (-1,  3)   ← 超出屏幕底部
// NDC 裁剪会把超出部分剪掉，只留下 [-1,1]×[-1,1] 的正方形
//
// Fragment shader 把屏幕像素坐标映射到 grid 格子坐标，
// 读取 storage buffer，按 tile 类型着色。

struct RenderParams {
    grid_w:   u32,
    grid_h:   u32,
    screen_w: u32,
    screen_h: u32,
}

@group(0) @binding(0) var<storage, read> world:  array<u32>;
@group(0) @binding(1) var<uniform>       params: RenderParams;

// ——— Vertex shader ———

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    return vec4<f32>(positions[vi], 0.0, 1.0);
}

// ——— Fragment shader ———

@fragment
fn fs_main(@builtin(position) frag_pos: vec4<f32>) -> @location(0) vec4<f32> {
    // 屏幕像素 → grid 格子（整数坐标）
    let cx = u32(frag_pos.x * f32(params.grid_w) / f32(params.screen_w));
    let cy = u32(frag_pos.y * f32(params.grid_h) / f32(params.screen_h));

    if cx >= params.grid_w || cy >= params.grid_h {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    let tile = world[cy * params.grid_w + cx];
    let alive = tile & 1u;

    // 后续扩展：根据 tile 类型选色（传送带/工厂等）
    // 目前只有 Conway 的两种状态
    if alive == 1u {
        return vec4<f32>(0.18, 0.88, 0.42, 1.0);   // 亮绿 — 存活
    }
    return vec4<f32>(0.04, 0.04, 0.07, 1.0);        // 深暗 — 死亡
}
