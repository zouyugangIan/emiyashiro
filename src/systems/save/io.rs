use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::{Path, PathBuf};

use crate::{
    resources::{
        CompleteGameState, SaveFileData, SaveFileManager, SaveFileMetadata, SaveId, SavePreview,
        SaveSlot,
    },
    systems::{error_handling::SaveSystemError, text_input::InputValidator},
};

#[cfg(not(target_arch = "wasm32"))]
use super::codec::{
    atomic_create_file, atomic_write_file, compress_data, decode_file_payload, is_compressed,
};
#[cfg(target_arch = "wasm32")]
use super::web_storage::{self as fs, atomic_create_file, atomic_write_file, decode_file_payload};
#[cfg(not(target_arch = "wasm32"))]
use atomicwrites::move_atomic;
#[cfg(target_arch = "wasm32")]
use fs::move_atomic;

pub(super) fn write_save_file(
    save_path: &Path,
    save_data: &SaveFileData,
) -> Result<(), SaveSystemError> {
    let json = serde_json::to_string_pretty(save_data)
        .map_err(|error| SaveSystemError::SerializationFailed(error.to_string()))?;
    atomic_write_file(save_path, json.as_bytes())
        .map_err(|error| SaveSystemError::FileWriteFailed(error.to_string()))
}

pub(super) fn read_save_file(save_path: &Path) -> Result<SaveFileData, SaveSystemError> {
    let file_data =
        fs::read(save_path).map_err(|error| SaveSystemError::FileNotFound(error.to_string()))?;
    decode_save(save_path, &file_data)
}

fn decode_save(save_path: &Path, file_data: &[u8]) -> Result<SaveFileData, SaveSystemError> {
    let json = decode_file_payload(file_data)
        .map_err(|error| SaveSystemError::DeserializationFailed(error.to_string()))?;
    let mut save_data = serde_json::from_str::<SaveFileData>(&json).map_err(|error| {
        SaveSystemError::DeserializationFailed(format!("Unsupported save file format: {error}"))
    })?;

    if !save_data.verify_serialized_checksum(&json) {
        return Err(SaveSystemError::ChecksumMismatch);
    }

    // The old five-lantern maps ended at column 379. Do not interpret their
    // ordinal as an unlocked checkpoint deep inside the newly inserted route.
    if save_data.version == "2.0"
        && let Some(progress) = &mut save_data.game_state.campaign
    {
        progress.checkpoint_id = if progress.completed_arenas.contains(&crate::BOSS_ARENA) {
            7
        } else {
            progress.checkpoint_id.clamp(0, 4) / 2
        };
        save_data = SaveFileData::new(save_data.metadata, save_data.game_state);
    }
    save_data.metadata.file_path = save_path.to_string_lossy().to_string();
    Ok(save_data)
}

impl SaveId {
    fn read_checked(&self) -> Result<Vec<u8>, SaveSystemError> {
        let bytes = fs::read(&self.path).map_err(|_| SaveSystemError::SaveChanged)?;
        if blake3::hash(&bytes) != self.digest {
            return Err(SaveSystemError::SaveChanged);
        }
        Ok(bytes)
    }
}

fn backup(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

pub(super) fn save_game_state(
    path: PathBuf,
    state: CompleteGameState,
    metadata: SaveFileMetadata,
    overwrite: Option<SaveId>,
) -> Result<(), SaveSystemError> {
    let data = SaveFileData::new(metadata, state);
    let json = serde_json::to_vec_pretty(&data)
        .map_err(|e| SaveSystemError::SerializationFailed(e.to_string()))?;
    let write_error = |e: std::io::Error| SaveSystemError::FileWriteFailed(e.to_string());
    if let Some(id) = overwrite {
        if id.path != path {
            return Err(SaveSystemError::SaveChanged);
        }
        let previous = id.read_checked()?;
        decode_save(&path, &previous)?;
        atomic_write_file(&backup(&path), &previous).map_err(write_error)?;
        atomic_write_file(&path, &json).map_err(write_error)
    } else {
        atomic_create_file(&path, &json).map_err(write_error)
    }
}

pub(super) fn load_game_state(
    id: SaveId,
) -> Result<(CompleteGameState, SaveFileMetadata), SaveSystemError> {
    let data = decode_save(&id.path, &id.read_checked()?)?;
    Ok((data.game_state, data.metadata))
}

fn scan_directory(dir: &Path, slots: &mut Vec<SaveSlot>) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    let entries = fs::list(dir)?.into_iter().map(Ok::<_, std::io::Error>);
    #[cfg(not(target_arch = "wasm32"))]
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result?.map(|entry| entry.map(|entry| entry.path())),
    };
    let mut unreadable = None;
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry,
            Err(error) => {
                unreadable = Some(error);
                continue;
            }
        };
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !fs::symlink_metadata(&path)?.is_file() {
            continue;
        }
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                unreadable = Some(error);
                continue;
            }
        };
        let data = decode_save(&path, &bytes).ok();
        let recoverable = data.is_none() && read_save_file(&backup(&path)).is_ok();
        let preview = data.as_ref().map(|d| {
            let mut preview = SavePreview::from(&d.game_state);
            preview.timestamp = d.metadata.save_timestamp;
            preview
        });
        let name = data.map(|d| d.metadata.name).unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        slots.push(SaveSlot {
            id: SaveId {
                path,
                digest: blake3::hash(&bytes),
            },
            name,
            preview,
            recoverable,
        });
    }
    unreadable.map_or(Ok(()), Err)
}

