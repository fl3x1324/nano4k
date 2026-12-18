use serde::Serialize;

/// Every error that can reach the frontend. Serialized as `{ kind, message }`
/// so the UI can react to the kind (e.g. open settings on `auth`).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("No Gemini API key configured. Add one in Settings or set GEMINI_API_KEY.")]
    MissingApiKey,
    #[error("The API rejected the key: {0}")]
    Auth(String),
    #[error("Invalid request: {0}")]
    InvalidRequest(String),
    #[error("Rate limited by the API: {0}")]
    RateLimited(String),
    #[error("Gemini server error: {0}")]
    Server(String),
    #[error("Blocked: {0}")]
    Blocked(String),
    #[error("The model returned no image. {0}")]
    NoImage(String),
    #[error("Network error: {0}")]
    Network(String),
    #[error("Request timed out")]
    Timeout,
    #[error("Unexpected API response: {0}")]
    BadResponse(String),
    #[error("Keychain error: {0}")]
    Secret(String),
    #[error("Storage error: {0}")]
    Storage(String),
    #[error("Image error: {0}")]
    Image(String),
    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::MissingApiKey => "missing_api_key",
            AppError::Auth(_) => "auth",
            AppError::InvalidRequest(_) => "invalid_request",
            AppError::RateLimited(_) => "rate_limited",
            AppError::Server(_) => "server",
            AppError::Blocked(_) => "blocked",
            AppError::NoImage(_) => "no_image",
            AppError::Network(_) => "network",
            AppError::Timeout => "timeout",
            AppError::BadResponse(_) => "bad_response",
            AppError::Secret(_) => "secret",
            AppError::Storage(_) => "storage",
            AppError::Image(_) => "image",
            AppError::Other(_) => "other",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Storage(e.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Storage(e.to_string())
    }
}

impl From<image::ImageError> for AppError {
    fn from(e: image::ImageError) -> Self {
        AppError::Image(e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
