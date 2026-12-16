use std::collections::HashSet;

const EXCLUDED_EXTENSIONS: &[&str] = &[
    // Documents & Office
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "epub", "mobi", "rtf",
    // Archives & Compressed
    "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "zst", "lz4", "cab", "iso", "img", "dmg",
    // Images & Vector/Design
    "png", "jpg", "jpeg", "gif", "webp", "ico", "bmp", "tiff", "tif", "heic", "avif", "svg", "eps",
    "psd", "ai", "fig", "sketch", "xcf", "raw", "cr2", "nef", "icns",
    // Audio & Video
    "mp3", "mp4", "mov", "avi", "mkv", "webm", "wav", "flac", "ogg", "m4a", "aac", "wma", "opus",
    // Fonts
    "woff", "woff2", "ttf", "otf", "eot",
    // Binaries, Libraries, Bytecode, Packages
    "exe", "dll", "so", "dylib", "a", "o", "obj", "lib", "pdb", "class", "jar", "war", "ear",
    "pyc", "pyo", "wasm", "bin", "dat", "apk", "aab", "ipa", "deb", "rpm", "msi", "pkg", "swf",
    // Databases, Datasets & ML/Binary Data
    "db", "sqlite", "sqlite3", "mdb", "parquet", "arrow", "avro", "feather", "h5", "hdf5", "pkl",
    "pickle", "pt", "pth", "onnx", "safetensors", "ckpt", "pb", "tflite", "csv", "tsv", "cdf",
    "arff", "sav", "dta", "rdata", "rds", "mat", "nc", "fits",
    // 3D Models
    "fbx", "glb", "gltf", "stl", "blend", "dae", "3ds",
    // Lock, Log, Sourcemaps & Generated Build/IDE Artifacts
    "lock", "log", "map", "snap", "pbxproj", "xcworkspacedata", "xcuserstate", "bcf", "aux", "bbl",
    "blg", "fdb_latexmk", "fls", "synctex", "dvi",
];

const EXCLUDED_FILENAMES: &[&str] = &[
    "cargo.lock",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lockb",
    "bun.lock",
    "poetry.lock",
    "pipfile.lock",
    "composer.lock",
    "gemfile.lock",
    "go.sum",
    "flake.lock",
    "podfile.lock",
    "pubspec.lock",
    "uv.lock",
    "gradle.lockfile",
    "packages.lock.json",
    "shrinkwrap.yaml",
    "npm-shrinkwrap.json",
    ".ds_store",
    "thumbs.db",
];

const EXCLUDED_SUFFIXES: &[&str] = &[
    ".min.js",
    ".min.css",
    ".bundle.js",
    ".chunk.js",
    ".pb.go",
    ".g.dart",
    ".freezed.dart",
    ".designer.cs",
    ".generated.ts",
    ".generated.js",
];

const EXCLUDED_PATH_SEGMENTS: &[&str] = &[
    "node_modules",
    "vendor",
    "bower_components",
    "dist",
    "build",
    ".next",
    "target",
    "__pycache__",
    ".dart_tool",
    "pods",
];

#[derive(Debug, Clone)]
pub struct FileFilter {
    excluded_exts: HashSet<String>,
}

impl FileFilter {
    pub fn new(extra_excluded_exts: &[String]) -> Self {
        let mut excluded_exts: HashSet<String> = EXCLUDED_EXTENSIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        for ext in extra_excluded_exts {
            let norm = ext.trim().trim_start_matches('.').to_lowercase();
            if !norm.is_empty() {
                excluded_exts.insert(norm);
            }
        }
        Self { excluded_exts }
    }

    /// Returns a normalized extension label (e.g. `.rs`, `.ts`, `Dockerfile`, `(no ext)`)
    /// or `None` if the file should be excluded from LOC measurements.
    pub fn classify(&self, path: &str) -> Option<String> {
        let normalized = path.replace('\\', "/");

        let mut segments = normalized.split('/').peekable();
        let mut basename = "";
        while let Some(seg) = segments.next() {
            if segments.peek().is_some() {
                let seg_lower = seg.to_lowercase();
                if EXCLUDED_PATH_SEGMENTS.contains(&seg_lower.as_str()) {
                    return None;
                }
            } else {
                basename = seg;
            }
        }

        if basename.is_empty() {
            return None;
        }

        let base_lower = basename.to_lowercase();
        if EXCLUDED_FILENAMES.contains(&base_lower.as_str()) {
            return None;
        }
        for suffix in EXCLUDED_SUFFIXES {
            if base_lower.ends_with(suffix) {
                return None;
            }
        }

        // Recognize well-known extensionless / special build files
        if base_lower == "dockerfile" || base_lower.starts_with("dockerfile.") {
            return Some("Dockerfile".to_string());
        }
        if base_lower == "makefile" || base_lower == "gnumakefile" {
            return Some("Makefile".to_string());
        }
        if base_lower == "cmakelists.txt" {
            return Some("CMake".to_string());
        }
        if base_lower == "justfile" {
            return Some("Justfile".to_string());
        }
        if base_lower == "gemfile" {
            return Some("Gemfile".to_string());
        }
        if base_lower == "rakefile" {
            return Some("Rakefile".to_string());
        }
        if base_lower == "procfile" {
            return Some("Procfile".to_string());
        }

        // Extract extension (ignoring a leading dot on dotfiles like `.gitignore`)
        let ext = match base_lower.rfind('.') {
            Some(idx) if idx > 0 && idx + 1 < base_lower.len() => Some(&base_lower[idx + 1..]),
            _ => None,
        };

        match ext {
            Some(ext) => {
                if self.excluded_exts.contains(ext) {
                    return None;
                }
                Some(format!(".{ext}"))
            }
            None => Some("(no ext)".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_binaries_lockfiles_and_normalizes_extensions() {
        let f = FileFilter::new(&["csv".to_string()]);
        assert_eq!(f.classify("src/main.rs").as_deref(), Some(".rs"));
        assert_eq!(f.classify("App/Main.KT").as_deref(), Some(".kt"));
        assert_eq!(f.classify("docker/Dockerfile.prod").as_deref(), Some("Dockerfile"));
        assert_eq!(f.classify("Makefile").as_deref(), Some("Makefile"));
        assert_eq!(f.classify(".gitignore").as_deref(), Some("(no ext)"));

        assert_eq!(f.classify("docs/report.pdf"), None);
        assert_eq!(f.classify("assets/logo.png"), None);
        assert_eq!(f.classify("assets/icon.svg"), None);
        assert_eq!(f.classify("backup.zip"), None);
        assert_eq!(f.classify("Cargo.lock"), None);
        assert_eq!(f.classify("web/package-lock.json"), None);
        assert_eq!(f.classify("static/app.min.js"), None);
        assert_eq!(f.classify("node_modules/pkg/index.js"), None);
        assert_eq!(f.classify("data/export.csv"), None);
    }
}
