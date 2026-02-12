// world.rs
//
// World：持有所有 ProductionUnit，驱动全局 tick
//
// 1D 阶段：world 就是一个 Vec<ProductionUnit>
// 后续 2D 阶段：会扩展为 tilemap + ECS，但 ProductionUnit 的接口保持不变

use crate::unit::ProductionUnit;

pub struct World {
    pub units: Vec<ProductionUnit>,
    /// 游戏已运行的总秒数
    pub elapsed: f64,
    /// 总 tick 次数
    pub tick_count: u64,
}

impl World {
    pub fn new() -> Self {
        Self {
            units: Vec::new(),
            elapsed: 0.0,
            tick_count: 0,
        }
    }

    pub fn add_unit(&mut self, unit: ProductionUnit) -> usize {
        let idx = self.units.len();
        self.units.push(unit);
        idx
    }

    /// 推进 dt 秒（驱动所有 unit）
    pub fn tick(&mut self, dt: f64) {
        self.elapsed += dt;
        self.tick_count += 1;
        for unit in &mut self.units {
            unit.tick(dt);
        }
    }

    pub fn get_unit(&self, idx: usize) -> Option<&ProductionUnit> {
        self.units.get(idx)
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}
