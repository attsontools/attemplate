use std::{
    fs::{self, File, OpenOptions},
    path::Path,
};

use fs2::FileExt;

use crate::{service::ServiceError, storage::EcommerceStore};

#[derive(Debug)]
pub struct TemplateDataOwner;

#[derive(Debug)]
pub struct TemplateDataLease {
    lock: File,
    store: EcommerceStore,
}

impl TemplateDataOwner {
    pub fn claim(root: &Path) -> Result<TemplateDataLease, ServiceError> {
        fs::create_dir_all(root).map_err(operation_failed)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("template-owner.lock"))
            .map_err(operation_failed)?;
        lock.try_lock_exclusive().map_err(|_| {
            ServiceError::new(
                "TEMPLATE_DATA_BUSY",
                "template data is already owned by another process",
            )
        })?;
        let store = EcommerceStore::new(root.to_path_buf()).map_err(operation_failed)?;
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

fn operation_failed(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::new("TEMPLATE_OPERATION_FAILED", error.to_string())
}
