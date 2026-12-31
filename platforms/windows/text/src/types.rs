//! Which files the text editor opens, and opening them. The file manager, the dock, the search and the island include this
//! file too (`#[path]`), so it needs nothing but the standard library.
#![allow(dead_code)]

/// A type of file that is text.
pub struct Type {
    pub ext: &'static str,
    /// How the page colours and shows it.
    pub lang: &'static str,
    /// Opened by a double click in our own parts and counted among the defaults. The rest have a better program (a web
    /// page, a table) or would run (a script), so they are only offered in "Open with".
    pub main: bool,
}
const fn t(ext: &'static str, lang: &'static str, main: bool) -> Type {
    Type { ext, lang, main }
}
pub const TYPES: &[Type] = &[
    t("txt", "text", true),
    t("md", "markdown", true),
    t("json", "json", true),
    t("yaml", "yaml", true),
    t("yml", "yaml", true),
    t("toml", "toml", true),
    t("xml", "xml", true),
    t("ini", "ini", true),
    t("log", "log", true),
    t("conf", "ini", true),
    t("cfg", "ini", true),
    t("env", "ini", true),
    t("properties", "ini", true),
    t("markdown", "markdown", true),
    t("jsonc", "jsonc", true),
    t("json5", "jsonc", true),
    t("jsonl", "jsonl", true),
    t("ndjson", "jsonl", true),
    t("webmanifest", "json", true),
    t("sql", "sql", true),
    t("css", "css", true),
    t("scss", "css", true),
    t("ts", "ts", true),
    t("tsx", "tsx", true),
    t("jsx", "jsx", true),
    t("mjs", "js", true),
    t("cjs", "js", true),
    t("rs", "rust", true),
    t("go", "go", true),
    t("java", "java", true),
    t("kt", "kotlin", true),
    t("swift", "swift", true),
    t("c", "cpp", true),
    t("h", "cpp", true),
    t("cpp", "cpp", true),
    t("hpp", "cpp", true),
    t("cs", "csharp", true),
    t("php", "php", true),
    t("rb", "ruby", true),
    t("lua", "lua", true),
    t("sh", "shell", true),
    t("ps1", "powershell", true),
    t("diff", "diff", true),
    t("patch", "diff", true),
    t("srt", "text", true),
    t("vtt", "text", true),
    t("nfo", "text", true),
    t("lock", "toml", true),
    t("csv", "csv", false),
    t("tsv", "csv", false),
    t("html", "html", false),
    t("htm", "html", false),
    t("svg", "xml", false),
    t("js", "js", false),
    t("py", "python", false),
    t("bat", "text", false),
    t("cmd", "text", false),
    t("reg", "ini", false),
    t("inf", "ini", false),
];
/// Files known by their whole name.
const NAMES: &[(&str, &str)] = &[
    (".gitignore", "ini"),
    (".gitattributes", "ini"),
    (".gitconfig", "ini"),
    (".dockerignore", "ini"),
    (".editorconfig", "ini"),
    (".npmrc", "ini"),
    (".env", "ini"),
    (".prettierrc", "yaml"),
    (".bashrc", "shell"),
    ("dockerfile", "docker"),
    ("makefile", "text"),
    ("license", "text"),
    ("readme", "text"),
    ("hosts", "ini"),
    ("package-lock.json", "json"),
    ("tsconfig.json", "jsonc"),
    ("jsconfig.json", "jsonc"),
    ("yarn.lock", "yaml"),
    ("poetry.lock", "toml"),
];
fn name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase()
}
/// The language of a file by its name, and whether it is ours by default.
pub fn kind(path: &str) -> Option<(&'static str, bool)> {
    let n = name(path);
    if let Some((_, l)) = NAMES.iter().find(|(k, _)| *k == n) {
        return Some((l, true));
    }
    if n.starts_with(".env.") {
        return Some(("ini", true));
    }
    let (stem, ext) = n.rsplit_once('.')?;
    TYPES.iter().find(|t| !stem.is_empty() && t.ext == ext).map(|t| (t.lang, t.main))
}

/// Whether the editor is switched on: `text` in `island.cfg`, on without the key.
pub fn on() -> bool {
    let cfg = std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join(r"Ultra Accessories\island.cfg"));
    let text = cfg.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    !String::from_utf8_lossy(&text).lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim() == "text" && v.trim() == "0"))
}
/// Opens a text file in the editor. False when it is not one of the main types, the editor is off or this program is only
/// one part of Ultra Accessories: then Windows is to open it.
pub fn edit(path: &str) -> bool {
    if !kind(path).is_some_and(|k| k.1) || !on() || !std::path::Path::new(path).is_file() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().starts_with("ultraaccessories")) && std::process::Command::new(exe).arg("--text").arg(path).spawn().is_ok()
}
