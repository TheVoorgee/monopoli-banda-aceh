use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;
use uuid::Uuid;

const SESSION_TTL: Duration = Duration::from_secs(12 * 60 * 60);
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);
const MAX_FAILED_ATTEMPTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminAuthError {
    NotConfigured,
    RateLimited(u64),
    InvalidPassword,
    Unauthorized,
}

#[derive(Clone)]
pub struct AdminAuth {
    password: Option<String>,
    sessions: Arc<Mutex<HashMap<String, Instant>>>,
    failed_attempts: Arc<Mutex<Vec<Instant>>>,
}

impl AdminAuth {
    pub fn from_env() -> Self {
        let password = std::env::var("ADMIN_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self::new(password)
    }

    pub fn new(password: Option<String>) -> Self {
        Self {
            password: password
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            failed_attempts: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.password.is_some()
    }

    pub async fn login(&self, candidate: &str) -> Result<String, AdminAuthError> {
        let Some(expected) = self.password.as_deref() else {
            return Err(AdminAuthError::NotConfigured);
        };

        let now = Instant::now();
        {
            let mut attempts = self.failed_attempts.lock().await;
            attempts.retain(|t| now.duration_since(*t) < RATE_LIMIT_WINDOW);
            if attempts.len() >= MAX_FAILED_ATTEMPTS {
                let oldest = attempts[0];
                let wait = RATE_LIMIT_WINDOW
                    .saturating_sub(now.duration_since(oldest))
                    .as_secs()
                    .max(1);
                return Err(AdminAuthError::RateLimited(wait));
            }
        }

        if !constant_time_eq(expected.as_bytes(), candidate.as_bytes()) {
            self.failed_attempts.lock().await.push(now);
            return Err(AdminAuthError::InvalidPassword);
        }

        self.failed_attempts.lock().await.clear();
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let mut sessions = self.sessions.lock().await;
        sessions.retain(|_, exp| *exp > now);
        sessions.insert(token.clone(), now + SESSION_TTL);
        Ok(token)
    }

    pub async fn verify_bearer(&self, auth_header: Option<&str>) -> Result<String, AdminAuthError> {
        if !self.is_enabled() {
            return Err(AdminAuthError::NotConfigured);
        }
        let Some(raw) = auth_header else {
            return Err(AdminAuthError::Unauthorized);
        };
        let token = raw
            .strip_prefix("Bearer ")
            .or_else(|| raw.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(AdminAuthError::Unauthorized)?;

        let now = Instant::now();
        let mut sessions = self.sessions.lock().await;
        sessions.retain(|_, exp| *exp > now);
        if sessions.contains_key(token) {
            Ok(token.to_string())
        } else {
            Err(AdminAuthError::Unauthorized)
        }
    }

    pub async fn logout(&self, token: &str) {
        self.sessions.lock().await.remove(token);
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn disabled_without_password() {
        let auth = AdminAuth::new(None);
        assert!(!auth.is_enabled());
        assert_eq!(auth.login("anything").await, Err(AdminAuthError::NotConfigured));
        assert_eq!(
            auth.verify_bearer(Some("Bearer abc")).await,
            Err(AdminAuthError::NotConfigured)
        );
    }

    #[tokio::test]
    async fn login_verify_logout_and_rate_limit_work() {
        let auth = AdminAuth::new(Some("rahasia-aceh".into()));
        assert!(auth.is_enabled());

        for _ in 0..MAX_FAILED_ATTEMPTS {
            assert_eq!(auth.login("salah").await, Err(AdminAuthError::InvalidPassword));
        }
        assert!(matches!(
            auth.login("rahasia-aceh").await,
            Err(AdminAuthError::RateLimited(_))
        ));

        let fresh = AdminAuth::new(Some("rahasia-aceh".into()));
        let token = fresh.login("rahasia-aceh").await.unwrap();
        assert_eq!(
            fresh
                .verify_bearer(Some(&format!("Bearer {token}")))
                .await
                .unwrap(),
            token
        );
        fresh.logout(&token).await;
        assert_eq!(
            fresh.verify_bearer(Some(&format!("Bearer {token}"))).await,
            Err(AdminAuthError::Unauthorized)
        );
    }
}
