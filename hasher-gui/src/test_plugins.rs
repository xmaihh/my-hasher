//! 插件系统测试程序
//! 
//! 用于在无GUI环境下测试插件加载和哈希计算功能

use crate::plugin_loader::PluginManager;
use std::fs;

pub fn test_plugin_system() {
    println!("=== My Hasher 插件系统测试 ===\n");
    
    // 创建插件管理器
    let mut plugin_manager = PluginManager::new("./plugins");
    
    // 加载插件
    println!("正在加载插件...");
    match plugin_manager.load_all_plugins() {
        Ok(count) => {
            println!("✅ 成功加载 {} 个插件\n", count);
        }
        Err(e) => {
            println!("❌ 插件加载失败: {}\n", e);
            return;
        }
    }
    
    // 显示插件信息
    let plugin_list = plugin_manager.get_plugin_list();
    println!("已加载的插件:");
    for (i, plugin_info) in plugin_list.iter().enumerate() {
        println!("{}. {} v{}", i + 1, plugin_info.name, plugin_info.version);
        println!("   算法: {}", plugin_info.algorithm);
        println!("   作者: {}", plugin_info.author);
        println!("   描述: {}", plugin_info.description);
        println!();
    }
    
    // 获取支持的算法
    let algorithms = plugin_manager.get_algorithms();
    println!("支持的算法: {:?}\n", algorithms);
    
    // 测试数据
    let test_cases = vec![
        ("hello world", "测试字符串"),
        ("", "空字符串"),
        ("The quick brown fox jumps over the lazy dog", "标准测试字符串"),
    ];
    
    // 测试每个算法
    for algorithm in &algorithms {
        println!("=== 测试算法: {} ===", algorithm);
        
        for (input, description) in &test_cases {
            let input_bytes = input.as_bytes();
            
            match plugin_manager.compute_hash(algorithm, input_bytes) {
                Ok(result) => {
                    println!("✅ {}: {}", description, input);
                    println!("   哈希值: {}", result.hash);
                    println!("   数据大小: {} 字节", result.input_size);
                    println!("   计算耗时: {} 毫秒", result.duration_ms);
                }
                Err(e) => {
                    println!("❌ {} 计算失败: {}", description, e);
                }
            }
            println!();
        }
    }
    
    // 测试文件哈希
    println!("=== 测试文件哈希 ===");
    
    // 创建测试文件
    let test_file_path = "./test_file.txt";
    let test_content = "这是一个测试文件的内容\nThis is test file content\n";
    
    if let Err(e) = fs::write(test_file_path, test_content) {
        println!("❌ 创建测试文件失败: {}", e);
        return;
    }
    
    println!("创建测试文件: {}", test_file_path);
    println!("文件内容: {:?}", test_content);
    
    // 读取文件并计算哈希
    match fs::read(test_file_path) {
        Ok(file_data) => {
            for algorithm in &algorithms {
                match plugin_manager.compute_hash(algorithm, &file_data) {
                    Ok(result) => {
                        println!("✅ {} 文件哈希: {}", algorithm, result.hash);
                    }
                    Err(e) => {
                        println!("❌ {} 文件哈希计算失败: {}", algorithm, e);
                    }
                }
            }
        }
        Err(e) => {
            println!("❌ 读取测试文件失败: {}", e);
        }
    }
    
    // 清理测试文件
    let _ = fs::remove_file(test_file_path);
    
    println!("\n=== 测试完成 ===");
}