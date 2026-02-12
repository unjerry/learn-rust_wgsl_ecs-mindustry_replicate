// recipe.rs
//
// 对应 report 中的偏函数：
//   f_{c,p} : A_{l,u} ⇀ A_{l,u}
//   f_{c,p}(x) = x - c + p  当 guard 成立
//              = 未定义      否则
//
// 扩展到多物品乘积空间（In × Out），
// 即 report 中的 f_in ⊗ f_out

use std::collections::HashMap;
use crate::resource::Inventory;

/// 配方 = 一组 delta：item_key → Δ（负数消耗，正数产出）
/// 对应 report 中的 {"源矿": -1, "晶体外壳": +1}
#[derive(Debug, Clone)]
pub struct Recipe {
    /// delta map：负 = 消耗，正 = 产出
    pub deltas: HashMap<String, f64>,
    /// 每次生产的周期（秒）
    pub period: f64,
}

impl Recipe {
    pub fn new(period: f64) -> Self {
        Self {
            deltas: HashMap::new(),
            period,
        }
    }

    /// 链式添加一个 delta
    pub fn delta(mut self, item: impl Into<String>, amount: f64) -> Self {
        self.deltas.insert(item.into(), amount);
        self
    }

    /// Guard 检查（偏函数的前置条件）
    /// 对 Inventory 中每个受影响的 slot 检查 can_apply(delta)
    pub fn can_apply(&self, inventory: &Inventory) -> bool {
        for (item, delta) in &self.deltas {
            match inventory.get_slot(item) {
                Some(slot) => {
                    if !slot.can_apply(*delta) {
                        return false;
                    }
                }
                None => {
                    // slot 不存在：若需要消耗则 guard 失败
                    if *delta < 0.0 {
                        return false;
                    }
                    // delta > 0 且没有 slot：忽略（该产出没有容器）
                }
            }
        }
        true
    }

    /// 应用配方（调用前请先 can_apply）
    pub fn apply(&self, inventory: &mut Inventory) {
        for (item, delta) in &self.deltas {
            if let Some(slot) = inventory.get_slot_mut(item) {
                slot.apply(*delta);
            }
        }
    }
}
