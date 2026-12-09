#![windows_subsystem = "windows"]

use cpui::{App, AppControl, Bitmap, Options, Ui};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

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
    }
}

struct Converter {
    files: Vec<PathBuf>,
    started: bool,
    /// 0..=1000，即百分比的 10 倍
    progress: Arc<AtomicUsize>,
    done: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
}

impl Converter {
    fn new(files: Vec<PathBuf>, status: String) -> Self {
        Self {
            files,
            started: false,
            progress: Arc::new(AtomicUsize::new(0)),
            done: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(status)),
        }
    }
}

fn worker(
    files: Vec<PathBuf>,
    progress: Arc<AtomicUsize>,
    done: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    waker: cpui::Waker,
) {
    // 让窗口先画出 0% 的状态
    thread::sleep(Duration::from_millis(120));

    let total = files.len();
    for (index, source) in files.iter().enumerate() {
        {
            let mut guard = status.lock().unwrap_or_else(|e| e.into_inner());
            *guard = source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }

        if let Ok(markdown) = anydoc::to_markdown(source) {
            let target = unique_output_path(source);
            let _ = fs::write(&target, markdown.as_bytes());
        }

        let value = if total == 0 {
            0
        } else {
            ((index + 1) * 1000) / total
        };
        progress.store(value, Ordering::Relaxed);
        waker.wake();
    }

    {
        let mut guard = status.lock().unwrap_or_else(|e| e.into_inner());
        *guard = "完成".to_string();
    }

    // 100% 停留 0.5 秒后退出
    thread::sleep(Duration::from_millis(500));
    done.store(true, Ordering::Relaxed);
    waker.wake();
}

impl App for Converter {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(24).gap(12).children(|ui| {
            ui.heading("anydoc-cli");
            let status = self
                .status
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            ui.text(format_args!("{}", status));
            let value = self.progress.load(Ordering::Relaxed);
            ui.progress(value as f64 / 1000.0).w(320);
            ui.text(format_args!("{}%", value / 10));
        });
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if !self.started {
            self.started = true;
            let waker = app.waker();
            let files = self.files.clone();
            let progress = Arc::clone(&self.progress);
            let done = Arc::clone(&self.done);
            let status = Arc::clone(&self.status);
            thread::spawn(move || worker(files, progress, done, status, waker));
        }

        if app.windows().is_empty() || self.done.load(Ordering::Relaxed) {
            app.quit();
        }
    }
}

fn main() -> Result<(), cpui::Error> {
    let raw: Vec<OsString> = env::args_os().skip(1).collect();
    let mut inputs: Vec<PathBuf> = Vec::new();

    for arg in raw {
        if arg.to_string_lossy().starts_with("--") {
            continue;
        }
        inputs.push(PathBuf::from(arg));
    }

    let mut found = Vec::new();
    for input in &inputs {
        collect_files(input, &mut found);
    }
    let files: Vec<PathBuf> = found.into_iter().filter(|p| is_supported(p)).collect();

    let status = if files.is_empty() {
        "没有可转换的文件".to_string()
    } else {
        "准备转换...".to_string()
    };

    let icon = Bitmap::from_png(include_bytes!("../assets/icon.png"))
        .expect("embedded icon.png should be a valid PNG");
    let options = Options::new("anydoc-cli")
        .size(380, 150)
        .resizable(false)
        .centered()
        .icon(icon);

    cpui::run(options, Converter::new(files, status))
}
