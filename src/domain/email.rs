use crate::domain::error::DomainError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email(String);

impl Email {
    pub fn new(value: &str) -> Result<Self, DomainError> {
        let value = value.trim().to_lowercase();
        if value.is_empty() {
            return Err(DomainError::InvalidEmail("email cannot be empty".into()));
        }
        let at = value.find('@').ok_or_else(|| {
            DomainError::InvalidEmail("missing @".into())
        })?;
        let local = &value[..at];
        let domain = &value[at + 1..];
        if local.is_empty() || domain.is_empty() || !domain.contains('.') {
            return Err(DomainError::InvalidEmail(format!("invalid email: {value}")));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Email {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_email() {
        let email = Email::new("User@Example.COM").unwrap();
        assert_eq!(email.as_str(), "user@example.com");
    }

    #[test]
    fn trims_whitespace() {
        let email = Email::new("  hello@world.com  ").unwrap();
        assert_eq!(email.as_str(), "hello@world.com");
    }

    #[test]
    fn rejects_empty() {
        assert!(Email::new("").is_err());
        assert!(Email::new("   ").is_err());
    }

    #[test]
    fn rejects_no_at() {
        assert!(Email::new("noatsign").is_err());
    }

    #[test]
    fn rejects_no_domain_dot() {
        assert!(Email::new("user@localhost").is_err());
    }

    #[test]
    fn rejects_empty_local() {
        assert!(Email::new("@example.com").is_err());
    }
}
