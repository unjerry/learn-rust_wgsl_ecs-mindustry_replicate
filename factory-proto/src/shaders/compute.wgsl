// compute.wgsl — Conway 生命游戏 compute shader
//
// 数据结构（对应 report §Definitions 地图图块编码）：
//   每个格子 = 1 个 u32
//   bit 0 = 存活状态（0=死，1=活）
//   高位 bits 留给后续扩展（传送带方向、物品类型等）
//
// Ping-pong 模式：
//   src  = 当前帧状态（只读）
//   dst  = 下一帧状态（只写）
//   每帧结束后 CPU 侧交换 src/dst 绑定

struct Params {
    width:  u32,
    height: u32,
}

@group(0) @binding(0) var<storage, read>       src:    array<u32>;
@group(0) @binding(1) var<storage, read_write> dst:    array<u32>;
@group(0) @binding(2) var<uniform>             params: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    let W = params.width;
    let H = params.height;

    // 越界保护（当 grid 尺寸不是 16 的倍数时需要）
    if x >= W || y >= H { return; }

    let alive = src[y * W + x] & 1u;

    // 统计 8 邻居中存活数（环形边界）
    var n: u32 = 0u;
    for (var dy: i32 = -1; dy <= 1; dy++) {
        for (var dx: i32 = -1; dx <= 1; dx++) {
            if dx == 0 && dy == 0 { continue; }
            // 环形取模：加上 W/H 避免负数取模
            let nx = u32((i32(x) + dx + i32(W)) % i32(W));
            let ny = u32((i32(y) + dy + i32(H)) % i32(H));
            n += src[ny * W + nx] & 1u;
        }
    }

    // Conway 规则：
    //   存活：邻居 2 或 3 → 继续存活
    //   死亡：邻居恰好 3 → 复活
    //   其余：死亡
    var next: u32 = 0u;
    if alive == 1u {
        if n == 2u || n == 3u { next = 1u; }
    } else {
        if n == 3u { next = 1u; }
    }

    // 保留高位 bits（未来存传送带方向等数据），只更新 bit 0
    dst[y * W + x] = (src[y * W + x] & ~1u) | next;
}
