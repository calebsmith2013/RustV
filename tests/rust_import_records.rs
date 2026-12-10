// SPDX-License-Identifier: GPL-3.0-only
// From Gitbox ac2fcf9, src/app.rs and src/research.rs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provider {
    GitHub,
    Gitea,
    GitLab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RepositoryScope {
    Account,
    ExternalAll,
    ExternalOwner(String),
    /// Internal discovery scope selected after `--owner` is confirmed to be
    /// an organization. CLI parsing always starts with `ExternalOwner`.
    ExternalOrganization(String),
}

/// Policy that affects whether a completed Parquet repository row is retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResearchPolicy {
    /// Reject repositories whose retained UTF-8 training text is strictly
    /// smaller than this value. Zero disables the size threshold.
    pub minimum_retained_bytes: u64,
    /// Run the versioned dangerous-instruction heuristic over retained text.
    pub filter_dangerous_repositories: bool,
}

/// A sanitized, stable dangerous-content finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DangerousFinding {
    /// Repository-relative path, stripped of control characters and bounded.
    pub path: String,
    /// Stable identifiers suitable for logs and filter receipts.
    pub rule_ids: Vec<&'static str>,
}

/// Result of applying a research policy after retained text is assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResearchDisposition {
    Retain,
    Dangerous(Vec<DangerousFinding>),
    TooSmall {
        retained_bytes: u64,
        minimum_bytes: u64,
    },
}

fn parse_provider_name(value: &str) -> Option<Provider> {
    match value {
        "github" => Some(Provider::GitHub),
        "gitea" => Some(Provider::Gitea),
        "gitlab" => Some(Provider::GitLab),
        _ => None,
    }
}

fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::GitHub => "github",
        Provider::Gitea => "gitea",
        Provider::GitLab => "gitlab",
    }
}

fn default_token_env(provider: Provider) -> &'static str {
    match provider {
        Provider::GitHub => "GITHUB_TOKEN",
        Provider::Gitea => "GITEA_TOKEN",
        Provider::GitLab => "GITLAB_TOKEN",
    }
}

fn default_token_command(provider: Provider) -> &'static str {
    match provider {
        Provider::GitHub => "gh auth token",
        Provider::Gitea => "pass show gitea/token",
        Provider::GitLab => "glab auth token",
    }
}
