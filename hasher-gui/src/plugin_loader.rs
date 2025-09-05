//! 插件加载器模块
//! 
//! 负责扫描、加载和管理哈希算法插件

use crate::plugin_api::*;
use anyhow::{anyhow, Result};
use libloading::{Library, Symbol};
use log::{debug, error, info, warn};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// 加载的插件实例
pub struct LoadedPlugin {
    /// 插件信息
    pub info: PluginInfo,
    /// 动态库句柄
    _library: Arc<Library>,
    /// 插件函数
    functions: PluginFunctions,
}

impl LoadedPlugin {
    /// 计算哈希值
    pub fn hash(&self, input: &[u8]) -> Result<HashResult, String> {
        let start_time = std::time::Instant::now();
        
        unsafe {
            let result = (self.functions.hash_data)(input.as_ptr(), input.len());
            
            // 检查是否有错误
            if !result.error_message.is_null() {
                let error_msg = match c_str_to_string(result.error_message) {
                    Ok(msg) => msg,
                    Err(_) => "未知插件错误".to_string(),
                };
                // 释放错误消息内存
                (self.functions.free_string)(result.error_message as *mut _);
                return Err(error_msg);
            }
            
            // 获取哈希结果
            let hash_str = match c_str_to_string(result.hash) {
                Ok(hash) => hash,
                Err(e) => {
                    // 释放哈希字符串内存
                    (self.functions.free_string)(result.hash as *mut _);
                    return Err(format!("解析哈希结果失败: {}", e));
                }
            };
            
            // 释放哈希字符串内存
            (self.functions.free_string)(result.hash as *mut _);
            
            let duration = start_time.elapsed();
            
            Ok(HashResult {
                hash: hash_str,
                duration_ms: duration.as_millis() as u64,
                input_size: input.len(),
            })
        }
    }
    
    /// 验证哈希值
    pub fn verify(&self, input: &[u8], expected_hash: &str) -> Result<bool, String> {
        match self.hash(input) {
            Ok(result) => Ok(result.hash.eq_ignore_ascii_case(expected_hash)),
            Err(e) => Err(e),
        }
    }
}

/// 插件管理器
#[derive(Clone)]
pub struct PluginManager {
    /// 已加载的插件 (算法名 -> 插件)
    plugins: Arc<HashMap<String, Arc<LoadedPlugin>>>,
    /// 插件目录路径
    plugin_dir: PathBuf,
}

impl PluginManager {
    /// 创建新的插件管理器
    pub fn new<P: AsRef<Path>>(plugin_dir: P) -> Self {
        Self {
            plugins: Arc::new(HashMap::new()),
            plugin_dir: plugin_dir.as_ref().to_path_buf(),
        }
    }
    
    /// 扫描并加载所有插件
    pub fn load_all_plugins(&mut self) -> Result<usize> {
        info!("开始扫描插件目录: {:?}", self.plugin_dir);
        
        if !self.plugin_dir.exists() {
            warn!("插件目录不存在，创建目录: {:?}", self.plugin_dir);
            fs::create_dir_all(&self.plugin_dir)?;
            return Ok(0);
        }
        
        let mut loaded_count = 0;
        let entries = fs::read_dir(&self.plugin_dir)?;
        
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            
            // 检查文件扩展名
            if let Some(extension) = path.extension() {
                let ext_str = extension.to_string_lossy().to_lowercase();
                if self.is_plugin_file(&ext_str) {
                    match self.load_plugin(&path) {
                        Ok(()) => {
                            loaded_count += 1;
                            info!("成功加载插件: {:?}", path);
                        }
                        Err(e) => {
                            error!("加载插件失败 {:?}: {}", path, e);
                        }
                    }
                }
            }
        }
        
