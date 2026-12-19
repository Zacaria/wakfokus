use std::{fs, path::PathBuf};
use wakfocus_dungeons::monsters::build;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(
        args.next()
            .ok_or("usage: build_monsters <webroot/data> <out.json>")?,
    );
    let out = PathBuf::from(args.next().ok_or("missing output")?);
    let hp = fs::read_to_string(dir.join("monster_hp.json"))?;
    let index = fs::read_to_string(dir.join("monster_sheets/index.json"))?;
    let raw = build(&hp, &index, &|url| {
        let file = url
            .strip_prefix("https://stratfu.fr/data/monster_sheets/")
            .ok_or("unknown URL")?;
        fs::read_to_string(dir.join("monster_sheets").join(file)).map_err(|e| e.to_string())
    })?;
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, raw)?;
    Ok(())
}
