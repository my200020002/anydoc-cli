use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = "1.0.0";

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "doc", "docx", "docm",
    "ppt", "pps", "pot", "pptx", "pptm", "ppsx", "ppsm",
    "xls", "xlsx", "xlsm", "xlsb",
    "odt", "ods", "odp",
    "rtf", "epub", "csv", "pdf",
];

fn is_supported(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

fn log_line(message: &str) {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        let dir = Path::new(&local).join("anydoc-cli");
        if fs::create_dir_all(&dir).is_ok() {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("convert.log"))
                .and_then(|mut f| writeln!(f, "{} - {}", ts, message));
        }
    }
}

/// 同名 .md 已存在时，依次尝试 name_001.md、name_002.md ... 直到找到空位。
fn unique_output_path(source: &Path) -> PathBuf {
    let parent = source.parent().unwrap_or_else(|| Path::new("."));
    let name = source.file_name().unwrap_or_default().to_string_lossy();
    let name_ref: &str = name.as_ref();
    let cut = source
        .extension()
        .map(|e| e.to_string_lossy().len() + 1)
        .unwrap_or(0);
    let stem = if cut <= name_ref.len() {
        &name_ref[..name_ref.len() - cut]
    } else {
        name_ref
    };

    let mut candidate = parent.join(format!("{}.md", stem));
    if !candidate.exists() {
        return candidate;
    }

    let mut index: u32 = 1;
    loop {
        candidate = parent.join(format!("{}_{:03}.md", stem, index));
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

fn collect_files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        out.push(path.to_path_buf());
    } else if path.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                collect_files(&entry.path(), out);
            }
        }
    } else {
        println!("  [SKIP] path not found: {}", path.display());
    }
}

fn print_help() {
    println!("Usage:");
    println!("  Drop files onto anydoc-cli.exe, or right-click a file -> Send to -> anydoc-cli");
    println!("  anydoc-cli.exe <file> [file ...] [--no-pause]");
    println!();
    println!("Output: same folder as source, same name with .md.");
    println!("If the .md exists, tries _001.md, _002.md, ... until a free name is found.");
    println!("Conversion is fully offline and uses the anydoc Rust engine.");
}

fn main() {
    let raw: Vec<OsString> = env::args_os().skip(1).collect();
    let mut no_pause = false;
    let mut inputs: Vec<PathBuf> = Vec::new();

    for arg in raw {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            "--no-pause" => no_pause = true,
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("anydoc-cli {}", VERSION);
                return;
            }
            _ if text.starts_with("--") => {
                println!("  [SKIP] unknown option: {}", text);
            }
            _ => inputs.push(PathBuf::from(arg)),
        }
    }

    println!("anydoc-cli v{} | offline | anydoc Rust engine", VERSION);
    println!();

    if inputs.is_empty() {
        print_help();
    } else {
        let mut found = Vec::new();
        for input in &inputs {
            collect_files(input, &mut found);
        }

        let todo: Vec<PathBuf> = found.into_iter().filter(|p| is_supported(p)).collect();

        if todo.is_empty() {
            println!("No supported documents found.");
            println!("Supported: doc/docx/pdf/pptx/xlsx/odt/rtf/epub/csv etc.");
        } else {
            println!("{} file(s) to convert", todo.len());
            println!();

            let mut ok = 0usize;
            let mut failed = 0usize;

            for source in &todo {
                let started = Instant::now();
                let file_name = source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();

                match anydoc::to_markdown(source) {
                    Ok(markdown) => {
                        let target = unique_output_path(source);
                        let target_name = target
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        match fs::write(&target, markdown.as_bytes()) {
                            Ok(_) => {
                                ok += 1;
                                println!(
                                    "  [OK]   {} -> {} ({:.2}s)",
                                    file_name,
                                    target_name,
                                    started.elapsed().as_secs_f64()
                                );
                                log_line(&format!("[OK] {} -> {}", source.display(), target.display()));
                            }
                            Err(e) => {
                                failed += 1;
                                println!("  [FAIL] {} : write error: {}", file_name, e);
                                log_line(&format!("[FAIL] {} : write error: {}", source.display(), e));
                            }
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        println!("  [FAIL] {} : {}", file_name, e);
                        log_line(&format!("[FAIL] {} : {}", source.display(), e));
                    }
                }
            }

            println!();
            println!("====================================================");
            println!("Total {} | OK {} | Failed {}", todo.len(), ok, failed);
            println!("Log: %LOCALAPPDATA%\\anydoc-cli\\convert.log");
            println!("====================================================");
        }
    }

    if !no_pause {
        println!();
        println!("Press Enter to exit...");
        let mut buffer = String::new();
        let _ = io::stdin().read_line(&mut buffer);
    }
}
