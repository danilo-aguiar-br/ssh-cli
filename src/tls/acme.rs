// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! ACME (RFC 8555) via `instant-acme` — accounts, orders and status; DNS-01, XDG storage.
//!
//! ## Agent-friendly flow
//!
//! 1. `tls acme issue --domain example.com --print-challenge`  
//!    Creates order, prints TXT challenge JSON, persists `order_url` under XDG.
//! 2. Operator sets `_acme-challenge.example.com` TXT to the printed value.
//! 3. `tls acme complete --domain example.com`  
//!    Resumes the **same** order via URL and installs the certificate (`acme_order`).

use std::path::Path;

use instant_acme::{
    Account, AccountCredentials, AuthorizationStatus, ChallengeType, Identifier, LetsEncrypt,
    NewAccount, NewOrder,
};
use serde::{Deserialize, Serialize};

use super::acme_error_map::map_acme_error;
use super::paths::{
    acme_account_path, acme_domain_dir, cert_pem_path, ensure_dir, key_pem_path, order_json_path,
    write_secret_file,
};
use super::provider::ensure_provider;
use crate::domain::{AcmeOrderUrl, HttpsUrl, Rfc3339Utc};
use crate::errors::{SshCliError, SshCliResult};

/// ACME directory selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AcmeDirectory {
    /// Let's Encrypt production.
    #[default]
    Production,
    /// Let's Encrypt staging (no production rate-limits; untrusted chain).
    Staging,
}

impl AcmeDirectory {
    /// Resolves the CLI's `--staging` flag to its directory.
    ///
    /// Kept here instead of open-coded at each call site: the same `if staging` appeared
    /// twice in `commands.rs`, and a repeated conditional is a repeated chance for the two
    /// leaves to disagree about what the flag means.
    #[must_use]
    pub const fn from_staging_flag(staging: bool) -> Self {
        if staging {
            Self::Staging
        } else {
            Self::Production
        }
    }

    /// Validated HTTPS directory URL (from `instant-acme` constants).
    fn url(self) -> SshCliResult<HttpsUrl> {
        let raw = match self {
            Self::Production => LetsEncrypt::Production.url(),
            Self::Staging => LetsEncrypt::Staging.url(),
        };
        Ok(HttpsUrl::try_new(raw)?)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Staging => "staging",
        }
    }
}

/// Persisted pending order (challenge phase) — resume via `order_url`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingOrder {
    /// Domain being ordered.
    pub domain: String,
    /// Directory label (`production` / `staging`).
    pub directory: String,
    /// ACME order URL (required to resume the same challenge token).
    pub order_url: AcmeOrderUrl,
    /// DNS TXT name (`_acme-challenge.<domain>`); empty when the CA asks for no challenge.
    pub dns_name: String,
    /// DNS TXT value for the challenge; empty when the CA asks for no challenge.
    pub dns_value: String,
    /// RFC 3339 UTC when the challenge was printed.
    pub created_at: Rfc3339Utc,
}

/// Account status for JSON/text output.
#[derive(Debug, Clone, Serialize)]
pub struct AccountStatus {
    /// Whether account credentials exist on disk.
    pub present: bool,
    /// Absolute path to account JSON.
    pub path: String,
    /// Directory used when account was created (if known).
    pub directory: Option<String>,
}

/// Certificate status for one domain.
#[derive(Debug, Clone, Serialize)]
pub struct DomainCertStatus {
    /// Domain leaf.
    pub domain: String,
    /// Cert PEM present.
    pub has_cert: bool,
    /// Key PEM present.
    pub has_key: bool,
    /// Pending order present.
    pub has_pending_order: bool,
    /// Absolute cert path when present.
    pub cert_path: Option<String>,
    /// Absolute key path when present.
    pub key_path: Option<String>,
}

