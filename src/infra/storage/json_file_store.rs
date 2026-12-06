//! JSON file store adapter implementing the `ApiStore` port.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

use crate::application::ports::ApiStore;
use crate::domain::errors::DomainError;
use crate::domain::model::{ApiModel, validate_name};

/// Stores one plain JSON file per API at `<root>/<name>.json`.
pub struct JsonFileStore {
    root: PathBuf,
}

impl JsonFileStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn path_for(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.json"))
    }
}

impl ApiStore for JsonFileStore {
    fn load_by_name(&self, name: &str) -> Result<ApiModel, DomainError> {
        let path = self.path_for(name);
        if !path.exists() {
            return Err(DomainError::NotFound {
                name: name.to_owned(),
                path: self.root.display().to_string(),
            });
        }
        let bytes = fs::read(&path).map_err(|e| DomainError::Io {
            message: format!("failed to read '{}': {e}", path.display()),
        })?;
        serde_json::from_slice(&bytes).map_err(|e| DomainError::InvalidStoredModel {
            name: name.to_owned(),
            path: path.display().to_string(),
            reason: e.to_string(),
        })
    }

    fn list_names(&self) -> Result<Vec<String>, DomainError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(DomainError::Io {
                    message: format!(
                        "failed to read store directory '{}': {err}",
                        self.root.display()
                    ),
                });
            }
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| DomainError::Io {
                message: format!(
                    "failed to read store directory '{}': {err}",
                    self.root.display()
                ),
            })?;
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            // A control character would break the one-name-per-line output.
            if name.chars().any(char::is_control) {
                continue;
            }
            names.push(name.to_owned());
        }
        Ok(names)
    }

    fn save(&self, model: &ApiModel) -> Result<(), DomainError> {
        validate_name(&model.name)?;
        fs::create_dir_all(&self.root).map_err(|e| DomainError::Io {
            message: format!(
                "failed to create store directory '{}': {e}",
                self.root.display()
            ),
        })?;
        let path = self.path_for(&model.name);
        let bytes = serde_json::to_vec(model).map_err(|e| DomainError::Io {
            message: format!("failed to serialize model '{}': {e}", model.name),
        })?;
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root).map_err(|e| DomainError::Io {
            message: format!(
                "failed to create temporary file in '{}': {e}",
                self.root.display()
            ),
        })?;
        // tempfile creates files as 0600 on Unix; restore the historical 0644
        // (fs::write's `0666 & ~umask`) so models in a shared store directory
        // stay readable. On Windows mode bits don't exist, files inherit the
        // store directory's ACLs, and there is nothing to compensate for.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o644))
                .map_err(|e| DomainError::Io {
                    message: format!(
                        "failed to set permissions on temporary file '{}': {e}",
                        tmp.path().display()
                    ),
                })?;
        }
        tmp.write_all(&bytes).map_err(|e| DomainError::Io {
            message: format!(
                "failed to write temporary file '{}': {e}",
                tmp.path().display()
            ),
        })?;
        tmp.persist(&path).map_err(|e| DomainError::Io {
            message: format!(
                "failed to move '{}' into place: {}",
                path.display(),
                e.error
            ),
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::{ApiOperationGroup, ModelVersion};

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clining-store-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_model(name: &str) -> ApiModel {
        ApiModel {
            name: name.to_owned(),
            base_url: "https://example.com".to_owned(),
            version: ModelVersion::V1,
            schema_registry: std::collections::BTreeMap::new(),
            auth: None,
            operation_groups: vec![ApiOperationGroup {
                name: "default".to_owned(),
                description: None,
                operations: vec![],
            }],
        }
    }

    #[test]
    fn save_then_load_roundtrips() {
        let root = temp_root("roundtrip");
        let store = JsonFileStore::new(root);
        let model = sample_model("pets");
        store.save(&model).unwrap();
        let loaded = store.load_by_name("pets").unwrap();
        assert_eq!(loaded, model);
    }

    #[test]
    fn stored_files_are_compact_json() {
        let root = temp_root("compact");
        let store = JsonFileStore::new(root.clone());
        store.save(&sample_model("pets")).unwrap();
        let raw = fs::read_to_string(root.join("pets.json")).unwrap();
        assert!(
            !raw.contains('\n'),
            "stored model should be compact JSON: {raw}"
        );
        assert_eq!(store.load_by_name("pets").unwrap(), sample_model("pets"));
    }

    #[cfg(unix)]
    #[test]
    fn saved_model_files_are_mode_0644() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root("permissions");
        let store = JsonFileStore::new(root.clone());
        store.save(&sample_model("pets")).unwrap();
        let mode = fs::metadata(root.join("pets.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o644);
    }

    #[test]
    fn missing_file_is_not_found() {
        let root = temp_root("missing");
        let store = JsonFileStore::new(root);
        let err = store.load_by_name("nope").unwrap_err();
        assert!(matches!(err, DomainError::NotFound { .. }));
    }

    #[test]
    fn corrupt_file_is_invalid_stored_model() {
        let root = temp_root("corrupt");
        let store = JsonFileStore::new(root.clone());
        fs::write(root.join("pets.json"), b"not json").unwrap();
        let err = store.load_by_name("pets").unwrap_err();
        assert!(matches!(err, DomainError::InvalidStoredModel { .. }));
        let msg = err.to_string();
        assert!(msg.contains("pets.json"), "{msg}");
    }

    #[test]
    fn save_replaces_corrupt_file() {
        let root = temp_root("replace");
        let store = JsonFileStore::new(root.clone());
        fs::write(root.join("pets.json"), b"corrupt").unwrap();
        store.save(&sample_model("pets")).unwrap();
        assert_eq!(store.load_by_name("pets").unwrap().name, "pets");
    }

    #[test]
    fn leaves_no_temp_files_behind() {
        let root = temp_root("atomic");
        let store = JsonFileStore::new(root.clone());
        store.save(&sample_model("pets")).unwrap();
        let entries: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["pets.json"]);
    }

    #[test]
    fn save_overwrites_existing_model_atomically() {
        let root = temp_root("overwrite");
        let store = JsonFileStore::new(root.clone());
        let mut model1 = sample_model("pets");
        model1.base_url = "https://example.com/v1".to_owned();
        store.save(&model1).unwrap();
        assert_eq!(
            store.load_by_name("pets").unwrap().base_url,
            "https://example.com/v1"
        );

        let mut model2 = sample_model("pets");
        model2.base_url = "https://example.com/v2".to_owned();
        store.save(&model2).unwrap();
        assert_eq!(
            store.load_by_name("pets").unwrap().base_url,
            "https://example.com/v2"
        );

        let entries: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["pets.json"]);
    }

    #[test]
    fn auth_reference_roundtrips_and_never_stores_secret() {
        use crate::domain::model::AuthConfig;
        let root = temp_root("auth-roundtrip");
        let store = JsonFileStore::new(root.clone());
        let mut model = sample_model("pets");
        model.auth = Some(AuthConfig::Env {
            var: "MY_API_TOKEN".to_owned(),
        });
        store.save(&model).unwrap();
        let loaded = store.load_by_name("pets").unwrap();
        assert_eq!(loaded.auth, model.auth);
        let raw = fs::read_to_string(root.join("pets.json")).unwrap();
        assert!(raw.contains("MY_API_TOKEN"), "{raw}");
        assert!(!raw.contains("secret"), "{raw}");

        let mut file_model = sample_model("fileapi");
        file_model.auth = Some(AuthConfig::File {
            path: "/tmp/token.txt".to_owned(),
        });
        store.save(&file_model).unwrap();
        assert_eq!(store.load_by_name("fileapi").unwrap().auth, file_model.auth);
    }

    #[test]
    fn list_names_returns_model_stems_and_skips_other_entries() {
        let root = temp_root("list");
        let store = JsonFileStore::new(root.clone());
        store.save(&sample_model("zebra")).unwrap();
        store.save(&sample_model("alpha")).unwrap();
        fs::write(root.join("notes.txt"), b"x").unwrap();
        fs::create_dir(root.join("nested.json")).unwrap();

        let mut names = store.list_names().unwrap();
        names.sort();
        assert_eq!(names, vec!["alpha", "zebra"]);
    }

    #[test]
    fn list_names_missing_root_is_empty_and_creates_nothing() {
        let root =
            std::env::temp_dir().join(format!("clining-store-list-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let store = JsonFileStore::new(root.clone());
        assert!(store.list_names().unwrap().is_empty());
        assert!(!root.exists());
    }

    #[test]
    fn list_names_does_not_parse_models() {
        let root = temp_root("list-corrupt");
        let store = JsonFileStore::new(root.clone());
        fs::write(root.join("broken.json"), b"not json").unwrap();
        assert_eq!(store.list_names().unwrap(), vec!["broken"]);
    }
}
