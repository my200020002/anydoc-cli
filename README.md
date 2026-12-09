# anydoc-cli

用 Rust + [anydoc](https://github.com/firecrawl/anydoc) 把 Word / PPT / Excel / PDF / EPUB / RTF / CSV 等文档转成 Markdown，界面基于 [cpui](https://github.com/DEEIX-AI/cpui)。

- 完全离线，不联网、不上传文件
- **图形界面，无黑色控制台窗口**；窗口在屏幕中央打开，带自定义图标（标题栏和任务栏）
- 进度条：单文件从 0% 到 100%；多文件按完成数比例递增；到 100% 后停留 0.5 秒自动退出
- 输出到源文件**同目录、同名 `.md`**
- 同名 `.md` 已存在时，依次尝试 `_001.md`、`_002.md` …… 直到找到空位
- 支持右键「发送到」：资源管理器会把选中的文件路径传给 exe
- 支持一次选中多个文件；传文件夹时递归转换
- 仅转换支持的格式，其余文件直接忽略

## 文件清单

```
anydoc-cli/
├── Cargo.toml
├── build.rs
├── src/main.rs
├── assets/icon.png
├── assets/icon.ico
├── install_sendto.bat
├── .gitignore
└── .github/workflows/build.yml
```

## 在 GitHub 上编译（无需本地 Rust）

1. 新建一个 GitHub 仓库（公开或私有均可）。
2. 把上面这些文件按原路径上传到仓库（`.github` 是隐藏目录，要连目录一起传）。
3. 打开仓库的 **Actions** 标签页，找到 **Build anydoc-cli (Windows x64)**。
4. 点击 **Run workflow** → 选 `main` → 在 **tag** 输入框填版本号（例如 `v1.0.0`）；**留空则自动用 `yyyyMMddHHmmss` 作为 tag** → 点 **Run workflow**。
5. 等任务跑完（绿色对勾），有两个下载入口：
   - 本次运行页面底部 **Artifacts**：`anydoc-cli-windows-x64`（zip）；
   - 仓库 **Releases** 页面：同名 Release，包含 `anydoc-cli.exe`、`install_sendto.bat` 和 `anydoc-cli-windows-x64.zip`。
6. 解压得到 `anydoc-cli.exe` 和 `install_sendto.bat`。

## 在离线电脑上使用

1. 用 U 盘把这两个文件拷到不能联网的电脑，放在同一个文件夹。
2. 双击 `install_sendto.bat`，它会把 exe 复制到：
   `%APPDATA%\Microsoft\Windows\SendTo\`
3. 右键任意文档 → **发送到** → **anydoc-cli**。
4. 出现一个小窗口显示进度，转完自动关闭。
5. 转换完会在源文件旁边生成同名 `.md`；重名时自动变成 `xxx_001.md`、`xxx_002.md`。

也可以直接把 exe 拖到文件上，或用命令行传入路径：

```
anydoc-cli.exe "D:\docs\report.docx" "D:\docs\slides.pptx"
```

程序不输出控制台内容，也不需要任何命令行参数。

## 说明

- 二进制用 MSVC 静态 CRT 编译，目标机器**不需要**另外安装 Visual C++ Redistributable。
- 图标分两处：`assets/icon.ico` 由 `build.rs` 在编译时写入 exe 资源段，决定**桌面 / 资源管理器 / 任务栏**的文件图标（七种尺寸，16–256）；`assets/icon.png` 嵌入程序内部，决定**运行时窗口**标题栏图标。两者都不依赖外部文件。
- 如果桌面上仍显示旧图标，是 Windows 图标缓存未刷新：右键桌面 → 刷新（F5），或注销后重新登录。
- 扫描版 / 纯图片 PDF 无法转换（anydoc 本地不做 OCR）；失败文件会被跳过，不影响其余文件，进度继续推进。
- 本版本没有日志功能，也不会写 `convert.log`。
- Release 使用仓库自带的 `GITHUB_TOKEN`，工作流已声明 `contents: write` 权限；若组织限制了 token 写入权限，需要在仓库设置里开启。
- tag 若与他人已有的 Release/标签重名，本次 Release 步骤会失败；换个 tag 重新点 Run workflow 即可。