        info!("插件加载完成，共加载 {} 个插件", loaded_count);
        Ok(loaded_count)
    }
    
    /// 检查文件是否为插件文件
    fn is_plugin_file(&self, extension: &str) -> bool {
        match extension {
            "dll" => cfg!(target_os = "windows"),
            "so" => cfg!(target_os = "linux"),
            "dylib" => cfg!(target_os = "macos"),
            _ => false,
        }
    }
    
    /// 加载单个插件
    fn load_plugin(&mut self, path: &Path) -> Result<()> {
        debug!("尝试加载插件: {:?}", path);
        
        // 加载动态库
        let library = unsafe { Library::new(path)? };
        let library = Arc::new(library);
        
        // 获取插件函数
        let functions = unsafe {
            let get_info: Symbol<GetPluginInfoFn> = library.get(PLUGIN_GET_INFO_SYMBOL)?;
            let hash_data: Symbol<HashDataFn> = library.get(PLUGIN_HASH_DATA_SYMBOL)?;
            let free_string: Symbol<FreeStringFn> = library.get(PLUGIN_FREE_STRING_SYMBOL)?;
            
            PluginFunctions {
                get_info: *get_info,
                hash_data: *hash_data,
                free_string: *free_string,
            }
        };
        
        // 获取插件信息
        let plugin_info = unsafe {
            let c_info = (functions.get_info)();
            
            let name = c_str_to_string(c_info.name)
                .map_err(|e| anyhow!("解析插件名称失败: {}", e))?;
            let version = c_str_to_string(c_info.version)
                .map_err(|e| anyhow!("解析插件版本失败: {}", e))?;
            let author = c_str_to_string(c_info.author)
                .map_err(|e| anyhow!("解析插件作者失败: {}", e))?;
            let description = c_str_to_string(c_info.description)
                .map_err(|e| anyhow!("解析插件描述失败: {}", e))?;
            let algorithm = c_str_to_string(c_info.algorithm)
                .map_err(|e| anyhow!("解析算法名称失败: {}", e))?;
            
            PluginInfo {
                name,
                version,
                author,
                description,
                algorithm: algorithm.clone(),
            }
        };
        
        // 检查是否已存在相同算法的插件
        if self.plugins.contains_key(&plugin_info.algorithm) {
            warn!("算法 '{}' 的插件已存在，跳过加载", plugin_info.algorithm);
            return Ok(());
        }
        
        // 创建插件实例
        let plugin = Arc::new(LoadedPlugin {
            info: plugin_info.clone(),
            _library: library,
            functions,
        });
        
        // 注册插件
        Arc::make_mut(&mut self.plugins).insert(plugin_info.algorithm.clone(), plugin);
        
        debug!("插件注册成功: {} v{} ({})", 
               plugin_info.name, plugin_info.version, plugin_info.algorithm);
        
        Ok(())
    }
    
    /// 获取所有已加载的插件信息
    pub fn get_plugin_list(&self) -> Vec<&PluginInfo> {
        self.plugins.values().map(|p| &p.info).collect()
    }
    
    /// 根据算法名获取插件
    pub fn get_plugin(&self, algorithm: &str) -> Option<Arc<LoadedPlugin>> {
        self.plugins.get(algorithm).cloned()
    }
    
    /// 获取所有支持的算法名称
    pub fn get_algorithms(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }
    
    /// 检查是否支持指定算法
    pub fn supports_algorithm(&self, algorithm: &str) -> bool {
        self.plugins.contains_key(algorithm)
    }
    
    /// 计算指定算法的哈希值
    pub fn compute_hash(&self, algorithm: &str, input: &[u8]) -> Result<HashResult, String> {
        match self.get_plugin(algorithm) {
            Some(plugin) => plugin.hash(input),
            None => Err(format!("不支持的算法: {}", algorithm)),
        }
    }
    
    /// 验证哈希值
    pub fn verify_hash(&self, algorithm: &str, input: &[u8], expected_hash: &str) -> Result<bool, String> {
        match self.get_plugin(algorithm) {
            Some(plugin) => plugin.verify(input, expected_hash),
            None => Err(format!("不支持的算法: {}", algorithm)),
        }
    }
    
    /// 获取插件统计信息
    pub fn get_stats(&self) -> PluginStats {
        PluginStats {
            total_plugins: self.plugins.len(),
            algorithms: self.get_algorithms(),
        }
    }
}

/// 插件统计信息
#[derive(Debug, Clone)]
pub struct PluginStats {
    /// 插件总数
    pub total_plugins: usize,
    /// 支持的算法列表
    pub algorithms: Vec<String>,
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new("./plugins")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    
    #[test]
    fn test_plugin_manager_creation() {
        let temp_dir = std::env::temp_dir().join("test_plugins");
        let manager = PluginManager::new(&temp_dir);
        assert_eq!(manager.plugin_dir, temp_dir);
        assert_eq!(manager.plugins.len(), 0);
    }
    
    #[test]
    fn test_is_plugin_file() {
        let manager = PluginManager::default();
        
        #[cfg(target_os = "windows")]
        assert!(manager.is_plugin_file("dll"));
        
        #[cfg(target_os = "linux")]
        assert!(manager.is_plugin_file("so"));
        
        #[cfg(target_os = "macos")]
        assert!(manager.is_plugin_file("dylib"));
        
        assert!(!manager.is_plugin_file("txt"));
        assert!(!manager.is_plugin_file("exe"));
    }
}