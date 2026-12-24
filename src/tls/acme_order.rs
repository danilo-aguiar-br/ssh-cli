// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Second ACME step: answer the challenge, request the certificate and install the pair.
//!
//! Every stage leaves on disk what the next run needs, so a lost answer or a crash is
//! repaired by running `tls acme complete` again.

use std::path::Path;
use std::time::{Duration, Instant};

use instant_acme::{
    AuthorizationStatus, ChallengeStatus, ChallengeType, Error, Order, OrderStatus, RetryPolicy,
};
use rcgen::{CertificateParams, CertificateSigningRequest, DistinguishedName, KeyPair};
use serde::{Deserialize, Serialize};

use super::acme::{domain_status, load_account, DomainCertStatus, PendingOrder};
use super::acme_error_map::{acme_type_leaf, map_acme_error};
use super::paths::{
    acme_domain_dir, order_json_path, order_key_json_path, write_pem_pair, write_secret_file,
};
use crate::domain::AcmeOrderUrl;
use crate::errors::{SshCliError, SshCliResult};

/// Longest wait for the CA in each of the two polls of [`acme_complete`].
pub(super) const POLL_TIMEOUT_MS: u64 = 30_000;

/// One question every 2 s, unless the CA names another time in `Retry-After`.
///
/// The policy of the crate waits 250 ms, doubles each time and gives up when the next wait
/// would pass the deadline: 0.25 + 0.5 + 1 + 2 + 4 + 8 = 15.75 s, because 16 s more pass
/// 30 s. The last question leaves at 7.75 s, too early for a slow DNS check. With a fixed
/// step it leaves about 26 s in, after 13 waits.
const POLL: RetryPolicy = RetryPolicy::new()
    .initial_delay(Duration::from_secs(2))
    .backoff(1.0)
    .timeout(Duration::from_millis(POLL_TIMEOUT_MS));

/// Longest wait for the reason of a refusal. It takes one request, and the refusal is
/// reported without the reason rather than held back by a CA that stopped answering.
const REASON_TIMEOUT: Duration = Duration::from_secs(5);

/// Private key of a certificate that was requested but not installed yet.
#[derive(Serialize, Deserialize)]
struct OrderKey {
    /// The key is only good for the order it was created for.
    order_url: AcmeOrderUrl,
    /// PKCS#8 private key.
    key_pem: String,
}

/// Completes ACME after DNS TXT is published, from whatever state the order is in.
///
/// `deadline` is when the caller drops this future. It only shortens the search for the
/// reason of a refusal, so that the refusal is returned before that.
///
/// # Errors
/// Returns `SshCliError::FileNotFound` when no pending order exists for `domain`,
/// `SshCliError::InvalidArgument` when the order can only be replaced by a new one, and an
/// error when the ACME server rejects the order or the certificate cannot be stored.
pub async fn acme_complete(
    config_override: Option<&Path>,
    domain: &str,
    deadline: Instant,
) -> SshCliResult<DomainCertStatus> {
    let dir = acme_domain_dir(config_override, domain)?;
    let pending = load_pending_order(&dir, domain)?;
    let account = load_account(config_override, None).await?;
    // Resuming reads the order from the server, so this state is current.
    let mut order = account
        .order(pending.order_url.to_string_owned())
        .await
        .map_err(|e| map_acme_error("ACME resume order", e))?;

    // `poll_ready` stops only at `Ready` or `Invalid`: on an order that was already
    // finalized it would wait until its deadline.
    let mut status = order.state().status;
    if status == OrderStatus::Pending {
        let refused = answer_challenges(&mut order).await?;
        let polled = order.poll_ready(&POLL).await;
        status = match (polled, refused) {
            (Ok(status), _) => status,
            // The crate returns the reason alone; the arm below adds the expected record.
            (Err(_), _) if order.state().status == OrderStatus::Invalid => OrderStatus::Invalid,
            (Err(Error::Timeout(_)), Some(refused)) => return Err(refused),
            (Err(e), _) => return Err(map_acme_error("ACME poll_ready", e)),
        };
    }

    let saved_key = load_order_key(&dir, &pending.order_url)?;
    let key_pem = match status {
        OrderStatus::Ready => {
            let (key_pem, request) = certificate_request(&mut order, saved_key).await?;
            // On disk before the request leaves: the answer may be lost, the key may not.
            let saved = OrderKey {
                order_url: pending.order_url,
                key_pem,
            };
            write_secret_file(&order_key_json_path(&dir), &serde_json::to_vec(&saved)?)?;
            order
                .finalize_csr(request.der())
                .await
                .map_err(|e| map_acme_error("ACME finalize", e))?;
            saved.key_pem
        }
        OrderStatus::Processing | OrderStatus::Valid => saved_key.ok_or_else(|| {
            SshCliError::InvalidArgument(format!(
                "the order was finalized but its private key was not saved; run \"ssh-cli tls \
                 acme issue --domain {domain} --print-challenge\" and then \"complete\""
            ))
        })?,
        OrderStatus::Pending | OrderStatus::Invalid => {
            let left = deadline.saturating_duration_since(Instant::now());
            let reason = refusal_reason(&mut order);
            let reason = tokio::time::timeout(left.min(REASON_TIMEOUT), reason)
                .await
                .unwrap_or_default();
            // Empty when the CA asked for no challenge.
            let expected = if pending.dns_value.is_empty() {
                String::new()
            } else {
                format!(
                    "; expected DNS TXT {} = {}",
                    pending.dns_name, pending.dns_value
                )
            };
            return Err(SshCliError::InvalidArgument(format!(
                "the ACME order cannot be completed (status={status:?}){reason}{expected}; run \
                 \"ssh-cli tls acme issue --domain {domain} --print-challenge\" to start a new one"
            )));
        }
    };

    let cert_chain_pem = order
        .poll_certificate(&POLL)
        .await
        .map_err(|e| map_acme_error("ACME poll_certificate", e))?;
    write_pem_pair(&dir, cert_chain_pem.as_bytes(), key_pem.as_bytes())?;

    // Only now, and `order.json` last: while it exists, `complete` can be repeated.
    for path in [order_key_json_path(&dir), order_json_path(&dir)] {
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!(
                err = %e,
                path = %path.display(),
                "finished ACME order file was left behind"
            );
        }
    }
    domain_status(config_override, domain)
}

