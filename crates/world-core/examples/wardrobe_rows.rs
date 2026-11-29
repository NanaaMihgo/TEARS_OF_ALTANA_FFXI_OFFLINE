//! Gate S4a: print the wardrobe requirement rows (item id, label, equip slot,
//! authored, artifact chain/piece, weapon) that
//! `scripts/build-item-model-table.py` turns into the item → model table.
fn main() {
    for r in world_core::wardrobe::requirements().unwrap() {
        for s in world_core::loadout::Slot::ALL {
            if r.slots & (1 << s as u8) != 0 {
                let af = world_core::artifact_chains::tables()
                    .iter()
                    .find(|t| t.item == r.item)
                    .map(|t| format!("{:?}/{:?}", t.chain, t.piece))
                    .unwrap_or_default();
                let w = world_core::equipment::definition(r.item).is_some();
                println!(
                    "{}\t{}\t{:?}\t{}\t{}\t{}",
                    r.item as u32,
                    r.item.label(),
                    s,
                    r.authored,
                    af,
                    w
                );
            }
        }
    }
}
