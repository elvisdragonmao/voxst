use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const HOME: &str = "world/saves/home.lua";
pub const SAVES: &str = "world/saves";
pub const TERRAINS: &[(&str, &str)] = &[
    ("cabin", "Hillside cabin"),
    ("sky", "Sky islands and a timber bridge"),
    ("canyon", "Winding canyon and high crossings"),
    ("crater", "Volcano and spiral staircase"),
    ("flat", "Flat grassland"),
];

pub fn create(dir: &Path, name: &str, terrain: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 32
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(io::Error::other("Use 1-32 letters, numbers, - or _"));
    }
    let path = dir.join(format!("{name}.lua"));
    let data: &[u8] = match terrain {
        "cabin" => include_bytes!("../world/cabin.lua"),
        "canyon" => include_bytes!("../world/canyon.lua"),
        "crater" => include_bytes!("../world/crater.lua"),
        "flat" => include_bytes!("../world/flat.lua"),
        "sky" => include_bytes!("../world/sky.lua"),
        _ => return Err(io::Error::other("Unknown terrain")),
    };
    fs::create_dir_all(dir)?;
    let mut file = File::create_new(&path)?;
    if let Err(e) = file.write_all(data) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

// Preserve custom --world paths while redirecting bundled examples to saves.
pub fn prepare(path: &Path) -> io::Result<PathBuf> {
    let path = if path == Path::new("world.lua") {
        Path::new(HOME)
    } else {
        path
    };
    if path.exists() {
        let real = path.canonicalize()?;
        for &(terrain, _) in TERRAINS {
            if Path::new(&format!("world/{terrain}.lua"))
                .canonicalize()
                .as_ref()
                .ok()
                == Some(&real)
            {
                let save = Path::new(SAVES).join(format!("{terrain}.lua"));
                if !save.exists() {
                    create(Path::new(SAVES), terrain, terrain)?;
                }
                return Ok(save);
            }
        }
    } else if path == Path::new(HOME) {
        return create(Path::new(SAVES), "home", "cabin");
    }
    Ok(path.to_owned())
}

pub fn saves() -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(SAVES)?;
    let mut paths = Vec::new();
    for entry in fs::read_dir(SAVES)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && path.extension().is_some_and(|e| e == "lua") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}
