use std::net::SocketAddr;

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub database_admin_url: Option<String>,
    pub bind_addr: SocketAddr,
    pub cors_origins: Vec<String>,
    pub app_base_domain: String,
    pub cookie_secure: bool,
    pub session_ttl_hours: i64,
    pub mfa_encryption_key: [u8; 32],
    pub run_migrations_on_boot: bool,
    pub log_format: LogFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Pretty,
    Json,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable `{0}`")]
    MissingEnv(&'static str),
    #[error("invalid value for `{key}`: {reason}")]
    InvalidValue { key: &'static str, reason: String },
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| ConfigError::MissingEnv("DATABASE_URL"))?;

        let database_admin_url = std::env::var("DATABASE_ADMIN_URL")
            .ok()
            .filter(|v| !v.trim().is_empty());

        let bind_raw = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
        let bind_addr = bind_raw
            .parse::<SocketAddr>()
            .map_err(|e| ConfigError::InvalidValue {
                key: "BIND_ADDR",
                reason: e.to_string(),
            })?;

        let cors_origins = std::env::var("CORS_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://localhost:5179".to_string())
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        let app_base_domain = std::env::var("APP_BASE_DOMAIN")
            .unwrap_or_else(|_| "crewboard.com".to_string())
            .trim()
            .to_ascii_lowercase();

        let cookie_secure = std::env::var("COOKIE_SECURE")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(true);

        let session_ttl_hours = std::env::var("SESSION_TTL_HOURS")
            .unwrap_or_else(|_| "168".to_string())
            .trim()
            .parse::<i64>()
            .map_err(|e| ConfigError::InvalidValue {
                key: "SESSION_TTL_HOURS",
                reason: e.to_string(),
            })?;

        if !(1..=720).contains(&session_ttl_hours) {
            return Err(ConfigError::InvalidValue {
                key: "SESSION_TTL_HOURS",
                reason: "must be between 1 and 720 hours".into(),
            });
        }

        let mfa_key_raw = std::env::var("MFA_ENCRYPTION_KEY")
            .map_err(|_| ConfigError::MissingEnv("MFA_ENCRYPTION_KEY"))?;
        let mfa_encryption_key = decode_hex_key32(mfa_key_raw.trim()).map_err(|reason| {
            ConfigError::InvalidValue {
                key: "MFA_ENCRYPTION_KEY",
                reason,
            }
        })?;

        let run_migrations_on_boot = std::env::var("RUN_MIGRATIONS_ON_BOOT")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        let log_format = match std::env::var("LOG_FORMAT")
            .unwrap_or_else(|_| "pretty".to_string())
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "json" => LogFormat::Json,
            _ => LogFormat::Pretty,
        };

        Ok(Self {
            database_url,
            database_admin_url,
            bind_addr,
            cors_origins,
            app_base_domain,
            cookie_secure,
            session_ttl_hours,
            mfa_encryption_key,
            run_migrations_on_boot,
            log_format,
        })
    }
}

pub fn decode_hex_key32(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 {
        return Err("must be exactly 64 hex characters (32 bytes)".into());
    }
    let mut out = [0u8; 32];
    for (idx, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| "invalid UTF-8 in hex key".to_string())?;
        out[idx] = u8::from_str_radix(s, 16)
            .map_err(|_| "must contain only hexadecimal characters".to_string())?;
    }
    Ok(out)
}
