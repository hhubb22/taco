use thiserror::Error;

pub type ProviderResult<T> = Result<T, ProviderError>;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("transport error: {0}")]
    Transport(String),

    #[error("request timed out")]
    Timeout,

    #[error("rate limited (retry_after_secs: {retry_after_secs:?})")]
    RateLimited { retry_after_secs: Option<u64> },

    #[error("unauthorized: invalid or missing credentials")]
    Unauthorized,

    #[error("forbidden: insufficient permissions")]
    Forbidden,

    #[error("invalid request: {reason}")]
    InvalidRequest { reason: String },

    #[error("resource not found")]
    NotFound,

    #[error("provider server error (status: {status:?})")]
    ServerError { status: Option<u16> },

    #[error("provider unavailable, please retry later")]
    Unavailable,

    #[error("operation canceled")]
    Canceled,

    #[error("response parse error: {reason}")]
    Parse { reason: String },

    #[error("unsupported model: {model}")]
    UnsupportedModel { model: String },

    #[error("misconfiguration: {reason}")]
    Configuration { reason: String },
}

pub trait Provider {
    fn name(&self) -> &'static str;

    /// Translate a batch of subtitle lines from `from` to `to`.
    /// The implementor should preserve order and length of the returned vector.
    fn translate_batch(
        &self,
        model: &str,
        from: &str,
        to: &str,
        lines: &[String],
    ) -> ProviderResult<Vec<String>>;
}
