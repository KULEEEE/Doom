use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    io::Read,
    path::{Path as FsPath, PathBuf},
};

const LIMIT: usize = 32 * 1024 * 1024;

fn save(app: &Shared, turn: i64, bytes: &[u8]) -> Result<(), String> {
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[255, 216, 255]) {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return Err("Unsupported generated image".into());
    };
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    app.db().map_err(|e| e.1)?.execute(
        "INSERT INTO generated_images(turn,digest,mime,original) VALUES(?,?,?,?) ON CONFLICT(turn,digest) DO NOTHING",
        params![turn,digest.as_ref(),mime,bytes],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn directory(thread: &str) -> Option<PathBuf> {
    let id = Uuid::parse_str(thread).ok()?;
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".codex")))?;
    Some(home.join("generated_images").join(id.to_string()))
}

pub fn inline(app: &Shared, turn: i64, data: &str) -> Result<(), String> {
    let data = data
        .split_once(";base64,")
        .map_or(data, |(_, encoded)| encoded);
    if data.len() > LIMIT.div_ceil(3) * 4 {
        return Err("Generated image is too large".into());
    }
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| "Invalid generated image data")?;
    save(app, turn, &bytes)
}

// Code-mode generation saves its results in the new app-server thread's directory.
pub fn import(app: &Shared, turn: i64, dir: &FsPath) -> Result<usize, String> {
    let metadata = match fs::symlink_metadata(dir) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_dir() {
        return Err("Invalid generated image directory".into());
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("png" | "jpg" | "jpeg" | "webp")
        ) && entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            paths.push(path);
        }
    }
    paths.sort();
    for path in &paths {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > LIMIT {
            return Err("Generated image is too large".into());
        }
        save(app, turn, &bytes)?;
    }
    Ok(paths.len())
}

pub async fn image(State(app): State<Shared>, Path(id): Path<i64>) -> Result<Response, Error> {
    let (mime, bytes): (String, Vec<u8>) = app
        .db()?
        .query_row(
            "SELECT mime,original FROM generated_images WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(missing)?;
    Ok(image_response(&mime, bytes))
}

pub async fn preview(State(app): State<Shared>, Path(id): Path<i64>) -> Result<Response, Error> {
    tokio::task::spawn_blocking(move || {
        if let Some((mime, bytes)) = app
            .db()?
            .query_row(
                "SELECT mime,preview FROM generated_image_previews WHERE image_id=?",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get(1)?)),
            )
            .optional()?
        {
            return Ok(image_response(&mime, bytes));
        }
        let (mime, original, digest): (String, Vec<u8>, Vec<u8>) = app
            .db()?
            .query_row(
                "SELECT mime,original,digest FROM generated_images WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(missing)?;
        let Some((format, bytes)) = thumbnail(&original) else {
            return Ok(image_response(&mime, original));
        };
        app.db()?.execute(
            "INSERT OR IGNORE INTO generated_image_previews(image_id,mime,preview) SELECT id,?,? FROM generated_images WHERE id=? AND digest=?",
            params![format, &bytes, id, digest],
        )?;
        Ok(image_response(format, bytes))
    })
    .await
    .map_err(|_| Error(StatusCode::INTERNAL_SERVER_ERROR, "미리보기 오류"))?
}

fn thumbnail(original: &[u8]) -> Option<(&'static str, Vec<u8>)> {
    let decoded = ::image::load_from_memory(original).ok()?;
    if decoded.width().max(decoded.height()) <= 640 {
        return None;
    }
    let small = decoded.thumbnail(640, 640);
    let format = if small.color().has_alpha() && small.to_rgba8().pixels().any(|p| p[3] != 255) {
        ::image::ImageFormat::Png
    } else {
        ::image::ImageFormat::Jpeg
    };
    let mut encoded = std::io::Cursor::new(Vec::new());
    small.write_to(&mut encoded, format).ok()?;
    let bytes = encoded.into_inner();
    (bytes.len() < original.len()).then_some((format.to_mime_type(), bytes))
}

fn image_response(mime: &str, bytes: Vec<u8>) -> Response {
    (
        [
            (axum::http::header::CONTENT_TYPE, mime),
            (axum::http::header::CACHE_CONTROL, "private, no-store"),
            (axum::http::header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response()
}