/// Creates (or refuses if exists unless `force`) an ACME account under XDG.
///
/// # Errors
/// Returns `SshCliError::InvalidArgument` when an account already exists and `force` is not
/// set, and an error when the crypto provider is unavailable, the ACME server rejects the
/// request, or the credentials cannot be stored.
pub async fn create_account(
    config_override: Option<&Path>,
    directory: AcmeDirectory,
    contact: &[String],
    force: bool,
) -> SshCliResult<AccountStatus> {
    ensure_provider()?;
    let path = acme_account_path(config_override)?;
    if path.exists() && !force {
        return Err(SshCliError::InvalidArgument(format!(
            "ACME account already exists at {}; use --force to replace",
            path.display()
        )));
    }
    // G-AUD-06/28: require mailto contact(s) before talking to the CA.
    if contact.is_empty() {
        return Err(SshCliError::InvalidArgument(
            "ACME account create requires at least one --contact mailto:address".into(),
        ));
    }
    for c in contact {
        let c = c.trim();
        if !c.to_ascii_lowercase().starts_with("mailto:")
            || c.len() <= "mailto:".len()
            || !c.contains('@')
        {
            return Err(SshCliError::InvalidArgument(format!(
                "invalid ACME contact '{c}'; expected mailto:user@example.com"
            )));
        }
    }
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }

    let contacts: Vec<&str> = contact.iter().map(String::as_str).collect();
    let directory_url = directory.url()?;
    let (_account, credentials) = Account::builder()
        .map_err(|e| map_acme_error("ACME account builder", e))?
        .create(
            &NewAccount {
                contact: &contacts,
                terms_of_service_agreed: true,
                only_return_existing: false,
            },
            directory_url.as_str().to_owned(),
            None,
        )
        .await
        .map_err(|e| map_acme_error("ACME create account", e))?;

    write_secret_file(&path, &serde_json::to_vec_pretty(&credentials)?)?;

    let meta_path = path.with_extension("meta.json");
    let meta = serde_json::json!({
        "directory": directory.label(),
        "created_at": Rfc3339Utc::now().to_rfc3339(),
    });
    write_secret_file(&meta_path, &serde_json::to_vec_pretty(&meta)?)?;

    Ok(AccountStatus {
        present: true,
        path: path.display().to_string(),
        directory: Some(directory.label().to_owned()),
    })
}

