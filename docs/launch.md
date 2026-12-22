# 手机与 Windows 启动指南

| 你想做什么 | 使用哪个版本 | 从哪里开始 |
| --- | --- | --- |
| 在 Android 手机、iPhone 或 Windows 上玩 1913 战役 | 浏览器原版 | [在线游玩](https://wgss.vercel.app/) · [存档与本地启动](#手机和电脑玩原版) |
| 在 Windows 上安装和试用玩法插件 | 新版《万国史诗》 | [Windows 安装和启动](#windows-桌面客户端) |
| 在 Android 8.0 及以上的 ARM 手机上试用玩法插件 | 新版《万国史诗》 | [Android 安装和调试](#android-原生客户端) |

从 [GitHub Releases](https://github.com/jcw690290/WanGuoShiShi/releases) 查看发布资产。以下文件名对应当前发行工作流，历史版本提供的文件可能不同。iOS 暂无原生应用。浏览器战役和插件会话分别存档，不能互相导入。

## 选择下载文件

| 文件 | 适用场景 |
| --- | --- |
| `WGSS-Kernel-Lab-Setup-x64.exe` | Windows x64 标准版，随附四个开局组合及兼容包 |
| `WGSS-Pure-Setup-x64.exe` | Windows x64 纯版，安装后自行导入游戏组合 |
| `WGSS-Kernel-Lab-android-arm.apk` | Android 8.0 以上 ARM 设备，包含随附包 |
| `WGSS-Collections.zip` | 单独获取[随附插件](../official%20plugins/README.md#按组合选择文件)，解压后按组合导入 |
| `WGSS-Mode-SDK.zip` | 在仓库外制作模式和界面，解压后从 `sdk/council/README.md` 开始 |
| `wgss-plugin.exe` | Windows 命令行校验工具。可在 PowerShell 执行 `.\wgss-plugin.exe check .\example.wgss-plugin`，将示例文件名换成实际路径 |

Windows 两个版本使用相同的应用标识和数据目录。切换到纯版会保留已有插件和存档。验证首次安装请使用空用户环境，切换版本前先[备份存档和原包](plugins.md#保存换组合和恢复)。

## 手机和电脑玩原版

1. 用手机上的 Chrome 或 Safari、电脑上的 Edge 或 Chrome 打开 **<https://wgss.vercel.app/>**。不用安装 Node.js。手机建议横屏，单指拖动、双指缩放，轻点选州。
2. 选择「新游戏」→「剧本模式」，选国后开始执政。初次体验也可选「新手模式」。开局暂停，先推进一周查看变化。
3. 在「政务」保存。下次用同一设备、同一浏览器、同一网址打开，点击「继续游戏」。避免使用无痕窗口或清除站点数据，手机和电脑不会自动同步。

若网址显示 Kernel Lab 启动提示，说明该站点当前提供的是新版前端。请查看 [Legacy 原版仓库](https://github.com/jcw690290/WangGuoShiShi-Legacy#开始游戏) 的部署和本地启动说明。切换网址不会搬走旧站点的数据，也无法直接读取原网址下的存档。

在 Windows 本机运行原版，请下载 [Legacy 源码](https://github.com/jcw690290/WangGuoShiShi-Legacy/archive/refs/heads/main.zip)，解压后进入含 `package.json` 的目录。安装 Node.js 24 LTS，在 PowerShell 执行以下命令。

```powershell
npm.cmd ci
npm.cmd run dev
```

电脑打开 <http://localhost:5173/>。手机里的 `localhost` 指向手机自己。手机访问电脑上的自建站点请使用受信任的 HTTPS，普通局域网 HTTP 可能无法调用新建战役需要的 `crypto.randomUUID()`。Android 通过 USB 访问本地服务的方法见 [Legacy 手机说明](https://github.com/jcw690290/WangGuoShiShi-Legacy#手机访问本地游戏)。

## Windows 桌面客户端

以下步骤适用于 Windows 10/11 x64。想玩完整浏览器战役请看[原版说明](#手机和电脑玩原版)。

从上表选择一个 Windows 安装程序，双击安装，再从开始菜单打开 **万国史诗**。缺少 WebView2 时，安装器会联网下载。标准版可从「新游戏」选择组合，纯版先[导入插件](plugins.md)。

### 从源码运行的准备工作

1. 安装 [Node.js 24 LTS](https://nodejs.org/) 和 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)。在安装器中勾选「使用 C++ 的桌面开发」，确保包含 MSVC x64/x86 工具和 Windows SDK。
2. 确认已安装 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。系统已有时可跳过。安装 [rustup](https://rustup.rs/)，选择默认 MSVC 工具链。更多说明见 [Tauri Windows 前置条件](https://v2.tauri.app/start/prerequisites/#windows)。
3. [下载新版源码](https://github.com/jcw690290/WanGuoShiShi/archive/refs/heads/main.zip) 并解压。打开同时包含 `package.json`、`Cargo.toml`、`src-tauri` 的文件夹，在地址栏输入 `powershell` 并回车。安装工具后请重新开终端。

### 启动与复用

```powershell
node --version
rustup show
npm.cmd ci
npm.cmd run lab
```

首次启动会按 [rust-toolchain.toml](../rust-toolchain.toml) 下载 Rust 工具链、构建前端并编译宿主。等待「万国史诗」窗口出现。以后在同一目录执行 `npm.cmd run lab` 即可。拉取代码后若依赖锁文件变化，先重新执行 `npm.cmd ci`。

**检查启动是否成功**　点击「新游戏」「开始游戏」，检查 1913 年地图，推进一天。返回主菜单后可继续[导入插件](plugins.md)。不需要先安装示例包。

要生成可重复启动的本机优化版，先完成上述依赖安装，再执行以下命令。默认目标目录下可双击 `wgss-host.exe`，保留同目录的运行库。

```powershell
npm.cmd run lab:build
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
.\src-tauri\target\release\wgss-host.exe
```

| 现象 | 处理 |
| --- | --- |
| 提示禁止运行 npm.ps1 | 使用上面的 `npm.cmd`，无需改变系统执行策略 |
| 找不到 link.exe、缺少 Windows SDK | 在 Visual Studio Installer 补齐 C++ 工作负载并重开终端。用 `rustup show` 核对主机为 `x86_64-pc-windows-msvc` |
| 提示缺少 dist-lab | 先在仓库根目录运行 `npm.cmd run lab:build`，再构建 Rust 宿主 |
| 只打开了网页，无法开始游戏 | 检查是否下载了新版仓库，使用 `npm.cmd run lab`。单独打开 HTML 无法调用原生接口 |

## 客户端显示

《万国史诗》（Epic of the World）仅提供横屏界面。竖向窗口中只显示旋转提示，切回横屏后继续当前会话。主菜单按实际经过的时间播放 12 分钟的昼夜循环，系统开启减少动态效果时停留在清晨。主标题用朱雀仿宋，其余中文用霞鹜文楷。英文优先使用本机 Georgia，未安装时使用系统衬线字体。[字体来源和许可](../src/kernel-lab/public/fonts/README.md)。

## Android 原生客户端

在发布页下载 `WGSS-Kernel-Lab-android-arm.apk`。同一份 APK 支持 32 位和 64 位 ARM 手机，最低为 Android 8.0（API 26）。系统如提示授权，允许下载 APK 的浏览器或文件管理器安装应用。若界面无法显示，请更新手机上的 Android System WebView 或提供 WebView 的 Chrome，再重新打开应用。把 `.wgss-plugin` 文件存到手机，在应用里点「插件」「导入插件」，勾选玩法并开始新游戏。

### 从源码调试

以下步骤供开发者使用。Android 工程由 Tauri 在本机生成。最低系统版本写在 `src-tauri/tauri.conf.json`，实际游玩仍需设备验收。

1. 完成上面的 Windows 工具安装。按 [Tauri Android 前置条件](https://v2.tauri.app/start/prerequisites/#android) 安装 Android Studio、JDK、SDK Platform、Build-Tools、Platform-Tools、Command-line Tools、NDK (Side by side) 和 CMake。
2. 在 PowerShell 设置环境变量。以下使用 Android Studio 默认路径。若有多个 NDK，在最后一项指向你安装的具体版本目录。新开终端需要重新设置会话变量。

```powershell
$env:JAVA_HOME = "$env:ProgramFiles\Android\Android Studio\jbr"
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory
$env:NDK_HOME = "$env:ANDROID_HOME\ndk\替换为上面列出的版本号"
$env:Path = "$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:Path"
```

3. 在新版仓库根目录执行以下命令。首次生成工程后可跳过 `android init`。通过 `npm run tauri` 运行 Android 开发或构建命令前，脚本会将生成工程的 MainActivity 设为双向横屏。如直接使用 Gradle，请先运行 `node scripts/android-landscape.mjs`。前端发生变化时重新运行 `lab:build`。

```powershell
npm.cmd ci
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
npm.cmd run lab:build
npm.cmd run tauri -- android init
```

4. 在手机开发者选项中开启 USB 调试，使用数据线连接电脑并确认授权。执行 `adb devices`，设备状态应为 `device`。然后执行以下命令，按提示选择设备。

```powershell
npm.cmd run tauri -- android dev
```

若只需构建 ARM64 调试 APK，可执行 `npm.cmd run tauri -- android build --debug --apk --target aarch64`，以终端打印的 APK 路径为准。调试包不能当作已验收的发布版。iPhone 暂无原生启动验证记录，请用 Safari 访问网页版。

## 发布安装包

[`Kernel Lab packages`](../.github/workflows/client-release.yml) 在匹配路径的 PR 或手动运行时构建两个 Windows 安装程序、命令行工具和临时签名的 Android 测试包，可从对应 Actions 运行下载。测试包的签名会变化，正式安装请使用 Releases 的 APK。

首次正式发布前，在 GitHub 仓库的 **Settings → Secrets and variables → Actions** 配置 `ANDROID_KEYSTORE_BASE64`（PKCS#12 密钥库的 Base64）、`ANDROID_KEYSTORE_PASSWORD`（密钥库密码）、`ANDROID_KEY_ALIAS`（密钥别名）和 `ANDROID_KEY_PASSWORD`（密钥密码）。妥善离线备份密钥库，后续版本沿用同一签名。将 `src-tauri/tauri.conf.json` 的应用版本设为本次版本，并推送对应标签，例如 `v0.1.0`。标签发布时，两个 Windows 构建和 Android 验签、架构等检查全部通过后，发布任务运行 `python3 scripts/package-plugins.py packages` 生成两个 ZIP，并将表中六项上传至同一条 Release。

如果已经发布过正式 APK，请沿用原签名密钥。新密钥不能直接覆盖旧签名的安装。Base64 编码后的密钥库与原文件同样敏感，请勿粘贴到聊天、日志或提交记录中。

如果还没有发布密钥，可在仓库目录外用 JDK 自带的 `keytool` 生成。下例适用于 Windows PowerShell，使用已登录且能管理该仓库 Secrets 的 GitHub CLI。生成时设置一个密码，最后两次提示都填这个密码。

```powershell
keytool -genkeypair -storetype PKCS12 -keystore wgss-android-release.p12 -alias wgss-release -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Epic of the World"
[Convert]::ToBase64String([IO.File]::ReadAllBytes((Resolve-Path wgss-android-release.p12).Path)) | gh secret set ANDROID_KEYSTORE_BASE64 --repo jcw690290/WanGuoShiShi
gh secret set ANDROID_KEY_ALIAS --body wgss-release --repo jcw690290/WanGuoShiShi
gh secret set ANDROID_KEYSTORE_PASSWORD --repo jcw690290/WanGuoShiShi
gh secret set ANDROID_KEY_PASSWORD --repo jcw690290/WanGuoShiShi
```

## 验证范围

构建结果请按提交核对 [Actions](https://github.com/jcw690290/WanGuoShiShi/actions)。安装、显示缩放、触控和后台恢复需要在目标设备另行验证。Linux 宿主与 IPC 的复验步骤见[内核总览](kernel/README.md)。
