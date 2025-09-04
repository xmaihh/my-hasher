# My Hasher - 基于插件的哈希计算器

一个使用 Rust + egui 开发的现代化哈希计算器，支持通过插件系统扩展多种哈希算法。

## 特性

- 🚀 **纯 Rust 实现** - 使用 egui 构建的原生桌面应用
- 🔌 **插件系统** - 支持动态加载哈希算法插件
- 📁 **批量处理** - 支持同时计算多个文件的哈希值
- 📝 **文本哈希** - 支持直接输入文本计算哈希
- 📊 **多种导出格式** - 支持 TXT、CSV、JSON 格式导出
- 🎯 **跨平台** - 支持 Windows、Linux、macOS
- ⚡ **高性能** - 优化的插件加载和哈希计算
- 🛡️ **安全隔离** - 插件错误不会影响主程序稳定性

## 项目结构

```
my-hasher/
├─ hasher-gui/                # 主程序
│    ├─ src/
│    │   ├─ main.rs           # 主程序入口和UI
│    │   ├─ plugin_api.rs     # 插件API定义
│    │   └─ plugin_loader.rs  # 插件加载器
│    └─ Cargo.toml
├─ plugins/                   # 插件目录
│    ├─ md5_plugin/           # MD5插件
│    └─ sha256_plugin/        # SHA256插件
├─ docs/                      # 文档
└─ README.md
```

## 快速开始

### 构建主程序

```bash
cd hasher-gui
cargo build --release
```

### 构建插件

```bash
# 构建MD5插件
cd plugins/md5_plugin
cargo build --release

# 构建SHA256插件
cd plugins/sha256_plugin
cargo build --release
```

### 运行程序

```bash
cd hasher-gui
cargo run --release
```

## 使用说明

### 基本操作

1. **选择算法** - 在下拉菜单中选择要使用的哈希算法
2. **选择文件** - 点击"选择文件"按钮选择要计算哈希的文件
3. **文本输入** - 在"文本哈希"区域直接输入要计算的文本
4. **计算哈希** - 点击"计算哈希"按钮开始计算
5. **查看结果** - 在结果区域查看哈希值，可以复制或导出

### 高级功能

- **批量处理** - 可以同时选择多个文件进行哈希计算
- **结果导出** - 支持将结果导出为 TXT、CSV、JSON 格式
- **插件管理** - 查看已加载的插件信息，支持重新加载插件

## 插件开发

### 插件API

每个插件必须实现以下C ABI函数：

```rust
// 获取插件信息
#[no_mangle]
pub unsafe extern "C" fn plugin_get_info() -> CPluginInfo;

// 计算哈希值
#[no_mangle]
pub unsafe extern "C" fn plugin_hash_data(data: *const u8, len: usize) -> CHashResult;

// 释放字符串内存
#[no_mangle]
pub unsafe extern "C" fn plugin_free_string(ptr: *mut c_char);
```

### 创建新插件

1. **创建新的 Cargo 项目**

```bash
cargo new --lib your_algorithm_plugin
cd your_algorithm_plugin
```

2. **配置 Cargo.toml**

```toml
[package]
name = "your_algorithm_plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
# 添加你的哈希算法依赖

[profile.release]
strip = true
lto = true
codegen-units = 1
panic = "abort"
```

3. **实现插件接口**

参考 `plugins/md5_plugin/src/lib.rs` 或 `plugins/sha256_plugin/src/lib.rs` 的实现。

4. **构建插件**

```bash
cargo build --release
```

5. **部署插件**

将生成的动态库文件（`.dll`、`.so` 或 `.dylib`）复制到主程序的 `plugins` 目录下。

### 插件规范

- 插件必须编译为 `cdylib` 类型的动态库
- 必须导出指定的C ABI函数
- 插件应该处理所有可能的错误情况
- 内存管理：插件分配的内存必须由插件释放
- 线程安全：插件函数应该是线程安全的

## 支持的算法

当前包含的插件：

- **MD5** - 经典的消息摘要算法（不推荐用于安全场景）
- **SHA256** - 安全哈希算法，广泛用于密码学应用

## 系统要求