/// Loads account presence / path without contacting ACME.
///
/// # Errors
/// Returns an error when the account path cannot be resolved.
pub fn load_account_status(config_override: Option<&Path>) -> SshCliResult<AccountStatus> {
    let path = acme_account_path(config_override)?;
    let directory = std::fs::read_to_string(path.with_extension("meta.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("directory")?.as_str().map(str::to_owned));
    Ok(AccountStatus {
        present: path.is_file(),
        path: path.display().to_string(),
        directory,
    })
}

/// Restores the stored account, which also decides which ACME server is used.
///
/// `wanted` is the server the caller asked for. It is compared before any request, so
/// `--staging` never places an order with a production account.
pub(super) async fn load_account(
    config_override: Option<&Path>,
    wanted: Option<AcmeDirectory>,
) -> SshCliResult<Account> {
    ensure_provider()?;
    let path = acme_account_path(config_override)?;
    if !path.is_file() {
        return Err(SshCliError::FileNotFound(format!(
            "ACME account missing at {}; run `ssh-cli tls acme account create`",
            path.display()
        )));
    }
    let data =
        std::fs::read_to_string(&path).map_err(|e| SshCliError::Io(e).at_path("read", &path))?;
    let replace_it = |reason: String| {
        let staging = if wanted == Some(AcmeDirectory::Staging) {
            " --staging"
        } else {
            ""
        };
        SshCliError::InvalidArgument(format!(
            "ACME account {} {reason}; run `ssh-cli tls acme account create --force{staging} \
             --contact mailto:you@example.com`",
            path.display()
        ))
    };
    // Position only: the text of the error may quote the file, which holds the account key.
    let malformed = |e: serde_json::Error| {
        replace_it(format!(
            "is not valid (line {}, column {})",
            e.line(),
            e.column()
        ))
    };
    if let Some(wanted) = wanted {
        let account: serde_json::Value = serde_json::from_str(&data).map_err(malformed)?;
        let saved = account.get("directory").and_then(serde_json::Value::as_str);
        let url = wanted.url()?;
        if saved != Some(url.as_str()) {
            return Err(replace_it(format!(
                "belongs to {}, not to {url}",
                saved.unwrap_or("a server that was not recorded")
            )));
        }
    }
    let credentials: AccountCredentials = serde_json::from_str(&data).map_err(malformed)?;
    Account::builder()
        .map_err(|e| map_acme_error("ACME account builder", e))?
        .from_credentials(credentials)
        .await
        .map_err(|e| map_acme_error("restore ACME account", e))
}

/// Starts DNS-01 order and returns challenge details (does **not** wait for DNS).
///
/// The CA may reuse a validation that is still good and ask for no challenge. The order is
/// stored all the same, with empty DNS fields, and [`super::acme_complete`] finishes it.
///
/// # Errors
/// Returns [`SshCliError::InvalidArgument`] when the domain is not valid or the stored
/// account belongs to another server, and an error when no stored account can be loaded, the
/// ACME server rejects the order or its authorization lookup, or the pending order cannot be
/// stored.
pub async fn acme_issue_print_challenge(
    config_override: Option<&Path>,
    domain: &str,
    directory: AcmeDirectory,
) -> SshCliResult<PendingOrder> {
    // Resolved first: a domain this store refuses must not cost an order at the CA.
    let dir = acme_domain_dir(config_override, domain)?;
    let account = load_account(config_override, Some(directory)).await?;
    let identifiers = vec![Identifier::Dns(domain.to_owned())];
    let mut order = account
        .new_order(&NewOrder::new(identifiers.as_slice()))
        .await
        .map_err(|e| map_acme_error("ACME new_order", e))?;

    let order_url = AcmeOrderUrl::try_new(order.url())?;
    let mut dns_name = String::new();
    let mut dns_value = String::new();

    let mut authorizations = order.authorizations();
    while let Some(result) = authorizations.next().await {
        let mut authz = result.map_err(|e| map_acme_error("ACME authz", e))?;
        match authz.status {
            AuthorizationStatus::Pending => {}
            AuthorizationStatus::Valid => continue,
            other => {
                return Err(SshCliError::InvalidArgument(format!(
                    "unexpected ACME authorization status: {other:?}"
                )));
            }
        }
        let challenge = authz
            .challenge(ChallengeType::Dns01)
            .ok_or_else(|| SshCliError::InvalidArgument("no DNS-01 challenge on order".into()))?;
        dns_name = format!("_acme-challenge.{}", challenge.identifier());
        dns_value = challenge.key_authorization().dns_value();
    }

    let pending = PendingOrder {
        domain: domain.to_owned(),
        directory: directory.label().to_owned(),
        order_url,
        dns_name,
        dns_value,
        created_at: Rfc3339Utc::now(),
    };

    write_secret_file(
        &order_json_path(&dir),
        &serde_json::to_vec_pretty(&pending)?,
    )?;

    Ok(pending)
}

/// Status for one domain or all under ACME dir.
///
/// # Errors
/// Returns an error when the ACME storage directory or the requested domain's files cannot
/// be read.
pub fn acme_status(
    config_override: Option<&Path>,
    domain: Option<&str>,
) -> SshCliResult<Vec<DomainCertStatus>> {
    if let Some(d) = domain {
        return Ok(vec![domain_status(config_override, d)?]);
    }
    acme_list(config_override)
}

/// Lists all domain directories under ACME storage.
///
/// # Errors
/// Returns an error when the TLS root cannot be resolved or the ACME storage directory cannot
/// be read.
pub fn acme_list(config_override: Option<&Path>) -> SshCliResult<Vec<DomainCertStatus>> {
    let root =
        super::paths::resolve_tls_root(config_override)?.join(crate::constants::TLS_ACME_DIR_NAME);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let unreadable = |e| SshCliError::Io(e).at_path("list", &root);
    for entry in std::fs::read_dir(&root).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if let Some(name) = entry.file_name().to_str() {
            out.push(domain_status(config_override, name)?);
        }
    }
    out.sort_by(|a, b| a.domain.cmp(&b.domain));
    Ok(out)
}

pub(super) fn domain_status(
    config_override: Option<&Path>,
    domain: &str,
) -> SshCliResult<DomainCertStatus> {
    let dir = acme_domain_dir(config_override, domain)?;
    let cert = cert_pem_path(&dir);
    let key = key_pem_path(&dir);
    let pending = order_json_path(&dir);
    Ok(DomainCertStatus {
        domain: domain.to_owned(),
        has_cert: cert.is_file(),
        has_key: key.is_file(),
        has_pending_order: pending.is_file(),
        cert_path: cert.is_file().then(|| cert.display().to_string()),
        key_path: key.is_file().then(|| key.display().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::AcmeDirectory;

    /// `--staging` must select the staging directory, and only that.
    ///
    /// The two leaves that accept the flag resolved it with their own `if staging`, so
    /// this pins the single decision point the CLI now shares. Asserting the label alone
    /// would pass on a build that returned the production URL under the staging label,
    /// so the URL is checked too.
    #[test]
    fn staging_flag_selects_the_staging_directory() {
        let staging = AcmeDirectory::from_staging_flag(true);
        assert_eq!(staging.label(), "staging");
        assert_eq!(
            staging.url().expect("staging url").as_str(),
            "https://acme-staging-v02.api.letsencrypt.org/directory"
        );

        let production = AcmeDirectory::from_staging_flag(false);
        assert_eq!(production.label(), "production");
        assert_eq!(
            production.url().expect("production url").as_str(),
            "https://acme-v02.api.letsencrypt.org/directory"
        );
        assert_ne!(staging, production, "the flag must change the directory");
    }
}
