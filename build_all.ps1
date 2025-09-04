# build_all.ps1
# My Hasher 项目构建脚本 (PowerShell 7.x 适配，Win10)

# region 辅助输出函数
function Write-Info {
    param($msg) Write-Host "[INFO]    $msg" -ForegroundColor Cyan
}
function Write-Success {
    param($msg) Write-Host "[SUCCESS] $msg" -ForegroundColor Green
}
function Write-WarningMsg {
    param($msg) Write-Host "[WARN]    $msg" -ForegroundColor Yellow
}
function Write-ErrorMsg {
    param($msg) Write-Host "[ERROR]   $msg" -ForegroundColor Red
}
# endregion

Write-Host "=== My Hasher 项目构建脚本 (PowerShell) ===" -ForegroundColor Yellow
Write-Host ""

# region 检查 Rust 环境
Write-Info "检查 Rust 环境..."
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-ErrorMsg "未找到 cargo 命令，请先安装 Rust 并配置环境变量。"
    exit 1
}
Write-Success "Rust 环境检查通过"
Write-Host ""
# endregion

# region 解析构建模式参数
$BuildMode = "release"
$BuildFlag = "--release"
if ($args.Count -ge 1 -and $args[0] -eq "--debug") {
    $BuildMode = "debug"
    $BuildFlag = ""
    Write-Info "使用 debug 模式构建"
} else {
    Write-Info "使用 release 模式构建"
}
Write-Host ""
# endregion

# region 创建插件目录
$PluginDir = Join-Path "hasher-gui" "plugins"
Write-Info "创建插件目录..."
if (-not (Test-Path $PluginDir)) {
    New-Item -ItemType Directory -Path $PluginDir | Out-Null
}
Write-Success "插件目录创建完成"
Write-Host ""
# endregion

# region 构建插件
$Plugins = @(
    @{ Name="md5_plugin"; Path="plugins/md5_plugin" },
    @{ Name="sha256_plugin"; Path="plugins/sha256_plugin" }
)
foreach ($plugin in $Plugins) {
    Write-Info ("构建 " + $plugin.Name + " ...")
    Push-Location $plugin.Path
    & cargo build $BuildFlag
    if ($LASTEXITCODE -ne 0) {
        Write-ErrorMsg ($plugin.Name + " 构建失败")
        exit 1
    } else {
        Write-Success ($plugin.Name + " 构建成功")
    }
    Pop-Location
}
Write-Host ""
# endregion

# region 复制插件文件到主程序目录
Write-Info "复制插件文件到主程序目录..."
foreach ($plugin in $Plugins) {
    $DllFile = Join-Path $plugin.Path "target\$BuildMode\$($plugin.Name).dll"
    if (Test-Path $DllFile) {
        Copy-Item $DllFile $PluginDir -Force
        Write-Success ($plugin.Name + " 文件复制完成")
    } else {
        Write-ErrorMsg ("未找到 " + $plugin.Name + " 插件文件: $DllFile")
        exit 1
    }
}
Write-Host ""
# endregion

# region 构建主程序
Write-Info "构建主程序..."
Push-Location "hasher-gui"
& cargo build $BuildFlag
if ($LASTEXITCODE -ne 0) {
    Write-ErrorMsg "主程序构建失败"
    exit 1
} else {
    Write-Success "主程序构建成功"
}
Pop-Location
Write-Host ""
# endregion

# region 插件系统测试
Write-Info "运行插件系统测试..."
Push-Location "hasher-gui"
& cargo run $BuildFlag -- --test
if ($LASTEXITCODE -ne 0) {
    Write-ErrorMsg "插件系统测试失败"
    exit 1
} else {
    Write-Success "插件系统测试通过"
}
Pop-Location
Write-Host ""
# endregion

# region 显示构建结果
Write-Success "项目构建完成！"
Write-Host ""
Write-Info "构建结果："
Write-Host "  主程序:      hasher-gui\target\$BuildMode\my-hasher.exe"
Write-Host "  插件目录:    hasher-gui\plugins\"
foreach ($plugin in $Plugins) {
    Write-Host ("    - " + $plugin.Name + ".dll")
}
Write-Host ""

Write-Info "使用方法："
Write-Host "  GUI 模式:   cd hasher-gui; cargo run $BuildFlag"
Write-Host "  测试模式:   cd hasher-gui; cargo run $BuildFlag -- --test"
Write-Host ""

Write-Info "注意事项："
if ($BuildMode -eq "release") {
    Write-Host "  - 已使用 release 模式构建，性能最优"
} else {
    Write-Host "  - 已使用 debug 模式构建，包含调试信息"
}
Write-Host "  - GUI 模式要求 Windows 图形界面环境"
Write-Host "  - 测试模式可在无图形界面环境下运行"
Write-Host ""

# endregion
