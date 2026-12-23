use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

/// An error that is safe to show to the person using the site.
#[derive(Debug)]
pub struct Fail(pub StatusCode, pub String);

pub type Res<T> = Result<T, Fail>;

pub fn bad(msg: impl Into<String>) -> Fail {
    Fail(StatusCode::BAD_REQUEST, msg.into())
}
pub fn denied(msg: impl Into<String>) -> Fail {
    Fail(StatusCode::FORBIDDEN, msg.into())
}
pub fn conflict(msg: impl Into<String>) -> Fail {
    Fail(StatusCode::CONFLICT, msg.into())
}
pub fn missing(what: &str) -> Fail {
    Fail(StatusCode::NOT_FOUND, format!("{what} not found."))
}
/// Logs the cause and tells the visitor only that something broke.
pub fn broken(cause: impl std::fmt::Display) -> Fail {
    eprintln!("error: {cause}");
    Fail(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong on the server. Nothing was saved, so you can try again.".into(),
    )
}

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<rusqlite::Error> for Fail {
    fn from(e: rusqlite::Error) -> Self {
        broken(e)
    }
}
