//! `folio://localhost/<absolute path>`: rendered output (a Reveal.js deck and its `_files/`
//! folder) for the in-app viewer.
//!
//! The asset protocol can't do this: `convertFileSrc` percent-encodes the whole path, slashes
//! included, so the page's relative links (`lec1_files/libs/revealjs/...`) resolve to the wrong
//! place and the deck stays blank. Here the path keeps its folders, so relative links work.
//! Only files inside an opened project are served.

use std::path::{Path, PathBuf};

use tauri::http::{header, Response, StatusCode};

/// Decode `%XX` escapes in a URL path. `None` for malformed escapes or non-UTF-8 results.
pub fn decode_path(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("eot") => "application/vnd.ms-fontobject",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("pdf") => "application/pdf",
        Some("txt" | "csv") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The file a request names, if it is a file inside one of `roots`.
pub fn resolve(roots: &[PathBuf], uri_path: &str) -> Option<PathBuf> {
    let p = PathBuf::from(decode_path(uri_path)?);
    if !p.is_absolute() {
        return None;
    }
    let canon = p.canonicalize().ok()?;
    (canon.is_file() && roots.iter().any(|r| canon.starts_with(r))).then_some(canon)
}

/// Answer a `folio://` request.
pub fn respond(roots: &[PathBuf], uri_path: &str) -> Response<Vec<u8>> {
    let found = resolve(roots, uri_path).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b)));
    match found {
        Some((p, body)) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime(&p))
            .header(header::CACHE_CONTROL, "no-store")
            .body(body)
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain")
            .body(b"not found".to_vec())
            .unwrap(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_paths() {
        assert_eq!(decode_path("/Users/kj/My%20Course/slides/lec%E0%B8%81.html").as_deref(), Some("/Users/kj/My Course/slides/lecก.html"));
        assert_eq!(decode_path("/a/b.html").as_deref(), Some("/a/b.html"));
        assert_eq!(decode_path("/a%2"), None);
        assert_eq!(decode_path("/a%zz"), None);
    }

    #[test]
    fn serves_only_files_inside_a_root() {
        let base = std::env::temp_dir().join(format!("folio-pages-test-{}", std::process::id()));
        let root = base.join("course");
        std::fs::create_dir_all(root.join("slides/lec1_files/libs")).unwrap();
        std::fs::write(root.join("slides/lec1.html"), "<html>deck</html>").unwrap();
        std::fs::write(root.join("slides/lec1_files/libs/reveal.js"), "x").unwrap();
        std::fs::write(base.join("secret.txt"), "no").unwrap();
        let root = root.canonicalize().unwrap();
        let roots = vec![root.clone()];
        let url = |p: &Path| p.to_string_lossy().replace(' ', "%20");

        let ok = respond(&roots, &url(&root.join("slides/lec1.html")));
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(ok.body(), b"<html>deck</html>");
        let js = respond(&roots, &url(&root.join("slides/lec1_files/libs/reveal.js")));
        assert_eq!(js.headers()[header::CONTENT_TYPE], "text/javascript; charset=utf-8");

        // outside the project, through `..`, a folder, or a missing file: 404
        let outside = base.canonicalize().unwrap().join("secret.txt");
        assert_eq!(respond(&roots, &url(&outside)).status(), StatusCode::NOT_FOUND);
        let dotdot = format!("{}/../secret.txt", url(&root));
        assert_eq!(respond(&roots, &dotdot).status(), StatusCode::NOT_FOUND);
        assert_eq!(respond(&roots, &url(&root.join("slides"))).status(), StatusCode::NOT_FOUND);
        assert_eq!(respond(&roots, &url(&root.join("nope.html"))).status(), StatusCode::NOT_FOUND);
        assert_eq!(respond(&roots, "relative/path.html").status(), StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(&base);
    }
}
