use std::path::{Path, PathBuf};

use crate::application::port::GitStorage;
use crate::domain::error::DomainError;

#[derive(Clone)]
pub struct DiskGitStorage {
    data_dir: PathBuf,
}

impl DiskGitStorage {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            data_dir: data_dir.as_ref().to_path_buf(),
        }
    }

    fn repo_path(&self, org_name: &str, repo_name: &str) -> PathBuf {
        self.data_dir
            .join(org_name)
            .join(format!("{repo_name}.git"))
    }
}

impl GitStorage for DiskGitStorage {
    fn init_bare(&self, org_name: &str, repo_name: &str) -> Result<(), DomainError> {
        let path = self.repo_path(org_name, repo_name);
        std::fs::create_dir_all(&path).map_err(|e| {
            DomainError::Internal(format!("failed to create dir {}: {}", path.display(), e))
        })?;
        gix::init_bare(&path).map_err(|e| {
            DomainError::Internal(format!("failed to init bare repo at {}: {e}", path.display()))
        })?;
        Ok(())
    }
}