- **操作系统**: Windows 10+, Linux (glibc 2.17+), macOS 10.12+
- **内存**: 最少 100MB RAM
- **存储**: 最少 50MB 可用空间

## 技术栈

- **UI框架**: [egui](https://github.com/emilk/egui) - 即时模式GUI
- **应用框架**: [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) - egui的原生应用框架
- **插件加载**: [libloading](https://github.com/nagisa/rust_libloading) - 动态库加载
- **文件对话框**: [rfd](https://github.com/PolyMeilex/rfd) - 原生文件对话框
- **序列化**: [serde](https://serde.rs/) - JSON序列化支持
- **错误处理**: [anyhow](https://github.com/dtolnay/anyhow) - 错误处理库

## 开发路线图

- [ ] 添加更多哈希算法插件（SHA1, SHA512, BLAKE2, etc.）
- [ ] 支持哈希验证功能
- [ ] 添加进度条显示（大文件处理）
- [ ] 支持拖拽文件
- [ ] 添加主题切换功能
- [ ] 支持插件热重载
- [ ] 添加命令行接口
- [ ] 支持插件配置选项

## 构建说明

### 开发环境

```bash
# 安装Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 克隆项目
git clone <repository-url>
cd my-hasher

# 构建所有组件
./build_all.sh     # Linux/macOS
```

### 发布构建

```bash
# 构建主程序（发布版本）
cd hasher-gui
cargo build --release

# 构建所有插件
cd ../plugins/md5_plugin
cargo build --release

cd ../sha256_plugin
cargo build --release
```

### 打包分发

构建完成后，需要收集以下文件进行分发：

```
my-hasher-release/
├─ my-hasher(.exe)           # 主程序
├─ plugins/                  # 插件目录
│    ├─ md5_plugin.dll/.so/.dylib
│    └─ sha256_plugin.dll/.so/.dylib
└─ README.md                 # 用户说明
```

## 故障排除

### 常见问题

1. **插件加载失败**
   - 检查插件文件是否在 `plugins` 目录下
   - 确认插件文件格式正确（Windows: .dll, Linux: .so, macOS: .dylib）
   - 查看日志输出了解具体错误信息

2. **程序启动失败**
   - 确认系统满足最低要求
   - 检查是否缺少必要的运行时库
   - 尝试在终端中运行查看错误信息

3. **文件读取失败**
   - 检查文件权限
   - 确认文件未被其他程序占用
   - 检查可用内存是否足够

4. **中文字体显示问题（Linux）**
   - **问题现象**: GUI 界面中文字符显示为方块
   - **解决方案**:
     ```bash
     # Debian/Ubuntu 系统安装中文字体
     sudo apt update
     sudo apt install fonts-noto-cjk
     
     # 或安装其他中文字体包
     sudo apt install fonts-wqy-zenhei fonts-wqy-microhei
     
     # 重新启动程序
     cd hasher-gui && cargo run --release
     ```
   - **验证字体**: 检查系统中文字体
     ```bash
     fc-list :lang=zh-cn | head -5
     ```
   - **注意**: 程序会自动检测并加载可用的中文字体，如果仍有问题，请确保系统已安装 Noto CJK 字体

### 日志调试

设置环境变量启用详细日志：

```bash
# Linux/macOS
RUST_LOG=debug ./my-hasher

# Windows
set RUST_LOG=debug
my-hasher.exe
```

## 贡献指南

欢迎贡献代码！请遵循以下步骤：

1. Fork 项目
2. 创建特性分支 (`git checkout -b feature/amazing-feature`)
3. 提交更改 (`git commit -m 'Add amazing feature'`)
4. 推送到分支 (`git push origin feature/amazing-feature`)
5. 创建 Pull Request

### 代码规范

- 使用 `cargo fmt` 格式化代码
- 使用 `cargo clippy` 检查代码质量
- 添加适当的测试用例
- 更新相关文档

## 许可证

本项目采用 MIT 许可证 - 查看 [LICENSE](LICENSE) 文件了解详情。

## 致谢

- [egui](https://github.com/emilk/egui) - 优秀的即时模式GUI框架
- Rust 社区 - 提供了丰富的生态系统
- 所有贡献者 - 感谢你们的贡献

---