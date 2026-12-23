use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const HOME: &str = "world/saves/home.lua";
pub const SAVES: &str = "world/saves";
pub const CUSTOM: &str = "world/custom";
pub const TERRAINS: &[(&str, &str)] = &[
    ("cabin", include_str!("../world/cabin.lua")),
    ("sky", include_str!("../world/sky.lua")),
    ("canyon", include_str!("../world/canyon.lua")),
    ("crater", include_str!("../world/crater.lua")),
    ("flat", include_str!("../world/flat.lua")),
];

pub fn terrain_name<'a>(script: &'a str, fallback: &'a str) -> &'a str {
    script
        .lines()
        .next()
        .and_then(|line| line.trim().strip_prefix("-- name:"))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
}

pub fn templates() -> io::Result<Vec<(String, String)>> {
    let mut result: Vec<_> = TERRAINS
        .iter()
        .map(|(key, data)| (terrain_name(data, key).to_owned(), data.to_string()))
        .collect();
    for path in lua_files(CUSTOM)? {
        if let Ok(data) = fs::read_to_string(&path) {
            let stem = path.file_stem().unwrap().to_string_lossy();
            result.push((format!("{}  [custom]", terrain_name(&data, &stem)), data));
        }
    }
    Ok(result)
}

pub fn create(dir: &Path, name: &str, script: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 32
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b' '))
        || name.trim() != name
    {
        return Err(io::Error::other(
            "Use 1-32 letters, numbers, spaces, - or _",
        ));
    }
    let path = dir.join(format!("{name}.lua"));
    fs::create_dir_all(dir)?;
    let mut file = File::create_new(&path)?;
    let write = file.write_all(script.as_bytes()).and_then(|_| {
        if script.ends_with('\n') {
            Ok(())
        } else {
            file.write_all(b"\n")
        }
    });
    if let Err(e) = write {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

pub fn default_name(dir: &Path) -> String {
    let base = "New World";
    std::iter::once(base.to_owned())
        .chain((2..).map(|n| format!("{base} {n}")))
        .find(|name| !dir.join(format!("{name}.lua")).exists())
        .unwrap()
}

pub fn prepare(path: &Path) -> io::Result<PathBuf> {
    let path = if path == Path::new("world.lua") {
        Path::new(HOME)
    } else {
        path
    };
    if path.exists() {
        let real = path.canonicalize()?;
        if Path::new(CUSTOM)
            .canonicalize()
            .is_ok_and(|dir| real.parent() == Some(&dir))
        {
            let stem = real
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| io::Error::other("Invalid template filename"))?;
            let save = Path::new(SAVES).join(format!("{stem}.lua"));
            if save.exists() {
                return Ok(save);
            }
            return create(Path::new(SAVES), stem, &fs::read_to_string(&real)?);
        }
        for &(terrain, script) in TERRAINS {
            if Path::new(&format!("world/{terrain}.lua"))
                .canonicalize()
                .as_ref()
                .ok()
                == Some(&real)
            {
                let save = Path::new(SAVES).join(format!("{terrain}.lua"));
                if !save.exists() {
                    create(Path::new(SAVES), terrain, script)?;
                }
                return Ok(save);
            }
        }
    } else if path == Path::new(HOME) {
        return create(Path::new(SAVES), "home", include_str!("../world/cabin.lua"));
    }
    Ok(path.to_owned())
}

pub fn saves() -> io::Result<Vec<PathBuf>> {
    lua_files(SAVES)
}

fn lua_files(dir: &str) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && path.extension().is_some_and(|e| e == "lua") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

#[test]
fn template_titles_come_from_lua_comments() {
    for &(key, script) in TERRAINS {
        assert_ne!(terrain_name(script, key), key);
    }
    assert_eq!(terrain_name("-- name: 山谷\nset(0,0,0,2)", "test"), "山谷");
    assert_eq!(terrain_name("-- no metadata", "test"), "test");
}

#[test]
fn default_names_skip_existing_saves() {
    let dir = std::env::temp_dir().join(format!("voxst-names-{}", std::process::id()));
    for expected in ["New World", "New World 2", "New World 3"] {
        let name = default_name(&dir);
        assert_eq!(name, expected);
        create(&dir, &name, "").unwrap();
    }
    assert!(create(&dir, " padded", "").is_err());
    fs::remove_dir_all(&dir).unwrap();
}