/// Why the CA refused the order, ready to be appended to a message.
///
/// A CA may give the reason in the challenge only, which takes one more request. A failure
/// there only loses the detail.
async fn refusal_reason(order: &mut Order) -> String {
    if let Some(error) = &order.state().error {
        return format!(": {error}");
    }
    let mut reason = String::new();
    let mut authorizations = order.authorizations();
    while let Some(Ok(authz)) = authorizations.next().await {
        for error in authz.challenges.iter().filter_map(|c| c.error.as_ref()) {
            reason.push_str(&format!(": {error}"));
        }
    }
    reason
}

/// Tells the CA that the DNS record of every open authorization is ready to be checked.
///
/// `Some` holds the refusal of a CA that is already checking. It only matters when the
/// order does not move on.
async fn answer_challenges(order: &mut Order) -> SshCliResult<Option<SshCliError>> {
    let mut refused = None;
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
        let mut challenge = authz
            .challenge(ChallengeType::Dns01)
            .ok_or_else(|| SshCliError::InvalidArgument("no DNS-01 challenge".into()))?;
        // An earlier run was cut while the CA was checking. A second answer would be
        // refused, or start another check, and failed checks count for its rate limit.
        if challenge.status != ChallengeStatus::Pending {
            continue;
        }
        if let Err(e) = challenge.set_ready().await {
            let in_progress = is_already_in_progress(&e);
            let error = map_acme_error("ACME set_ready", e);
            if !in_progress {
                return Err(error);
            }
            refused = Some(error);
        }
    }
    Ok(refused)
}

/// Whether the CA may have refused an answer because it already has one.
///
/// Some CAs show the challenge as pending while they check it. Pebble then answers 400
/// `malformed`, and Boulder 409.
fn is_already_in_progress(error: &Error) -> bool {
    let Error::Api(problem) = error else {
        return false;
    };
    match problem.status {
        Some(409) => true,
        Some(400) => {
            let leaf = acme_type_leaf(problem.r#type.as_deref().unwrap_or_default());
            leaf.eq_ignore_ascii_case("malformed")
        }
        _ => false,
    }
}

/// Builds the certificate request for the names of `order` and the key that signs it.
///
/// A key saved for this order is used again: the request that carried it may have been
/// accepted, and the certificate of that request matches no other key.
async fn certificate_request(
    order: &mut Order,
    saved_key: Option<String>,
) -> SshCliResult<(String, CertificateSigningRequest)> {
    let mut names = Vec::new();
    let mut identifiers = order.identifiers();
    while let Some(result) = identifiers.next().await {
        let identifier = result.map_err(|e| map_acme_error("ACME identifiers", e))?;
        names.push(identifier.to_string());
    }

    let refused =
        |e: rcgen::Error| SshCliError::InvalidArgument(format!("ACME certificate request: {e}"));
    let key = match saved_key.and_then(|pem| KeyPair::from_pem(&pem).ok()) {
        Some(key) => key,
        None => KeyPair::generate().map_err(refused)?,
    };
    let mut params = CertificateParams::new(names).map_err(refused)?;
    params.distinguished_name = DistinguishedName::new();
    let request = params.serialize_request(&key).map_err(refused)?;
    Ok((key.serialize_pem(), request))
}

fn load_pending_order(dir: &Path, domain: &str) -> SshCliResult<PendingOrder> {
    let path = order_json_path(dir);
    if !path.is_file() {
        return Err(SshCliError::FileNotFound(format!(
            "no pending ACME order for {domain}; run `tls acme issue --domain {domain} --print-challenge` first"
        )));
    }
    let data = std::fs::read(&path).map_err(|e| SshCliError::Io(e).at_path("read", &path))?;
    serde_json::from_slice(&data).map_err(|e| {
        SshCliError::InvalidArgument(format!(
            "pending ACME order {} is not valid: {e}; run `tls acme issue --domain {domain} --print-challenge` again",
            path.display()
        ))
    })
}

/// Key saved for `order_url`; `None` when there is none, or it belongs to another order.
fn load_order_key(dir: &Path, order_url: &AcmeOrderUrl) -> SshCliResult<Option<String>> {
    let path = order_key_json_path(dir);
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(SshCliError::Io(e).at_path("read", &path)),
    };
    let saved = serde_json::from_slice::<OrderKey>(&data).ok();
    Ok(saved
        .filter(|saved| saved.order_url == *order_url)
        .map(|saved| saved.key_pem))
}
