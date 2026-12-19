//! Native bootstrap only. Embedded games and tests can still supply their own managers.
use super::{codec::atomic_create_file, io::read_save_file};
use crate::{SaveFileManager, SaveManager, systems::input::controls::CombatSettings};
use bevy::prelude::*;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn user_dir() -> Option<PathBuf> {
    let absolute = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let home = absolute("HOME");
    let base = if cfg!(windows) {
        absolute("LOCALAPPDATA").or_else(|| absolute("APPDATA"))
    } else if cfg!(target_os = "macos") {
        home.map(|p| p.join("Library/Application Support"))
    } else {
        absolute("XDG_DATA_HOME").or_else(|| home.map(|p| p.join(".local/share")))
    };
    base.map(|p| p.join("emiyashiro"))
}

pub fn root() -> PathBuf {
    env::var_os("EMIYASHIRO_SAVE_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(user_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn import(from: &Path, to: &Path) -> io::Result<()> {
    if to.try_exists()? || !fs::symlink_metadata(from)?.is_file() {
        return Ok(());
    }
    let bytes = fs::read(from)?;
    let valid = if from.ends_with("controls.ron") {
        ron::de::from_bytes::<CombatSettings>(&bytes).is_ok()
    } else {
        read_save_file(from).is_ok()
    };
    if valid {
        atomic_create_file(to, &bytes)?
    } else {
        warn!("Skipped invalid legacy save {}", from.display())
    }
    Ok(())
}

fn migrate(old: &Path, new: &Path) -> io::Result<()> {
    let marker = new.join(".imported-v1");
    if marker.try_exists()? {
        return Ok(());
    }
    let auto = old.join("save_data.json");
    if auto.try_exists()? {
        import(&auto, &new.join("save_data.json"))?;
    }
    for folder in ["saves", "saves/.trash"] {
        let dir = old.join(folder);
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if text.ends_with(".json") || text.ends_with(".json.bak") || text == "controls.ron" {
                import(&entry.path(), &new.join(folder).join(name))?;
            }
        }
    }
    atomic_create_file(&marker, b"1")
}

pub fn configure(app: &mut App) {
    let dir = root();
    if env::var_os("EMIYASHIRO_SAVE_DIR").is_none()
        && dir.is_absolute()
        && let Err(error) = migrate(Path::new("."), &dir)
    {
        eprintln!("Legacy save import incomplete: {error}");
    }
    app.insert_resource(SaveManager {
        save_file_path: dir.join("save_data.json").to_string_lossy().into_owned(),
        ..default()
    })
    .insert_resource(SaveFileManager {
        save_directory: dir.join("saves").to_string_lossy().into_owned(),
        ..default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_checks_integrity_keeps_originals_and_does_not_resurrect_deleted_slots() {
        let base = env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let dir = base.join("saves");
        let dest = base.join("dest");
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("controls.ron");
        let new = dest.join("saves/controls.ron");
        fs::write(&old, "(layout:Mirror)").unwrap();
        fs::write(dir.join("bad.json"), b"{}").unwrap();
        migrate(&base, &dest).unwrap();
        assert_eq!(fs::read(&old).unwrap(), fs::read(&new).unwrap());
        assert!(!dest.join("saves/bad.json").exists());
        fs::remove_file(&new).unwrap();
        migrate(&base, &dest).unwrap();
        assert!(!new.exists());
        fs::remove_dir_all(base).unwrap();
    }
}
