// main.rs — Compudustry 计算工厂
//
// 1D 阶段入口：纯文本模拟，验证数值系统
//
// 当前示例：还原 report 中的 Endfield 精炼机例子
//   精炼机：每 2 秒消耗 1 源矿 → 产出 1 晶体外壳
//   In  = {"源矿":     10}  (l=0, u=50)
//   Out = {"晶体外壳":  0}  (l=0, u=50)

mod recipe;
mod resource;
mod unit;
mod world;

use recipe::Recipe;
use resource::Slot;
use unit::ProductionUnit;
use world::World;

fn main() {
    println!("=== Compudustry 计算工厂 — 1D 模拟 ===\n");

    // ----- 构建精炼机（对应 report §1.1.1）-----
    let refinery_recipe = Recipe::new(2.0)   // 生产周期 2 秒
        .delta("源矿", -1.0)                  // 消耗 1 源矿
        .delta("晶体外壳", 1.0);              // 产出 1 晶体外壳

    let mut refinery = ProductionUnit::new("精炼机");
    refinery.inventory.add_slot("源矿",    Slot::item(10.0, 50.0));
    refinery.inventory.add_slot("晶体外壳", Slot::item(0.0,  50.0));
    let refinery = refinery.with_recipe(refinery_recipe);

    // ----- 构建世界，放入精炼机 -----
    let mut world = World::new();
    let refinery_idx = world.add_unit(refinery);

    // ----- 模拟 24 秒（dt = 0.5s）-----
    println!("{:<8} {:<10} {:<10} {:<12}", "时间(s)", "源矿", "晶体外壳", "生产次数");
    println!("{}", "-".repeat(44));

    let dt = 0.5_f64;
    let total = 24.0_f64;
    let steps = (total / dt).round() as usize;

    print_state(&world, refinery_idx, 0.0);

    for _ in 0..steps {
        world.tick(dt);
        // 每 2 秒打印一次（每 4 步）
        if world.tick_count % 4 == 0 {
            print_state(&world, refinery_idx, world.elapsed);
        }
    }

    println!("\n模拟结束：共运行 {:.1}s，tick {} 次", world.elapsed, world.tick_count);
}

fn print_state(world: &World, idx: usize, t: f64) {
    let unit = world.get_unit(idx).unwrap();
    println!(
        "{:<8.1} {:<10.0} {:<10.0} {:<12}",
        t,
        unit.inventory.get("源矿").unwrap_or(0.0),
        unit.inventory.get("晶体外壳").unwrap_or(0.0),
        unit.total_produced,
    );
}
