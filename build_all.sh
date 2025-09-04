#!/bin/bash

# My Hasher 项目构建脚本
# 用于构建主程序和所有插件

set -e  # 遇到错误时退出

echo "=== My Hasher 项目构建脚本 ==="
echo

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# 函数：打印带颜色的消息
print_info() {
    echo -e "${BLUE}ℹ️  $1${NC}"
}

print_success() {
    echo -e "${GREEN}✅ $1${NC}"
}

print_warning() {
    echo -e "${YELLOW}⚠️  $1${NC}"
}

print_error() {
    echo -e "${RED}❌ $1${NC}"
}

# 检查 Rust 环境
print_info "检查 Rust 环境..."
if ! command -v cargo &> /dev/null; then
    print_error "未找到 cargo 命令，请先安装 Rust"
    exit 1
fi

print_success "Rust 环境检查通过"
echo

# 构建模式选择
BUILD_MODE="release"
if [ "$1" = "--debug" ]; then
    BUILD_MODE="debug"
    print_info "使用 debug 模式构建"
else
    print_info "使用 release 模式构建"
fi

BUILD_FLAG=""
if [ "$BUILD_MODE" = "release" ]; then
    BUILD_FLAG="--release"
fi

echo

# 创建插件目录
print_info "创建插件目录..."
mkdir -p hasher-gui/plugins
print_success "插件目录创建完成"

echo

# 构建插件
print_info "开始构建插件..."

# 构建 MD5 插件
print_info "构建 MD5 插件..."
cd plugins/md5_plugin
if cargo build $BUILD_FLAG; then
    print_success "MD5 插件构建成功"
else
    print_error "MD5 插件构建失败"
    exit 1
fi
cd ../..

# 构建 SHA256 插件
print_info "构建 SHA256 插件..."
cd plugins/sha256_plugin
if cargo build $BUILD_FLAG; then
    print_success "SHA256 插件构建成功"
else
    print_error "SHA256 插件构建失败"
    exit 1
fi
cd ../..

echo

# 复制插件文件
print_info "复制插件文件到主程序目录..."

# 检测操作系统并设置插件文件扩展名
if [[ "$OSTYPE" == "linux-gnu"* ]]; then
    PLUGIN_EXT="so"
    PLUGIN_PREFIX="lib"
elif [[ "$OSTYPE" == "darwin"* ]]; then
    PLUGIN_EXT="dylib"
    PLUGIN_PREFIX="lib"
elif [[ "$OSTYPE" == "msys" ]] || [[ "$OSTYPE" == "cygwin" ]]; then
    PLUGIN_EXT="dll"
    PLUGIN_PREFIX=""
else
    print_warning "未知的操作系统类型，假设为 Linux"
    PLUGIN_EXT="so"
    PLUGIN_PREFIX="lib"
fi

# 复制 MD5 插件
MD5_PLUGIN_FILE="plugins/md5_plugin/target/$BUILD_MODE/${PLUGIN_PREFIX}md5_plugin.$PLUGIN_EXT"
if [ -f "$MD5_PLUGIN_FILE" ]; then
    cp "$MD5_PLUGIN_FILE" "hasher-gui/plugins/"
    print_success "MD5 插件文件复制完成"
else
    print_error "未找到 MD5 插件文件: $MD5_PLUGIN_FILE"
    exit 1
fi

# 复制 SHA256 插件
SHA256_PLUGIN_FILE="plugins/sha256_plugin/target/$BUILD_MODE/${PLUGIN_PREFIX}sha256_plugin.$PLUGIN_EXT"
if [ -f "$SHA256_PLUGIN_FILE" ]; then
    cp "$SHA256_PLUGIN_FILE" "hasher-gui/plugins/"
    print_success "SHA256 插件文件复制完成"
else
    print_error "未找到 SHA256 插件文件: $SHA256_PLUGIN_FILE"
    exit 1
fi

echo

# 构建主程序
print_info "构建主程序..."
cd hasher-gui
if cargo build $BUILD_FLAG; then
    print_success "主程序构建成功"
else
    print_error "主程序构建失败"
    exit 1
fi
cd ..

echo

# 运行测试
print_info "运行插件系统测试..."
cd hasher-gui
if cargo run $BUILD_FLAG -- --test; then
    print_success "插件系统测试通过"
else
    print_error "插件系统测试失败"
    exit 1
fi
cd ..

echo

# 显示构建结果
print_success "🎉 项目构建完成！"
echo
print_info "构建结果："
echo "  📁 主程序: hasher-gui/target/$BUILD_MODE/my-hasher"
echo "  📁 插件目录: hasher-gui/plugins/"
echo "    - ${PLUGIN_PREFIX}md5_plugin.$PLUGIN_EXT"
echo "    - ${PLUGIN_PREFIX}sha256_plugin.$PLUGIN_EXT"
echo

print_info "使用方法："
echo "  🖥️  GUI 模式: cd hasher-gui && cargo run $BUILD_FLAG"
echo "  🧪 测试模式: cd hasher-gui && cargo run $BUILD_FLAG -- --test"
echo

print_info "注意事项："
if [ "$BUILD_MODE" = "release" ]; then
    echo "  - 已使用 release 模式构建，性能最优"
else
    echo "  - 已使用 debug 模式构建，包含调试信息"
fi
echo "  - GUI 模式需要图形界面环境"
echo "  - 测试模式可在无图形界面环境下运行"