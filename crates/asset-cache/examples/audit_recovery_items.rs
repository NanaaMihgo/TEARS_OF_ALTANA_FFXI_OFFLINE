//! Bounded read-only owned usable item identity/metadata, no source writes.
fn main() -> Result<(), String> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    );
    let mut found = 0;
    for id in 4140..=4160 {
        let Ok(r) = formats::usable_item::UsableItemRecord::read_owned(&root, id) else {
            continue;
        };
        let name = String::from_utf8(r.name_bytes).map_err(|_| "Non-UTF8 item")?;
        if name.chars().any(char::is_control) {
            return Err("Unexpected item name controls".into());
        }
        if name.contains("Echo")
            || name.contains("Remedy")
            || name.contains("Antidote")
            || name.contains("Eye Drops")
        {
            println!(
                "owned item={} name={} metadata={:02x?} JP-present={}",
                id,
                name,
                r.metadata,
                !r.japanese_name_bytes.is_empty()
            );
            found += 1;
        }
    }
    if found == 0 {
        return Err("No bounded recovery item candidates".into());
    }
    Ok(())
}
