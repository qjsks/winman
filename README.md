# WinMan

用 Rust 写、GPU 原生绘制的 Windows「设备管理器 + 资源管理器」二合一工具。

思路参考 [Ray-lea/Argus](https://github.com/Ray-lea/Argus)：纯 Rust、直接调 Win32 API、不套 WebView 浏览器内核，界面交给 GPU 渲染。

![资源管理器](docs/explorer.png)

![设备管理器](docs/devices.png)

## 下载

[Releases](https://github.com/qjsks/winman/releases) 里有编译好的单文件 `winman.exe`（约 4.4 MB，无需运行库）。


## 特性

### 资源管理器
- 盘符侧栏：卷标、类型、剩余 / 总容量与占用条
- 目录浏览：后退 / 前进 / 上一级 / 地址栏回车跳转 / 刷新
- 文件列表：名称、大小、修改时间、类型；按列排序、升序降序切换
- 双击文件夹进入、双击文件用系统关联程序打开
- 新建文件夹、删除到回收站（`SHFileOperation` + `FOF_ALLOWUNDO`）
- 显示 / 隐藏系统隐藏项
- 底部显示选中项的完整路径，点击复制

### 设备管理器
- 用 `SetupAPI`（`SetupDiGetClassDevs` / `SetupDiEnumDeviceInfo` / `SetupDiGetDeviceRegistryProperty`）枚举**当前在位的 PnP 设备**
- 按设备类别分组（类名自动翻成中文：显示适配器 / 网络适配器 / 通用串行总线控制器 ……）
- 用 `CM_Get_DevNode_Status` 读状态位与问题代码，异常设备醒目标红 / 标黄
- 关键字筛选（设备名、实例 ID）
- 「只看有问题的设备」开关
- 详情面板：名称、类别、制造商、驱动键、状态、实例 ID（点击复制）

## 技术栈

| 部分 | 用的东西 |
| --- | --- |
| 窗口 / UI | `eframe` + `egui` 0.31 |
| 渲染后端 | **glow（OpenGL 3.3+）**，GPU 加速，不依赖 WebView2 |
| Win32 调用 | `windows-sys` 0.59（SetupAPI / CFGMGR32 / Shell / FileSystem） |
| 工具链 | Rust `x86_64-pc-windows-gnu` + MinGW-w64 UCRT64 |

为什么用 OpenGL 而不是 wgpu/GPU 新 API：老机器（如 Ivy Bridge 核显）没有 Vulkan/DX12，但 OpenGL 3.3 一定有。egui 的 glow 后端在 Intel HD 4000 这类老核显上能跑满帧。

## 构建

需要 Rust（GNU 工具链）+ MinGW-w64。Windows 上没有 MSVC 时，用 MSYS2 的 ucrt64 工具链即可。

```powershell
# 1) Rust（国内用 rsproxy 镜像）
$env:RUSTUP_DIST_SERVER="https://rsproxy.cn"
$env:RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
rustup-init.exe -y --default-toolchain stable-x86_64-pc-windows-gnu --profile minimal

# 2) MinGW-w64（任选其一）
#    - winlibs 单包解压
#    - 或 MSYS2 ucrt64 的 gcc/binutils/crt/headers/winpthreads/gmp/mpfr/mpc/isl/zlib/zstd

# 3) 把 mingw64\bin 加进 PATH 后
cargo build --release
```

产物：`target\release\winman.exe`

### 踩坑记录（Windows + 中文路径）

1. **MinGW 的 `ld.exe` 用系统 ANSI 代码页（GBK）解析命令行**，而 rustc 传的是 UTF-8。项目路径或 `CARGO_HOME` 只要含中文，链接阶段就会报一堆 `cannot find D:\xxx…` 的乱码路径。→ 项目和 Rust 环境都放纯 ASCII 路径（如 `D:\rust\`）即可。
2. **cargo 走 schannel 报 `CRYPT_E_REVOCATION_OFFLINE`**（访问不到 CRL 吊销服务器）：在 `$CARGO_HOME/config.toml` 里加
   ```toml
   [http]
   check-revoke = false
   ```
3. **链接器 / gcc 报 `Cannot create temporary file in %TEMP%: Permission denied`**：把 `TMP` / `TEMP` 指到一个可写目录。

## 许可

MIT
