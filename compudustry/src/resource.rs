// resource.rs
//
// 对应 report 中的数学结构：
//   Slot  ←→  A_{l,u} = { x ∈ ℝ | l ≤ x ≤ u }
//   ℤ slot：lower=0, upper=N, value 语义上是整数（f64 存储，guard 不会有精度问题）
//   ℝ slot：用于电力等连续量，每 tick 按 x += v*dt 更新

use std::collections::HashMap;

/// 一个有界库存格子：x ∈ [lower, upper]
#[derive(Debug, Clone)]
pub struct Slot {
    pub value: f64,
    pub lower: f64,
    pub upper: f64,
}

impl Slot {
    pub fn new(value: f64, lower: f64, upper: f64) -> Self {
        assert!(
            lower <= value && value <= upper,
            "初始值 {} 超出范围 [{}, {}]",
            value, lower, upper
        );
        Self { value, lower, upper }
    }

    /// 整数物品快捷构造，范围 [0, capacity]
    pub fn item(value: f64, capacity: f64) -> Self {
        Self::new(value, 0.0, capacity)
    }

    /// 检查 guard：施加 delta 后仍在 [lower, upper] 内
    pub fn can_apply(&self, delta: f64) -> bool {
        let next = self.value + delta;
        next >= self.lower && next <= self.upper
    }

    /// 施加 delta（调用前请先 can_apply）
    pub fn apply(&mut self, delta: f64) {
        self.value += delta;
    }

    pub fn is_full(&self) -> bool {
        self.value >= self.upper
    }

    pub fn is_empty(&self) -> bool {
        self.value <= self.lower
    }
}

/// Inventory：item_key → Slot 的映射（自由模的离散近似）
#[derive(Debug, Clone, Default)]
pub struct Inventory {
    pub slots: HashMap<String, Slot>,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_slot(&mut self, name: impl Into<String>, slot: Slot) -> &mut Self {
        self.slots.insert(name.into(), slot);
        self
    }

    pub fn get(&self, name: &str) -> Option<f64> {
        self.slots.get(name).map(|s| s.value)
    }

    pub fn get_slot(&self, name: &str) -> Option<&Slot> {
        self.slots.get(name)
    }

    pub fn get_slot_mut(&mut self, name: &str) -> Option<&mut Slot> {
        self.slots.get_mut(name)
    }
}
