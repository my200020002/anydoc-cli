# anydoc-cli

用 Rust + [anydoc](https://github.com/firecrawl/anydoc) 把 Word / PPT / Excel / PDF / EPUB / RTF / CSV 等文档转成 Markdown。

- 完全离线，不联网、不上传文件
- 输出到源文件**同目录、同名 `.md`**
- 同名 `.md` 已存在时，依次尝试 `_001.md`、`_002.md` …… 直到找到空位
- 支持右键「发送到」：资源管理器会把选中的文件路径传给 exe
- 支持一次选中多个文件；传文件夹时递归转换

## 文件清单

```
anydoc-cli/
├── Cargo.toml
├── src/main.rs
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
4. 转换完会在源文件旁边生成同名 `.md`；重名时自动变成 `xxx_001.md`、`xxx_002.md`。

也可以直接把 exe 拖到文件上，或命令行调用：

```
anydoc-cli.exe "D:\docs\report.docx" "D:\docs\slides.pptx"
```

`--no-pause` 可以在结束后不等待回车（适合脚本调用）。

## 说明

- 二进制用 MSVC 静态 CRT 编译，目标机器**不需要**另外安装 Visual C++ Redistributable。
- 扫描版 / 纯图片 PDF 无法转换（anydoc 本地不做 OCR），会输出失败原因。
- 日志写在 `%LOCALAPPDATA%\anydoc-cli\convert.log`。
- Release 使用仓库自带的 `GITHUB_TOKEN`，工作流已声明 `contents: write` 权限；若组织限制了 token 写入权限，需要在仓库设置里开启。
- tag 若与他人已有的 Release/标签重名，本次 Release 步骤会失败；换个 tag 重新点 Run workflow 即可。
