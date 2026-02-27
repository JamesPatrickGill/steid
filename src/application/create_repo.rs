use crate::domain::error::DomainError;
use crate::domain::id::{OrgId, RepoId};
use crate::domain::repo::{Repository, Visibility};
use crate::domain::repository::repo_repo::RepoRepository;

pub struct CreateRepoInput {
    pub name: String,
    pub description: String,
    pub visibility: Visibility,
}

pub async fn create_repo(
    org_id: &OrgId,
    input: CreateRepoInput,
    repos: &impl RepoRepository,
) -> Result<RepoId, DomainError> {
    let name = input.name.trim().to_string();

    if name.is_empty() {
        return Err(DomainError::AlreadyExists(
            "repository name cannot be empty".into(),
        ));
    }

    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err(DomainError::AlreadyExists(
            "repository name contains invalid characters".into(),
        ));
    }

    if repos.find_by_org_and_name(org_id, &name).await?.is_some() {
        return Err(DomainError::AlreadyExists(format!(
            "repository '{}' already exists",
            name
        )));
    }

    let id = RepoId::new(uuid::Uuid::new_v4().to_string());
    let repo = Repository::new(id.clone(), org_id.clone(), name, input.description, input.visibility);
    repos.save(repo).await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repository::in_memory::InMemoryRepoRepo;

    #[tokio::test]
    async fn creates_repo_successfully() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        let id = create_repo(
            &org_id,
            CreateRepoInput {
                name: "my-repo".into(),
                description: "A test repo".into(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await
        .unwrap();

        let repo = repos.find_by_id(&id).await.unwrap().unwrap();
        assert_eq!(repo.name, "my-repo");
        assert_eq!(repo.description, "A test repo");
        assert_eq!(repo.visibility, Visibility::Public);
        assert_eq!(repo.org_id, org_id);
    }

    #[tokio::test]
    async fn rejects_empty_name() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        let result = create_repo(
            &org_id,
            CreateRepoInput {
                name: "  ".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn rejects_invalid_characters() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        let result = create_repo(
            &org_id,
            CreateRepoInput {
                name: "my repo!".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn rejects_duplicate_name_in_same_org() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        create_repo(
            &org_id,
            CreateRepoInput {
                name: "my-repo".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await
        .unwrap();

        let result = create_repo(
            &org_id,
            CreateRepoInput {
                name: "my-repo".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn allows_same_name_in_different_orgs() {
        let repos = InMemoryRepoRepo::new();

        create_repo(
            &OrgId::new("org-1"),
            CreateRepoInput {
                name: "my-repo".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await
        .unwrap();

        let result = create_repo(
            &OrgId::new("org-2"),
            CreateRepoInput {
                name: "my-repo".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn trims_name_whitespace() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        let id = create_repo(
            &org_id,
            CreateRepoInput {
                name: "  my-repo  ".into(),
                description: String::new(),
                visibility: Visibility::Public,
            },
            &repos,
        )
        .await
        .unwrap();

        let repo = repos.find_by_id(&id).await.unwrap().unwrap();
        assert_eq!(repo.name, "my-repo");
    }

    #[tokio::test]
    async fn creates_private_repo() {
        let repos = InMemoryRepoRepo::new();
        let org_id = OrgId::new("org-1");

        let id = create_repo(
            &org_id,
            CreateRepoInput {
                name: "secret".into(),
                description: String::new(),
                visibility: Visibility::Private,
            },
            &repos,
        )
        .await
        .unwrap();

        let repo = repos.find_by_id(&id).await.unwrap().unwrap();
        assert_eq!(repo.visibility, Visibility::Private);
    }
}
