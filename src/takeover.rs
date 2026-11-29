use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use fs2::FileExt;
use rusqlite::{types::ValueRef, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{models::TemplateProject, service::ServiceError, storage::EcommerceStore};

const DATABASE: &str = "ecommerce_templates.sqlite3";
const CAPABILITY: &str = "template-takeover-capability-v1";
const LOCK: &str = "template-owner.lock";
const MARKER: &str = "template-takeover.json";
const BACKUP: &str = "takeover-backups/v1/ecommerce_templates.sqlite3";

#[derive(Debug)]
pub struct TemplateDataOwner;

#[derive(Debug)]
pub struct TemplateDataLease {
    lock: File,
    store: EcommerceStore,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct TakeoverMarker {
    protocol_version: u32,
    app_id: String,
    state: String,
}

impl TemplateDataOwner {
    pub fn claim(root: &Path) -> Result<TemplateDataLease, ServiceError> {
        fs::create_dir_all(root).map_err(operation_failed)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join(LOCK))
            .map_err(operation_failed)?;
        lock.try_lock_exclusive().map_err(|_| {
            ServiceError::new(
                "TEMPLATE_DATA_BUSY",
                "template data is already owned by another process",
            )
        })?;

        let database = root.join(DATABASE);
        let marker = root.join(MARKER);
        if marker.exists() {
            validate_marker(&marker)?;
            validate_database(&database)?;
            let store = EcommerceStore::new(root.to_path_buf()).map_err(operation_failed)?;
            return Ok(TemplateDataLease { lock, store });
        }

        let legacy = database.is_file();
        let pending_backup = if legacy {
            validate_capability(root)?;
            let pending = prepare_backup(root, &database)?;
            if let Err(error) = validate_database(&database) {
                remove_pending(&pending);
                return Err(error);
            }
            Some(pending)
        } else {
            None
        };

        let store = match EcommerceStore::new(root.to_path_buf()) {
            Ok(store) => store,
            Err(error) => {
                if let Some(pending) = pending_backup.as_ref() {
                    remove_pending(pending);
                }
                return Err(operation_failed(error));
            }
        };

        if let Some(pending) = pending_backup.as_ref() {
            if let Err(error) = finish_backup(pending) {
                remove_pending(pending);
                return Err(error);
            }
        }
        write_marker(&marker)?;

        Ok(TemplateDataLease { lock, store })
    }
}

impl TemplateDataLease {
    pub fn store(&self) -> &EcommerceStore {
        &self.store
    }
}

impl Drop for TemplateDataLease {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

struct PendingBackup {
    temporary: PathBuf,
    final_path: PathBuf,
}

fn validate_marker(path: &Path) -> Result<(), ServiceError> {
    let bytes = fs::read(path).map_err(marker_invalid)?;
    let marker: TakeoverMarker = serde_json::from_slice(&bytes).map_err(marker_invalid)?;
    if marker
        != (TakeoverMarker {
            protocol_version: 1,
            app_id: "com.attson.template".to_string(),
            state: "owned".to_string(),
        })
    {
        return Err(marker_invalid("unexpected template takeover marker"));
    }
    Ok(())
}

fn validate_capability(root: &Path) -> Result<(), ServiceError> {
    if fs::read(root.join(CAPABILITY)).ok().as_deref() == Some(b"1\n") {
        Ok(())
    } else {
        Err(ServiceError::new(
            "TEMPLATE_TAKEOVER_NOT_AUTHORIZED",
            "the legacy host has not authorized template data takeover",
        ))
    }
}

fn validate_database(path: &Path) -> Result<(), ServiceError> {
    if !path.is_file() {
        return Err(data_invalid("owned template database is missing"));
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(data_invalid)?;
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(data_invalid)?;
    if integrity != "ok" {
        return Err(data_invalid(integrity));
    }
    let mut statement = connection
        .prepare("SELECT project_json FROM ecommerce_templates")
        .map_err(data_invalid)?;
    let projects = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(data_invalid)?;
    for project in projects {
        let json = project.map_err(data_invalid)?;
        serde_json::from_str::<TemplateProject>(&json).map_err(data_invalid)?;
    }
    Ok(())
}

fn prepare_backup(root: &Path, database: &Path) -> Result<PendingBackup, ServiceError> {
    let final_path = root.join(BACKUP);
    if final_path.exists() {
        validate_database(database)?;
        if validate_database(&final_path).is_ok() && same_user_data(database, &final_path)? {
            return Ok(PendingBackup {
                temporary: final_path.clone(),
                final_path,
            });
        }
        return Err(ServiceError::new(
            "TEMPLATE_BACKUP_CONFLICT",
            "an unrelated template takeover backup already exists",
        ));
    }

    let parent = final_path
        .parent()
        .ok_or_else(|| operation_failed("template backup path has no parent"))?;
    fs::create_dir_all(parent).map_err(operation_failed)?;
    let temporary = parent.join(format!(
        ".ecommerce_templates.sqlite3.{}.tmp",
        Uuid::new_v4().simple()
    ));
    fs::copy(database, &temporary).map_err(operation_failed)?;
    match same_file(database, &temporary) {
        Ok(true) => {}
        Ok(false) => {
            remove_pending_path(&temporary);
            return Err(ServiceError::new(
                "TEMPLATE_BACKUP_INVALID",
                "template takeover backup verification failed",
            ));
        }
        Err(error) => {
            remove_pending_path(&temporary);
            return Err(error);
        }
    }
    Ok(PendingBackup {
        temporary,
        final_path,
    })
}

fn finish_backup(pending: &PendingBackup) -> Result<(), ServiceError> {
    if pending.temporary == pending.final_path {
        return Ok(());
    }
    fs::rename(&pending.temporary, &pending.final_path).map_err(operation_failed)
}

fn remove_pending(pending: &PendingBackup) {
    if pending.temporary != pending.final_path {
        remove_pending_path(&pending.temporary);
    }
}

fn remove_pending_path(path: &Path) {
    let _ = fs::remove_file(path);
}

fn same_file(left: &Path, right: &Path) -> Result<bool, ServiceError> {
    let left_metadata = fs::metadata(left).map_err(operation_failed)?;
    let right_metadata = fs::metadata(right).map_err(operation_failed)?;
    if left_metadata.len() != right_metadata.len() {
        return Ok(false);
    }
    Ok(file_sha256(left)? == file_sha256(right)?)
}

fn same_user_data(left: &Path, right: &Path) -> Result<bool, ServiceError> {
    Ok(user_data_sha256(left)? == user_data_sha256(right)?)
}

fn user_data_sha256(path: &Path) -> Result<[u8; 32], ServiceError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(data_invalid)?;
    let mut hasher = Sha256::new();
    for query in [
        "SELECT id, name, canvas_width, canvas_height, preview_path, project_json, created_at, updated_at FROM ecommerce_templates ORDER BY id",
        "SELECT id, name, mime_type, width, height, data_base64, created_at FROM ecommerce_assets ORDER BY id",
    ] {
        let mut statement = connection.prepare(query).map_err(data_invalid)?;
        let column_count = statement.column_count();
        let mut rows = statement.query([]).map_err(data_invalid)?;
        while let Some(row) = rows.next().map_err(data_invalid)? {
            hasher.update([0xff]);
            for index in 0..column_count {
                update_value_hash(&mut hasher, row.get_ref(index).map_err(data_invalid)?);
            }
        }
        hasher.update([0xfe]);
    }
    Ok(hasher.finalize().into())
}

fn update_value_hash(hasher: &mut Sha256, value: ValueRef<'_>) {
    match value {
        ValueRef::Null => hasher.update([0]),
        ValueRef::Integer(value) => {
            hasher.update([1]);
            hasher.update(value.to_le_bytes());
        }
        ValueRef::Real(value) => {
            hasher.update([2]);
            hasher.update(value.to_bits().to_le_bytes());
        }
        ValueRef::Text(value) => {
            hasher.update([3]);
            update_bytes_hash(hasher, value);
        }
        ValueRef::Blob(value) => {
            hasher.update([4]);
            update_bytes_hash(hasher, value);
        }
    }
}

fn update_bytes_hash(hasher: &mut Sha256, value: &[u8]) {
    hasher.update((value.len() as u64).to_le_bytes());
    hasher.update(value);
}

fn file_sha256(path: &Path) -> Result<[u8; 32], ServiceError> {
    let mut file = File::open(path).map_err(operation_failed)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(operation_failed)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

fn write_marker(path: &Path) -> Result<(), ServiceError> {
    let marker = TakeoverMarker {
        protocol_version: 1,
        app_id: "com.attson.template".to_string(),
        state: "owned".to_string(),
    };
    let temporary = path.with_file_name(format!(
        ".template-takeover.{}.tmp",
        Uuid::new_v4().simple()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(operation_failed)?;
        let bytes = serde_json::to_vec(&marker).map_err(operation_failed)?;
        file.write_all(&bytes).map_err(operation_failed)?;
        file.sync_all().map_err(operation_failed)?;
        fs::rename(&temporary, path).map_err(operation_failed)
    })();
    if result.is_err() {
        remove_pending_path(&temporary);
    }
    result
}

fn marker_invalid(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::new("TEMPLATE_TAKEOVER_MARKER_INVALID", error.to_string())
}

fn data_invalid(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::new("TEMPLATE_DATA_INVALID", error.to_string())
}

fn operation_failed(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::new("TEMPLATE_OPERATION_FAILED", error.to_string())
}
