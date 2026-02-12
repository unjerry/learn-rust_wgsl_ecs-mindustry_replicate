// unit.rs
//
// ProductionUnit：持有 Inventory + Recipe + 计时器
// 对应 report 中的"精炼机"等生产建筑
//
// 每个 tick：progress += dt；当 progress >= period 时触发一次生产尝试

use crate::resource::Inventory;
use crate::recipe::Recipe;

/// 生产单元（精炼机、矿机、传送带节点……）
#[derive(Debug)]
pub struct ProductionUnit {
    pub name: String,
    pub inventory: Inventory,
    pub recipe: Option<Recipe>,
    /// 距下次生产还差多少秒（累积 dt）
    pub progress: f64,
    /// 统计：总共成功生产了多少次
    pub total_produced: u64,
}

impl ProductionUnit {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            inventory: Inventory::new(),
            recipe: None,
            progress: 0.0,
            total_produced: 0,
        }
    }

    pub fn with_recipe(mut self, recipe: Recipe) -> Self {
        self.recipe = Some(recipe);
        self
    }

    /// 推进 dt 秒，尝试触发生产
    pub fn tick(&mut self, dt: f64) {
        let Some(recipe) = &self.recipe else { return };

        self.progress += dt;

        // 一个 tick 内可能积累多个周期（dt 很大时）
        while self.progress >= recipe.period {
            self.progress -= recipe.period;
            let recipe = recipe.clone();
            if recipe.can_apply(&self.inventory) {
                recipe.apply(&mut self.inventory);
                self.total_produced += 1;
            } else {
                // guard 不满足，停止（不累积多余 progress）
                break;
            }
        }
    }
}
