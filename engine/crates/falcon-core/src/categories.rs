//! Automatic categories, chosen from the file's extension (or its content type when it has none).

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Category {
    pub key: &'static str,
    /// Folder name under the main downloads folder.
    pub folder: &'static str,
    pub extensions: &'static [&'static str],
}

pub const CATEGORIES: &[Category] = &[
    Category {
        key: "video",
        folder: "Video",
        extensions: &["mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "3gp", "ts", "m2ts", "vob", "ogv", "rm", "rmvb", "asf", "qt"],
    },
    Category { key: "music", folder: "Music", extensions: &["mp3", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus", "wma", "aif", "aiff", "ra", "mka", "mid", "midi"] },
    Category {
        key: "documents",
        folder: "Documents",
        extensions: &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt", "csv", "epub", "mobi", "djvu", "md", "pps", "ppsx", "tex"],
    },
    Category {
        key: "compressed",
        folder: "Compressed",
        extensions: &["zip", "rar", "7z", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "zst", "tar", "iso", "img", "cab", "arj", "lz", "lzh", "z", "ace", "r00", "r01", "001", "dmg"],
    },
    Category { key: "programs", folder: "Programs", extensions: &["exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "apk", "bat", "cmd", "deb", "rpm", "jar", "appimage", "pkg"] },
    Category { key: "general", folder: "", extensions: &[] },
];

pub fn by_key(key: &str) -> &'static Category {
    CATEGORIES.iter().find(|c| c.key == key).unwrap_or(&CATEGORIES[CATEGORIES.len() - 1])
}

/// Picks a category for a file name. `overrides` lets the user add extensions to a category
/// (from settings): pairs of (extension, category key), checked first.
pub fn classify(file_name: &str, content_type: Option<&str>, overrides: &[(String, String)]) -> &'static str {
    let lower = file_name.to_lowercase();
    // "archive.tar.gz" → "gz"; "name" → ""
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    if !ext.is_empty() {
        if let Some((_, k)) = overrides.iter().find(|(e, _)| e.trim_start_matches('.').eq_ignore_ascii_case(ext)) {
            return by_key(k).key;
        }
        if let Some(c) = CATEGORIES.iter().find(|c| c.extensions.contains(&ext)) {
            return c.key;
        }
        // split archives like name.part1.rar / name.r12 / name.z01
        if (ext.starts_with('r') || ext.starts_with('z')) && ext.len() == 3 && ext[1..].chars().all(|c| c.is_ascii_digit()) {
            return "compressed";
        }
    }
    match content_type.map(|c| c.split(';').next().unwrap_or("").trim().to_ascii_lowercase()) {
        Some(ct) if ct.starts_with("video/") => "video",
        Some(ct) if ct.starts_with("audio/") => "music",
        Some(ct) if ct == "application/pdf" || ct.starts_with("text/") => "documents",
        Some(ct) if ct.contains("zip") || ct.contains("compressed") || ct.contains("x-tar") || ct.contains("x-7z") || ct.contains("x-rar") => "compressed",
        Some(ct) if ct.contains("msdownload") || ct.contains("x-msi") || ct.contains("android.package") => "programs",
        _ => "general",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_categories() {
        assert_eq!(classify("Ubuntu-26.04.iso", None, &[]), "compressed");
        assert_eq!(classify("film.MKV", None, &[]), "video");
        assert_eq!(classify("محاضرة.pdf", None, &[]), "documents");
        assert_eq!(classify("setup.exe", None, &[]), "programs");
        assert_eq!(classify("song.mp3", None, &[]), "music");
        assert_eq!(classify("backup.r07", None, &[]), "compressed");
        assert_eq!(classify("data", Some("video/mp4"), &[]), "video");
        assert_eq!(classify("data.bin", None, &[]), "general");
        assert_eq!(classify("model.gguf", None, &[("gguf".into(), "programs".into())]), "programs");
    }
}