pub fn scan_save_files(mut manager: ResMut<SaveFileManager>) {
    manager.refresh();
}

type FileResult = Result<(), Box<dyn std::error::Error>>;

impl SaveFileManager {
    pub fn refresh(&mut self) {
        let root = Path::new(&self.save_directory);
        self.save_files.clear();
        self.deleted.clear();
        self.scan_error = None;
        if let Err(e) = scan_directory(root, &mut self.save_files)
            .and(scan_directory(&root.join(".trash"), &mut self.deleted))
        {
            warn!("Failed to read save directory: {e}");
            self.scan_error = Some("Some saves could not be read. Check file permissions.".into());
        }
        self.save_files.sort_by(|a, b| {
            let time = |slot: &SaveSlot| slot.preview.as_ref().map(|p| p.timestamp);
            time(b)
                .cmp(&time(a))
                .then_with(|| a.id.path.cmp(&b.id.path))
        });
        self.deleted.sort_by(|a, b| b.id.path.cmp(&a.id.path));
    }

    pub fn delete(&mut self, id: &SaveId) -> FileResult {
        if !self.save_files.iter().any(|s| &s.id == id) {
            return Err(SaveSystemError::SaveChanged.into());
        }
        id.read_checked()?;
        let trash = Path::new(&self.save_directory).join(".trash");
        #[cfg(not(target_arch = "wasm32"))]
        fs::create_dir_all(&trash)?;
        let name = id
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid filename")?;
        let target = trash.join(format!(
            "{}_{}",
            chrono::Utc::now().timestamp_micros(),
            name
        ));
        move_slot(&id.path, &target)?;
        self.refresh();
        Ok(())
    }

    pub fn restore(&mut self, id: &SaveId) -> FileResult {
        let slot = self
            .deleted
            .iter()
            .find(|s| &s.id == id)
            .ok_or(SaveSystemError::SaveChanged)?;
        id.read_checked()?;
        let (_, original) = id
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split_once('_'))
            .ok_or("Unknown trash file")?;
        let target = Path::new(&self.save_directory).join(original);
        if self.save_files.iter().any(|s| s.name == slot.name) || fs::exists(&target)? {
            return Err("Name in use. Rename the current save first.".into());
        }
        move_slot(&id.path, &target)?;
        self.refresh();
        Ok(())
    }

    pub fn recover(&mut self, id: &SaveId) -> FileResult {
        if !self.save_files.iter().any(|s| &s.id == id && s.recoverable) {
            return Err("No valid backup available".into());
        }
        let bytes = fs::read(backup(&id.path))?;
        // A backup moves with its slot. Restore the current filename even if
        // the player renamed the slot after the backup was created.
        let name = id
            .path
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("Invalid filename")?;
        let restored = renamed_payload(&bytes, &id.path, name)?;
        let damaged = id.read_checked()?;
        atomic_create_file(
            &id.path
                .with_extension(format!("{}.damaged", chrono::Utc::now().timestamp_micros())),
            &damaged,
        )?;
        atomic_write_file(&id.path, &restored)?;
        self.refresh();
        Ok(())
    }

    pub fn rename(&mut self, id: &SaveId, new_name: &str) -> FileResult {
        let name = InputValidator::new().validate_save_name(new_name)?;
        let old = self
            .save_files
            .iter()
            .find(|s| &s.id == id)
            .ok_or(SaveSystemError::SaveChanged)?;
        if name == old.name {
            return Ok(());
        }
        if self.save_files.iter().any(|s| s.name == name) {
            return Err("Save name already exists".into());
        }
        let target = Path::new(&self.save_directory).join(format!("{name}.json"));
        let updated = renamed_payload(&id.read_checked()?, &target, &name)?;
        if target == id.path {
            atomic_write_file(&target, &updated)?;
        } else {
            if fs::exists(backup(&target))? {
                return Err("A backup already exists under this name".into());
            }
            atomic_create_file(&target, &updated)?;
            if fs::exists(backup(&id.path))? {
                move_atomic(&backup(&id.path), &backup(&target))?;
            }
            fs::remove_file(&id.path)?;
        }
        self.refresh();
        Ok(())
    }
}

