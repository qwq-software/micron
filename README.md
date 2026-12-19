<div align="center">

<img src="apps/desktop/icons/Micron.png" width="88" height="88" alt="Micron">

# Micron

**在本地绘制界面、串联原型，连同设计说明一起交付。**

[项目主页](https://qwq-software.github.io/micron/) · [下载桌面版](https://github.com/qwq-software/micron/releases/latest) · [快速开始](#快速开始) · [设计流程](#设计流程) · [开发交付](#开发交付) · [代码预览](#代码预览) · [本地数据](#本地数据) · [文件交换](#文件交换) · [开发与测试](#开发与测试)

<img src="assets/readme/micron.png" width="100%" alt="Micron 编辑器示意图，画布上并排展示蓝色与橙色的 Micron 系列海报">

<sub>Micron · 基于桌面截图制作的设计示意图 · <a href="assets/readme/editor.png">查看空白画布原图</a></sub>

</div>

Micron 是一款用 Rust 和 Native Shell 构建的桌面界面设计工具。你可以在同一份工程里绘制矢量图形、复用组件、制作交互原型，并为开发者导出资源。新建和编辑本地工程无需登录。

## 快速开始

从 [GitHub Releases](https://github.com/qwq-software/micron/releases) 下载对应平台的文件，并与同一版本的 `SHA256SUMS.txt` 核对。

| 平台 | 运行方式 |
| --- | --- |
| macOS 13 及以上 | 解压 Universal ZIP，将 Micron.app 移到「应用程序」。支持 Apple 芯片与 Intel，采用临时签名，未经 Apple 公证 |
| Windows x64 | 直接运行便携版 EXE，需要 WebView2 Runtime。文件未签名 |
| Linux x64 | 在配有 GTK 4 和 WebKitGTK 6 的桌面环境中解压 tar.gz，运行 `./Micron/micron`。构建环境为 Ubuntu 24.04 |

### 从源码运行

安装稳定版 Rust 和对应平台的构建工具，在仓库根目录运行应用。

| 系统 | 构建环境 |
| --- | --- |
| macOS | Xcode Command Line Tools |
| Windows | Visual Studio C++ Build Tools、MSVC、Windows SDK 和 WebView2 Runtime |
| Linux | GTK 4、WebKitGTK 6.0 开发包、pkg-config 和系统编译器 |

```sh
cargo run --locked -p micron
```

第一次打开时创建个人工程。按 `F` 拖出画框，再按 `R` 在画框内画一个矩形。选中矩形后，在右侧修改填充或圆角，保存为 `.micron`。

## 设计流程

| 目标 | 操作 |
| --- | --- |
| 绘制图形 | 用钢笔创建路径，拖动锚点和贝塞尔手柄，给闭合区域上色 |
| 复用界面 | 把图层组合成组件，通过实例、变量和自动布局维护多个状态 |
| 验证交互 | 在原型面板连接画框，设置触发条件和过渡，在时间轴调整关键帧 |
| 记录实现 | 在 Spec 中编写说明或导入 Markdown，在 Code 中预览 HTML + CSS 或 WGSL |
| 交付资源 | 在开发模式查看选区属性，按需导出 PNG、SVG、PDF 或 HTML |

## 开发交付

以登录页为例，把默认状态和密码错误状态分成两个画框。在 Spec 里写清楚错误提示出现的条件，以及重试时需要保留哪些输入。

1. **标记画框**。按 `Shift + D` 进入开发模式，选中画框，点击右侧标题旁的 `</>`，添加交付说明并确认。
2. **定位设计**。左侧「可供开发」显示文件中的标记数量。切换页面后，在「可供开发的设计」中点击缩略图，画布会定位到对应画框。
3. **检查实现**。选中错误提示文本，在右侧检查字号、颜色和间距。切到代码视图，按需复制 CSS 或 JSON。
4. **确认完成**。回到画框，通过标题旁的状态按钮将设计标记为完成。

「插件」面板从本机已安装的插件中查找工具，也可以按最近使用或收藏筛选。

## 本地数据

| 路径 | 内容 |
| --- | --- |
| `~/.micron/projects` | 本地工程与版本记录，可由 `MICRON_PROJECTS_DIR` 改写 |
| `~/.micron/settings.json` | 语言、主题和偏好，可由 `MICRON_SETTINGS_DIR` 改写设置目录 |
| `~/.micron/catalog.json` | 导入的素材和插件目录 |

在「素材 → 资源库」导入目录 JSON 或插件，在「工具」中运行。可参照[示例目录](tests/ui/catalog.json)和[目录校验逻辑](crates/micron-catalog/src/lib.rs)。AI 服务、远程 HTML 资源和更新检查可能访问网络。

要让本机工具通过 MCP 操作当前工程，在面板中启用本机访问，将 Micron 可执行文件与参数 `--mcp` 配置为 stdio 服务。用 `editor_inspect` 获取最新修订号，提交后重新读取。仅对可信客户端开放此权限。

## 代码预览

在 Files 中编辑，切到 Browser 预览。HTML 片段支持内联 CSS、媒体查询和 CSS 动画。完整页面可以保留自己的样式。资源请内嵌，预览禁用脚本和外部网络加载。Windows 需要 WebView2，Linux 构建需要 WebKitGTK 6.0。

首次打开空白 Code 图层时，选择 HTML + CSS 或着色器（WGSL）。每个图层只编辑一种格式。已有内容会直接按原格式打开，另一种格式可在新图层中使用。

WGSL 使用 Native Shell 的 `fn shade(uv: vec2f) -> vec4f` 入口。通过 `nsh.size` 获取视图尺寸，`nsh.scale` 获取像素比例。读取 `nsh.time` 的动画可暂停、继续，静态着色器无需持续重绘。

## 文件交换

用 `.micron` 保留工程、资源和版本信息。与其他工具交换时，先保留原稿，再导出副本。复杂组件、第三方效果和原型行为需要在目标客户端复核。

可选命令行工具使用 Node.js 24。测试自动构建 Rust 转换器，示例中的输出文件需使用新路径。

```sh
npm ci --prefix tools/fig --ignore-scripts
npm test --prefix tools/fig
node tools/fig/cli.mjs import input.fig design.micron
node tools/fig/cli.mjs export design.micron output.fig
```

## 开发与测试

| 目录 | 职责 |
| --- | --- |
| [apps/desktop](apps/desktop) | 画布、手势、检查器、工作区和平台适配 |
| [crates](crates) | 文档模型、矢量几何、文件交换、导出和插件 |
| [tests/ui](tests/ui) | 空白工程与预置场景的界面回归 |
| [tests/integration](tests/integration) | 独立进程和协议集成测试 |

```sh
python3 scripts/check_locales.py
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p micron-fig large_component_exchange -- --ignored
```

FIG 测试在内存中生成多页文档、实例覆盖和矢量网络。大规模测试展开 113,313 个图层，单独运行以控制内存占用。测试无需私人设计稿。界面测试使用 Native Shell CLI 0.9.0，执行 `sh scripts/test-ui.sh` 会创建独立的临时目录。

发行构建使用 `cargo build --release --locked -p micron`。在有图形会话的 macOS 上执行 `sh scripts/verify.sh` 可继续检查界面、应用签名与本地 MCP。其他平台的打包步骤见[分发工作流](.github/workflows/package.yml)。

运行 `python3 scripts/source_zip.py` 在 `target/` 下生成带版本号的源码 ZIP 并打印 SHA-256。源码包包含测试和锁文件，不含依赖缓存、编译产物或部署凭据。

字体、图标与色板的来源及第三方声明已汇总到 [NOTICE.txt](NOTICE.txt)，分发时请随包保留。
