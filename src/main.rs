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

/// 探测文件是否正被其他进程占用。
/// Windows 下以「不允许任何共享」的方式打开：只要别人还开着句柄就会失败。
#[cfg(windows)]
fn is_file_locked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;

    fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .is_err()
}

#[cfg(not(windows))]
fn is_file_locked(_path: &Path) -> bool {
    false
}

fn push_warning(warnings: &Arc<Mutex<Vec<String>>>, message: String) {
    let mut guard = warnings.lock().unwrap_or_else(|e| e.into_inner());
    guard.push(message);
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
    /// 被占用 / 转换失败的文件，展示在窗口里提醒用户
    warnings: Arc<Mutex<Vec<String>>>,
    /// 用户点击「确认并关闭」后置位，才允许退出
    confirm_quit: Arc<AtomicBool>,
}

impl Converter {
    fn new(files: Vec<PathBuf>, status: String) -> Self {
        Self {
            files,
            started: false,
            progress: Arc::new(AtomicUsize::new(0)),
            done: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(status)),
            warnings: Arc::new(Mutex::new(Vec::new())),
            confirm_quit: Arc::new(AtomicBool::new(false)),
        }
    }
}

fn worker(
    files: Vec<PathBuf>,
    progress: Arc<AtomicUsize>,
    done: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    warnings: Arc<Mutex<Vec<String>>>,
    waker: cpui::Waker,
) {
    // 让窗口先画出 0% 的状态
    thread::sleep(Duration::from_millis(120));

    let total = files.len();
    for (index, source) in files.iter().enumerate() {
        let name = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        {
            let mut guard = status.lock().unwrap_or_else(|e| e.into_inner());
            *guard = name.clone();
        }

        // 文件被别的程序打开时，先不要读写，避免生成 0 字节的 md
        if is_file_locked(source) {
            push_warning(&warnings, format!("{}：文件被占用，已跳过", name));
        } else {
            match anydoc::to_markdown(source) {
                // 空结果一律不落盘，否则会把目标 md 写成 0 字节
                Ok(markdown) if !markdown.is_empty() => {
                    let target = unique_output_path(source);
                    if let Err(err) = fs::write(&target, markdown.as_bytes()) {
                        push_warning(
                            &warnings,
                            format!("{}：写入 md 失败（{}）", name, err),
                        );
                    }
                }
                Ok(_) => {
                    push_warning(
                        &warnings,
                        format!("{}：转换结果为空，未生成 md", name),
                    );
                }
                Err(err) => {
                    push_warning(&warnings, format!("{}：转换失败（{}）", name, err));
                }
            }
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

    // 100% 停留 0.5 秒后进入待确认状态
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

            let warnings = self
                .warnings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if !warnings.is_empty() {
                ui.alert(format_args!(
                    "有 {} 个文件未完成转换，请检查后手动关闭：",
                    warnings.len()
                ));
                for warning in warnings.iter().take(8) {
                    ui.text(format_args!("• {}", warning));
                }
                if warnings.len() > 8 {
                    ui.text(format_args!("…… 等共 {} 项", warnings.len()));
                }
                // 处理结束后才允许关闭，避免中途退出打断其余文件
                if self.done.load(Ordering::Relaxed)
                    && ui.button("确认并关闭").primary().clicked()
                {
                    self.confirm_quit.store(true, Ordering::Relaxed);
                }
            }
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
            let warnings = Arc::clone(&self.warnings);
            thread::spawn(move || worker(files, progress, done, status, warnings, waker));
        }

        let warnings_exist = !self
            .warnings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        let should_quit = app.windows().is_empty()
            || self.confirm_quit.load(Ordering::Relaxed)
            || (self.done.load(Ordering::Relaxed) && !warnings_exist);

        if should_quit {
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
        .size(460, 340)
        .resizable(true)
        .centered()
        .icon(icon);

    cpui::run(options, Converter::new(files, status))
}
