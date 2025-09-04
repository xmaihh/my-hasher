//! SHA256 哈希算法插件
//! 
//! 实现SHA256哈希计算功能的动态库插件

use sha2::{Digest, Sha256};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::time::Instant;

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

/// 静态字符串，确保在插件生命周期内有效
static PLUGIN_NAME: &str = "SHA256 哈希插件\0";
static PLUGIN_VERSION: &str = "0.1.0\0";
static PLUGIN_AUTHOR: &str = "My Hasher Team\0";
static PLUGIN_DESCRIPTION: &str = "提供SHA256哈希算法计算功能，安全性更高\0";
static PLUGIN_ALGORITHM: &str = "SHA256\0";

/// 获取插件信息
/// 
/// # 安全性
/// 返回的指针指向静态字符串，在插件生命周期内有效
#[no_mangle]
pub unsafe extern "C" fn plugin_get_info() -> CPluginInfo {
    CPluginInfo {
        name: PLUGIN_NAME.as_ptr() as *const c_char,
        version: PLUGIN_VERSION.as_ptr() as *const c_char,
        author: PLUGIN_AUTHOR.as_ptr() as *const c_char,
        description: PLUGIN_DESCRIPTION.as_ptr() as *const c_char,
        algorithm: PLUGIN_ALGORITHM.as_ptr() as *const c_char,
    }
}

/// 计算SHA256哈希值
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
/// 返回的字符串需要调用plugin_free_string释放
#[no_mangle]
pub unsafe extern "C" fn plugin_hash_data(data: *const u8, len: usize) -> CHashResult {
    // 检查输入参数
    if data.is_null() {
        let error_msg = match CString::new("输入数据指针为空") {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null(),
        };
        return CHashResult {
            hash: std::ptr::null(),
            duration_ms: 0,
            input_size: 0,
            error_message: error_msg,
        };
    }
    
    let start_time = Instant::now();
    
    // 创建输入数据切片
    let input_slice = std::slice::from_raw_parts(data, len);
    
    // 计算SHA256哈希
    let mut hasher = Sha256::new();
    hasher.update(input_slice);
    let result = hasher.finalize();
    
    // 转换为十六进制字符串
    let hash_hex = format!("{:x}", result);
    
    let duration = start_time.elapsed();
    
    // 创建返回的哈希字符串
    let hash_cstring = match CString::new(hash_hex) {
        Ok(s) => s.into_raw(),
        Err(_) => {
            let error_msg = match CString::new("哈希结果转换失败") {
                Ok(s) => s.into_raw(),
                Err(_) => std::ptr::null(),
            };
            return CHashResult {
                hash: std::ptr::null(),
                duration_ms: duration.as_millis() as u64,
                input_size: len,
                error_message: error_msg,
            };
        }
    };
    
    CHashResult {
        hash: hash_cstring,
        duration_ms: duration.as_millis() as u64,
        input_size: len,
        error_message: std::ptr::null(), // 成功
    }
}

/// 释放插件分配的字符串内存
/// 
/// # 参数
/// * `ptr` - 要释放的字符串指针
/// 
/// # 安全性
/// 只能释放插件分配的内存，传入其他指针会导致未定义行为
#[no_mangle]
pub unsafe extern "C" fn plugin_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        // 重新构造CString并让其自动释放
        let _ = CString::from_raw(ptr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;
    
    #[test]
    fn test_plugin_info() {
        unsafe {
            let info = plugin_get_info();
            
            assert!(!info.name.is_null());
            assert!(!info.version.is_null());
            assert!(!info.author.is_null());
            assert!(!info.description.is_null());
            assert!(!info.algorithm.is_null());
            
            let name = CStr::from_ptr(info.name).to_str().unwrap();
            assert!(name.contains("SHA256"));
            
            let algorithm = CStr::from_ptr(info.algorithm).to_str().unwrap();
            assert_eq!(algorithm.trim_end_matches('\0'), "SHA256");
        }
    }
    
    #[test]
    fn test_sha256_hash() {
        unsafe {
            let test_data = b"hello world";
            let result = plugin_hash_data(test_data.as_ptr(), test_data.len());
            
            // 检查是否成功
            assert!(result.error_message.is_null());
            assert!(!result.hash.is_null());
            assert_eq!(result.input_size, test_data.len());
            
            // 验证哈希值
            let hash_str = CStr::from_ptr(result.hash).to_str().unwrap();
            assert_eq!(hash_str, "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9");
            
            // 释放内存
            plugin_free_string(result.hash as *mut c_char);
        }
    }
    
    #[test]
    fn test_empty_input() {
        unsafe {
            let result = plugin_hash_data(b"".as_ptr(), 0);
            
            // 检查是否成功
            assert!(result.error_message.is_null());
            assert!(!result.hash.is_null());
            assert_eq!(result.input_size, 0);
            
            // 验证空字符串的SHA256哈希值
            let hash_str = CStr::from_ptr(result.hash).to_str().unwrap();
            assert_eq!(hash_str, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
            
            // 释放内存
            plugin_free_string(result.hash as *mut c_char);
        }
    }
    
    #[test]
    fn test_null_pointer() {
        unsafe {
            let result = plugin_hash_data(std::ptr::null(), 10);
            
            // 应该返回错误
            assert!(!result.error_message.is_null());
            assert!(result.hash.is_null());
            
            // 释放错误消息内存
            if !result.error_message.is_null() {
                plugin_free_string(result.error_message as *mut c_char);
            }
        }
    }
    
    #[test]
    fn test_large_input() {
        unsafe {
            // 测试较大的输入数据
            let large_data = vec![0u8; 1024 * 1024]; // 1MB
            let result = plugin_hash_data(large_data.as_ptr(), large_data.len());
            
            // 检查是否成功
            assert!(result.error_message.is_null());
            assert!(!result.hash.is_null());
            assert_eq!(result.input_size, large_data.len());
            
            // 验证哈希值长度（SHA256应该是64个十六进制字符）
            let hash_str = CStr::from_ptr(result.hash).to_str().unwrap();
            assert_eq!(hash_str.len(), 64);
            
            // 释放内存
            plugin_free_string(result.hash as *mut c_char);
        }
    }
}