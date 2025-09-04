//! 插件API定义模块
//! 
//! 定义了哈希算法插件必须实现的trait和相关数据结构

use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::os::raw::c_char;

/// 插件元信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    /// 插件名称
    pub name: String,
    /// 插件版本
    pub version: String,
    /// 插件作者
    pub author: String,
    /// 插件描述
    pub description: String,
    /// 支持的算法名称
    pub algorithm: String,
}

/// 哈希计算结果
#[derive(Debug, Clone, Serialize)]
pub struct HashResult {
    /// 哈希值（十六进制字符串）
    pub hash: String,
    /// 计算耗时（毫秒）
    pub duration_ms: u64,
    /// 输入数据大小（字节）
    pub input_size: usize,
}

/// 哈希算法trait - 插件必须实现此trait
pub trait HashAlgorithm: Send + Sync {
    /// 获取插件信息
    fn info(&self) -> PluginInfo;
    
    /// 计算哈希值
    /// 
    /// # 参数
    /// * `input` - 输入数据
    /// 
    /// # 返回值
    /// * `Ok(HashResult)` - 计算成功
    /// * `Err(String)` - 计算失败，包含错误信息
    fn hash(&self, input: &[u8]) -> Result<HashResult, String>;
    
    /// 验证哈希值（可选实现）
    /// 
    /// # 参数
    /// * `input` - 原始数据
    /// * `expected_hash` - 期望的哈希值
    /// 
    /// # 返回值
    /// * `Ok(bool)` - 验证结果
    /// * `Err(String)` - 验证失败
    fn verify(&self, input: &[u8], expected_hash: &str) -> Result<bool, String> {
        match self.hash(input) {
            Ok(result) => Ok(result.hash.eq_ignore_ascii_case(expected_hash)),
            Err(e) => Err(e),
        }
    }
}

/// C ABI 兼容的插件信息结构
#[repr(C)]
pub struct CPluginInfo {
    pub name: *const c_char,
    pub version: *const c_char,
    pub author: *const c_char,
    pub description: *const c_char,
    pub algorithm: *const c_char,
}

/// C ABI 兼容的哈希结果结构
#[repr(C)]
pub struct CHashResult {
    pub hash: *const c_char,
    pub duration_ms: u64,
    pub input_size: usize,
    pub error_message: *const c_char, // null表示成功，非null表示错误信息
}

/// 插件导出函数类型定义
/// 
/// 每个插件动态库必须导出以下函数：

/// 获取插件信息
/// 
/// # 安全性
/// 返回的指针必须在插件生命周期内有效
pub type GetPluginInfoFn = unsafe extern "C" fn() -> CPluginInfo;

/// 计算哈希值
/// 
/// # 参数
/// * `data` - 输入数据指针
/// * `len` - 数据长度
/// 
/// # 返回值
/// CHashResult结构，如果error_message为null表示成功
/// 
/// # 安全性
/// 调用者必须确保data指针和len参数有效
pub type HashDataFn = unsafe extern "C" fn(data: *const u8, len: usize) -> CHashResult;

/// 释放插件分配的字符串内存
/// 
/// # 参数
/// * `ptr` - 要释放的字符串指针
/// 
/// # 安全性
/// 只能释放插件分配的内存
pub type FreeStringFn = unsafe extern "C" fn(ptr: *mut c_char);

/// 插件函数集合
pub struct PluginFunctions {
    pub get_info: GetPluginInfoFn,
    pub hash_data: HashDataFn,
    pub free_string: FreeStringFn,
}

/// 辅助函数：将C字符串转换为Rust字符串
/// 
/// # 安全性
/// 调用者必须确保ptr是有效的C字符串
pub unsafe fn c_str_to_string(ptr: *const c_char) -> Result<String, String> {
    if ptr.is_null() {
        return Err("空指针".to_string());
    }
    
    match CStr::from_ptr(ptr).to_str() {
        Ok(s) => Ok(s.to_string()),
        Err(_) => Err("无效的UTF-8字符串".to_string()),
    }
}

/// 插件必须导出的符号名称
pub const PLUGIN_GET_INFO_SYMBOL: &[u8] = b"plugin_get_info\0";
pub const PLUGIN_HASH_DATA_SYMBOL: &[u8] = b"plugin_hash_data\0";
pub const PLUGIN_FREE_STRING_SYMBOL: &[u8] = b"plugin_free_string\0";