fn renamed_payload(
    bytes: &[u8],
    target: &Path,
    name: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut data = decode_save(target, bytes)?;
    data.metadata.name = name.to_owned();
    let json = serde_json::to_vec_pretty(&SaveFileData::new(data.metadata, data.game_state))?;
    #[cfg(not(target_arch = "wasm32"))]
    if is_compressed(bytes) {
        return Ok(compress_data(&json, 3)?);
    }
    Ok(json)
}

/// Never replace a newly created save or its backup during an undo.
fn move_slot(from: &Path, to: &Path) -> std::io::Result<()> {
    let has_backup = fs::exists(backup(from))?;
    if has_backup {
        move_atomic(&backup(from), &backup(to))?;
    }
    if let Err(error) = move_atomic(from, to) {
        if has_backup {
            let _ = move_atomic(&backup(to), &backup(from));
        }
        return Err(error);
    }
    Ok(())
}

/// Preserve the last good run *before* replacing the automatic slot. Use a
/// content-based path so a retry never duplicates it or overwrites a manual slot.
pub(super) fn replace_auto(path: &Path, data: &SaveFileData) -> Result<(), SaveSystemError> {
    let write_error = |e: std::io::Error| SaveSystemError::FileWriteFailed(e.to_string());
    if fs::exists(path).map_err(write_error)? {
        let bytes = fs::read(path).map_err(write_error)?;
        let old = decode_save(path, &bytes)?;
        let id = |s: &CompleteGameState| s.voyage.as_ref().map_or(0, |v| v.id);
        let rewind = old
            .game_state
            .campaign
            .as_ref()
            .zip(data.game_state.campaign.as_ref())
            .is_some_and(|(a, b)| {
                a.stage.number() > b.stage.number()
                    || (a.stage == b.stage
                        && (a.checkpoint_id > b.checkpoint_id
                            || !b.completed_arenas.is_superset(&a.completed_arenas)))
            });
        if old.game_state.campaign.is_some()
            && (id(&old.game_state) != id(&data.game_state) || rewind)
        {
            let digest = blake3::hash(&bytes).to_hex();
            let name = format!("Voyage {}", &digest.as_str()[..10]);
            let dest = path.with_file_name("saves").join(format!("{name}.json"));
            let mut meta = old.metadata;
            meta.name = name;
            meta.file_path = dest.display().to_string();
            let archived = serde_json::to_vec_pretty(&SaveFileData::new(meta, old.game_state))
                .map_err(|e| SaveSystemError::SerializationFailed(e.to_string()))?;
            if let Err(error) = atomic_create_file(&dest, &archived)
                && fs::read(&dest).ok().as_deref() != Some(&archived)
            {
                return Err(write_error(error));
            }
        }
    }
    write_save_file(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::states::{CharacterType, CharacterType::Shirou};

    fn metadata(name: &str, file_path: &Path) -> SaveFileMetadata {
        SaveFileMetadata {
            name: name.to_string(),
            score: 42,
            distance: 12.0,
            play_time: 3.0,
            save_timestamp: chrono::Utc::now(),
            file_path: file_path.to_string_lossy().to_string(),
            selected_character: CharacterType::Sakura,
        }
    }

    #[test]
    fn new_game_preserves_a_loadable_previous_run_before_any_replace() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let file = root.join("save_data.json");
        let campaign = |id, checkpoint_id| {
            SaveFileData::new(
                metadata("autosave", &file),
                CompleteGameState {
                    voyage: Some(crate::Voyage { id, ..default() }),
                    campaign: Some(crate::CampaignProgress {
                        stage: crate::Stage::DuskCoast,
                        checkpoint_id,
                        completed_arenas: default(),
                    }),
                    ..default()
                },
            )
        };
        let old = campaign(1, 5);
        let new = campaign(2, 0);
        replace_auto(&file, &old).unwrap();
        fs::write(root.join("saves"), b"blocked").unwrap();
        assert!(replace_auto(&file, &new).is_err());
        assert_eq!(
            read_save_file(&file)
                .unwrap()
                .game_state
                .campaign
                .unwrap()
                .checkpoint_id,
            5
        );
        fs::remove_file(root.join("saves")).unwrap();
        replace_auto(&file, &new).unwrap();
        replace_auto(&file, &campaign(2, 1)).unwrap();
        let mut slots = SaveFileManager {
            save_directory: root.join("saves").display().to_string(),
            ..default()
        };
        slots.refresh();
        assert_eq!(slots.save_files.len(), 1);
        assert_eq!(
            load_game_state(slots.save_files[0].id.clone())
                .unwrap()
                .0
                .campaign
                .unwrap()
                .checkpoint_id,
            5
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn legacy_character_save_json() -> String {
        let save_data = SaveFileData::new(
            SaveFileMetadata {
                selected_character: Shirou,
                ..metadata("legacy-character-name", Path::new("legacy.json"))
            },
            CompleteGameState::default(),
        );
        let mut document = serde_json::to_value(save_data).expect("serialize save value");
        document["metadata"]["selected_character"] = serde_json::json!("Shirou1");
        document["game_state"]["selected_character"] = serde_json::json!("Shirou1");
        document["checksum"] = serde_json::json!("");
        let unsigned = serde_json::to_string_pretty(&document).expect("serialize unsigned save");
        document["checksum"] =
            serde_json::json!(super::super::codec::calculate_checksum(unsigned.as_bytes()));
        serde_json::to_string_pretty(&document).expect("serialize signed legacy save")
    }

    #[test]
    fn load_rejects_checksum_mismatch() {
        let temp_path =
            std::env::temp_dir().join(format!("emiyashiro-load-{}.json", uuid::Uuid::new_v4()));
        let mut save_data = SaveFileData::new(
            metadata("checksum-check", &temp_path),
            CompleteGameState::default(),
        );
        save_data.checksum = "broken-checksum".to_string();
        fs::write(
            &temp_path,
            serde_json::to_string_pretty(&save_data).expect("serialize test save"),
        )
        .expect("write test save");

        assert!(matches!(
            read_save_file(&temp_path),
            Err(SaveSystemError::ChecksumMismatch)
        ));
        let _ = fs::remove_file(temp_path);
    }

    #[test]
    fn load_accepts_legacy_character_names_with_valid_checksum() {
        let temp_path =
            std::env::temp_dir().join(format!("emiyashiro-legacy-{}.json", uuid::Uuid::new_v4()));
        fs::write(&temp_path, legacy_character_save_json()).expect("write legacy save");

        let save_data = read_save_file(&temp_path).expect("legacy save should load");
        assert_eq!(save_data.game_state.selected_character, Shirou);
        assert_eq!(save_data.metadata.selected_character, Shirou);
        let _ = fs::remove_file(temp_path);
    }

    #[test]
    fn rename_updates_metadata_and_checksum() {
        let temp_directory =
            std::env::temp_dir().join(format!("emiyashiro-rename-save-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_directory).expect("create save directory");
        let old_path = temp_directory.join("old-slot.json");
        let old_metadata = metadata("old-slot", &old_path);
        write_save_file(
            &old_path,
            &SaveFileData::new(old_metadata.clone(), CompleteGameState::default()),
        )
        .expect("write save");
        let mut manager = SaveFileManager {
            save_directory: temp_directory.to_string_lossy().to_string(),
            ..default()
        };

        manager.refresh();
        let id = manager.save_files[0].id.clone();
        save_game_state(
            old_path.clone(),
            CompleteGameState {
                score: 123,
                ..default()
            },
            old_metadata,
            Some(id),
        )
        .unwrap();
        manager.refresh();
        let id = manager.save_files[0].id.clone();
        manager.rename(&id, "new-slot").expect("rename save");

        let new_path = temp_directory.join("new-slot.json");
        assert!(!old_path.exists());
        let renamed = read_save_file(&new_path).expect("read renamed save");
        assert_eq!(renamed.metadata.name, "new-slot");
        assert_eq!(
            renamed.metadata.file_path,
            new_path.to_string_lossy().as_ref()
        );

        assert_eq!(renamed.game_state.score, 123);
        fs::write(&new_path, b"broken").unwrap();
        manager.refresh();
        let damaged = manager.save_files[0].id.clone();
        manager.recover(&damaged).unwrap();
        assert_eq!(read_save_file(&new_path).unwrap().game_state.score, 0);

        let mut app = App::new();
        app.insert_resource(manager)
            .add_systems(Update, scan_save_files);
        app.update();
        let scanned = app.world().resource::<SaveFileManager>();
        assert_eq!(scanned.save_files.len(), 1);
        assert_eq!(scanned.save_files[0].name, "new-slot");

        let _ = fs::remove_dir_all(temp_directory);
    }
}
