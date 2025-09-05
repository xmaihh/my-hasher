//! My Hasher - 基于插件的哈希计算器
//!
//! 一个支持多种哈希算法的桌面应用程序，通过插件系统扩展功能

mod plugin_api;
mod plugin_loader;
mod test_plugins;

use eframe::egui;
use plugin_api::HashResult;
use plugin_loader::{PluginManager, PluginStats};
use rfd::FileDialog;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::io::Read;

/// 设置自定义字体以支持中文显示
fn setup_custom_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    
    // 尝试加载系统中文字体，按优先级顺序
    let font_paths = if cfg!(target_os = "windows") {
        vec![
            ("C:/Windows/Fonts/msyh.ttc", "microsoft_yahei"),        // 微软雅黑
            ("C:/Windows/Fonts/msyhbd.ttc", "microsoft_yahei_bold"), // 微软雅黑粗体
            ("C:/Windows/Fonts/simsun.ttc", "simsun"),               // 宋体
            ("C:/Windows/Fonts/simhei.ttf", "simhei"),               // 黑体
            ("C:/Windows/Fonts/NotoSansCJK-Regular.ttc", "noto"),    // Noto字体
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            ("/System/Library/Fonts/PingFang.ttc", "pingfang"),
            ("/System/Library/Fonts/Hiragino Sans GB.ttc", "hiragino"),
            ("/System/Library/Fonts/STHeiti Light.ttc", "stheiti"),
        ]
    } else {
        vec![
            ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", "wqy_microhei"),
            ("/usr/share/fonts/truetype/arphic/uming.ttc", "arphic_uming"),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "noto_cjk"),
            ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", "liberation"),
        ]
    };
    
    let mut font_loaded = false;
    
    // 尝试加载字体
    for (path, name) in font_paths {
        if let Ok(font_data) = std::fs::read(path) {
            println!("成功加载字体: {}", path);
            fonts.font_data.insert(
                name.to_owned(),
                egui::FontData::from_owned(font_data).into(),
            );
            
            // 将字体添加到字体族的开头（优先使用）
            fonts.families.entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, name.to_owned());
                
            fonts.families.entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, name.to_owned());
            
            font_loaded = true;
            break; // 加载成功就停止尝试其他字体
        }
    }
    
    if !font_loaded {
        println!("警告: 未能加载任何中文字体，中文可能显示为方块");
        println!("提示: 请确保系统已安装中文字体");
    }
    
    // 应用字体设置
    ctx.set_fonts(fonts);
}

fn main() -> Result<(), eframe::Error> {
    // 初始化日志
    env_logger::init();

    // 检查命令行参数
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--test" {
        // 运行测试模式
        test_plugins::test_plugin_system();
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([600.0, 400.0])
            .with_icon(Arc::new(egui::IconData::default())),
        ..Default::default()
    };

    eframe::run_native(
        "My Hasher - 哈希计算器",
        options,
        Box::new(|cc| {
            // 设置中文字体支持
            setup_custom_fonts(&cc.egui_ctx);
            Ok(Box::new(MyHasherApp::new()))
        }),
    )
}

/// 计算任务状态
#[derive(Debug, Clone)]
enum TaskStatus {
    Idle,
    Computing,
    Completed,
    Error(String),
    Cancelled,
}

/// 进度信息
#[derive(Debug, Clone)]
struct ProgressInfo {
    /// 当前处理的文件索引
    current_file_index: usize,
    /// 总文件数
    total_files: usize,
    /// 当前文件进度 (0.0 - 1.0)
    current_file_progress: f32,
    /// 当前处理的文件名
    current_file_name: String,
    /// 当前算法
    current_algorithm: String,
    /// 总体进度 (0.0 - 1.0)
    overall_progress: f32,
    /// 已处理的字节数
    processed_bytes: u64,
    /// 总字节数
    total_bytes: u64,
    /// 处理速度 (字节/秒)
    speed_bps: u64,
}

/// 进度消息类型
#[derive(Debug, Clone)]
enum ProgressMessage {
    Started {
        total_files: usize,
        total_bytes: u64,
    },
    FileStarted {
        file_index: usize,
        file_name: String,
        file_size: u64,
        algorithm: String,
    },
    FileProgress {
        file_index: usize,
        file_processed_bytes: u64,
        file_size: u64,
        total_processed_bytes: u64,
        speed_bps: u64,
    },
    FileCompleted {
        file_index: usize,
        result: FileHashResult,
    },
    AllCompleted {
        results: Vec<FileHashResult>,
    },
    Error {
        error: String,
    },
    Cancelled,
}

/// 文件哈希结果
#[derive(Debug, Clone, serde::Serialize)]
struct FileHashResult {
    file_path: PathBuf,
    algorithm: String,
    result: Result<HashResult, String>,
}

/// 主应用程序结构
struct MyHasherApp {
    /// 插件管理器
    plugin_manager: PluginManager,
    /// 插件统计信息
    plugin_stats: PluginStats,
    /// 选中的算法列表 (算法名 -> 是否选中)
    selected_algorithms: std::collections::HashMap<String, bool>,
    /// 选中的文件列表
    selected_files: Vec<PathBuf>,
    /// 计算结果
    hash_results: Vec<FileHashResult>,
    /// 任务状态
    task_status: TaskStatus,
    /// 状态消息
    status_message: String,
    /// 输入文本（用于文本哈希计算）
    input_text: String,
    /// 是否显示插件信息窗口
    show_plugin_info: bool,
    /// 是否显示关于窗口
    show_about: bool,
    /// 导出格式选择
    export_format: ExportFormat,
    /// 显示设置
    show_file_paths: bool,
    show_file_sizes: bool,
    show_computation_time: bool,
    /// 进度信息
    progress_info: Option<ProgressInfo>,
    /// 进度消息接收器
    progress_receiver: Option<Receiver<ProgressMessage>>,
    /// 取消信号发送器
    cancel_sender: Option<Sender<()>>,
    /// 分块大小 (字节)
    chunk_size: usize,
}

/// 导出格式
#[derive(Debug, Clone, PartialEq)]
enum ExportFormat {
    Text,
    Csv,
    Json,
}

impl MyHasherApp {
    fn new() -> Self {
        let mut plugin_manager = PluginManager::default();
        let plugin_stats = match plugin_manager.load_all_plugins() {
            Ok(count) => {
                let stats = plugin_manager.get_stats();
                println!("成功加载 {} 个插件", count);
                stats
            }
            Err(e) => {
                eprintln!("加载插件失败: {}", e);
                PluginStats {
                    total_plugins: 0,
                    algorithms: vec![],
                }
            }
        };

        // 初始化算法选择状态，默认选中第一个算法
        let mut selected_algorithms = HashMap::new();
        for algorithm in &plugin_stats.algorithms {
            selected_algorithms.insert(algorithm.clone(), false);
        }
        // 如果有算法，默认选中第一个
        if let Some(first_algorithm) = plugin_stats.algorithms.first() {
            selected_algorithms.insert(first_algorithm.clone(), true);
        }

        Self {
            plugin_manager,
            plugin_stats,
            selected_algorithms,
            selected_files: Vec::new(),
            hash_results: Vec::new(),
            task_status: TaskStatus::Idle,
            status_message: "就绪".to_string(),
            input_text: String::new(),
            show_plugin_info: false,
            show_about: false,
            export_format: ExportFormat::Text,
            show_file_paths: true,
            show_file_sizes: true,
            show_computation_time: true,
            progress_info: None,
            progress_receiver: None,
            cancel_sender: None,
            chunk_size: 1024 * 1024, // 1MB 分块大小
        }
    }

    /// 选择文件
    fn select_files(&mut self) {
        if let Some(files) = FileDialog::new()
            .add_filter("所有文件", &["*"])
            .set_title("选择要计算哈希的文件")
            .pick_files()
        {
            self.selected_files = files;
            self.hash_results.clear();
            self.status_message = format!("已选择 {} 个文件", self.selected_files.len());
        }
    }

    /// 计算哈希值
    fn compute_hashes(&mut self) {
        if self.selected_files.is_empty() && self.input_text.is_empty() {
            self.status_message = "请先选择文件或输入文本".to_string();
            return;
        }

        // 获取选中的算法
        let selected_algorithms: Vec<String> = self.selected_algorithms
            .iter()
            .filter_map(|(algorithm, &selected)| {
                if selected { Some(algorithm.clone()) } else { None }
            })
            .collect();

        if selected_algorithms.is_empty() {
            self.status_message = "请至少选择一个哈希算法".to_string();
            return;
        }

        // 如果正在计算，则取消当前任务
        if matches!(self.task_status, TaskStatus::Computing) {
            self.cancel_computation();
            return;
        }

        self.task_status = TaskStatus::Computing;
        self.hash_results.clear();
        self.progress_info = None;

        // 处理文本输入（同步处理，因为通常很小）
        if !self.input_text.is_empty() {
            let input_bytes = self.input_text.as_bytes();
            for algorithm in &selected_algorithms {
                match self.plugin_manager.compute_hash(algorithm, input_bytes) {
                    Ok(result) => {
                        self.hash_results.push(FileHashResult {
                            file_path: PathBuf::from("<文本输入>"),
                            algorithm: algorithm.clone(),
                            result: Ok(result),
                        });
                    }
                    Err(e) => {
                        self.hash_results.push(FileHashResult {
                            file_path: PathBuf::from("<文本输入>"),
                            algorithm: algorithm.clone(),
                            result: Err(e),
                        });
                    }
                }
            }
        }

        // 处理文件（异步处理）
        if !self.selected_files.is_empty() {
            self.start_file_processing(selected_algorithms);
        } else {
            self.task_status = TaskStatus::Completed;
            self.status_message = format!("计算完成，共处理 {} 项", self.hash_results.len());
        }
    }

    /// 开始文件处理
    fn start_file_processing(&mut self, algorithms: Vec<String>) {
        let (progress_tx, progress_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        
        self.progress_receiver = Some(progress_rx);
        self.cancel_sender = Some(cancel_tx);

        let files = self.selected_files.clone();
        let chunk_size = self.chunk_size;
        
        // 克隆插件管理器用于后台线程
        let plugin_manager = self.plugin_manager.clone();

        // 启动后台处理线程
        thread::spawn(move || {
            Self::process_files_with_progress(
                files,
                algorithms,
                plugin_manager,
                chunk_size,
                progress_tx,
                cancel_rx,
            );
        });

        self.status_message = "正在计算哈希值...".to_string();
    }

    /// 取消计算
    fn cancel_computation(&mut self) {
        if let Some(sender) = &self.cancel_sender {
            let _ = sender.send(());
            self.status_message = "正在取消计算...".to_string();
        } else {
            self.task_status = TaskStatus::Cancelled;
            self.status_message = "计算已取消".to_string();
            self.progress_info = None;
            self.progress_receiver = None;
            self.cancel_sender = None;
        }
    }

    /// 后台处理文件的函数
    fn process_files_with_progress(
        files: Vec<PathBuf>,
        algorithms: Vec<String>,
        plugin_manager: PluginManager,
        chunk_size: usize,
        progress_tx: Sender<ProgressMessage>,
        cancel_rx: Receiver<()>,
    ) {
        // 计算总字节数
        let mut total_bytes = 0u64;
        let mut file_sizes = Vec::new();
        
        for file_path in &files {
            match fs::metadata(file_path) {
                Ok(metadata) => {
                    let size = metadata.len();
                    file_sizes.push(size);
                    total_bytes += size * algorithms.len() as u64;
                }
                Err(_) => {
                    file_sizes.push(0);
                }
            }
        }

        // 发送开始消息
        let _ = progress_tx.send(ProgressMessage::Started {
            total_files: files.len(),
            total_bytes,
        });

        let mut results = Vec::new();
        let mut processed_bytes = 0u64;
        let start_time = std::time::Instant::now();

        for (file_index, file_path) in files.iter().enumerate() {
            // 检查取消信号
            if cancel_rx.try_recv().is_ok() {
                let _ = progress_tx.send(ProgressMessage::Cancelled);
                return;
            }

            let file_size = file_sizes[file_index];
            
            for algorithm in &algorithms {
                // 发送文件开始消息
                let _ = progress_tx.send(ProgressMessage::FileStarted {
                    file_index,
                    file_name: file_path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    file_size,
                    algorithm: algorithm.clone(),
                });

                // 处理文件
                let result = Self::process_single_file(
                    file_path,
                    algorithm,
                    &plugin_manager,
                    chunk_size,
                    file_index,
                    &progress_tx,
                    &cancel_rx,
                    &mut processed_bytes,
                    start_time,
                );

                match result {
                    Ok(hash_result) => {
                        let file_result = FileHashResult {
                            file_path: file_path.clone(),
                            algorithm: algorithm.clone(),
                            result: Ok(hash_result),
                        };
                        
                        let _ = progress_tx.send(ProgressMessage::FileCompleted {
                            file_index,
                            result: file_result.clone(),
                        });
                        
                        results.push(file_result);
                    }
                    Err(e) => {
                        if e == "cancelled" {
                            let _ = progress_tx.send(ProgressMessage::Cancelled);
                            return;
                        }
                        
                        let file_result = FileHashResult {
                            file_path: file_path.clone(),
                            algorithm: algorithm.clone(),
                            result: Err(e),
                        };
                        
                        let _ = progress_tx.send(ProgressMessage::FileCompleted {
                            file_index,
                            result: file_result.clone(),
                        });
                        
                        results.push(file_result);
                    }
                }
            }
        }

        // 发送完成消息
        let _ = progress_tx.send(ProgressMessage::AllCompleted { results });
    }

    /// 处理单个文件
    fn process_single_file(
        file_path: &PathBuf,
        algorithm: &str,
        plugin_manager: &PluginManager,
        chunk_size: usize,
        file_index: usize,
        progress_tx: &Sender<ProgressMessage>,
        cancel_rx: &Receiver<()>,
        processed_bytes: &mut u64,
        start_time: std::time::Instant,
    ) -> Result<HashResult, String> {
        let file_start_time = std::time::Instant::now();
        
        // 打开文件
        let mut file = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(e) => return Err(format!("无法打开文件: {}", e)),
        };

        // 获取文件大小
        let file_size = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(e) => return Err(format!("无法获取文件信息: {}", e)),
        };

        let mut buffer = vec![0u8; chunk_size];
        let mut file_processed = 0u64;
        let mut all_data = Vec::new();

        // 分块读取文件
        loop {
            // 检查取消信号
            if cancel_rx.try_recv().is_ok() {
                return Err("cancelled".to_string());
            }

            let bytes_read = match file.read(&mut buffer) {
                Ok(0) => break, // 文件读取完毕
                Ok(n) => n,
                Err(e) => return Err(format!("读取文件失败: {}", e)),
            };

            all_data.extend_from_slice(&buffer[..bytes_read]);
            file_processed += bytes_read as u64;
            *processed_bytes += bytes_read as u64;

            // 计算速度
            let elapsed = start_time.elapsed().as_secs_f64();
            let speed_bps = if elapsed > 0.0 {
                (*processed_bytes as f64 / elapsed) as u64
            } else {
                0
            };

            // 发送进度更新
            let _ = progress_tx.send(ProgressMessage::FileProgress {
                file_index,
                file_processed_bytes: file_processed,
                file_size,
                total_processed_bytes: *processed_bytes,
                speed_bps,
            });

            // 小延迟以避免过于频繁的更新，但也要再次检查取消信号
            thread::sleep(std::time::Duration::from_millis(10));
            
            // 再次检查取消信号
            if cancel_rx.try_recv().is_ok() {
                return Err("cancelled".to_string());
            }
        }

        // 计算哈希
        match plugin_manager.compute_hash(algorithm, &all_data) {
            Ok(mut result) => {
                // 更新实际耗时
                result.duration_ms = file_start_time.elapsed().as_millis() as u64;
                Ok(result)
            }
            Err(e) => Err(e),
        }
    }

    /// 处理进度消息
    fn handle_progress_messages(&mut self) {
        let mut messages = Vec::new();
        let mut should_clear_receiver = false;
        
        // 收集所有消息
        if let Some(receiver) = &self.progress_receiver {
            while let Ok(message) = receiver.try_recv() {
                // 检查是否需要清理接收器
                match &message {
                    ProgressMessage::AllCompleted { .. } |
                    ProgressMessage::Error { .. } |
                    ProgressMessage::Cancelled => {
                        should_clear_receiver = true;
                    }
                    _ => {}
                }
                messages.push(message);
            }
        }
        
        // 处理消息
        for message in messages {
            match message {
                ProgressMessage::Started { total_files, total_bytes } => {
                    self.progress_info = Some(ProgressInfo {
                        current_file_index: 0,
                        total_files,
                        current_file_progress: 0.0,
                        current_file_name: String::new(),
                        current_algorithm: String::new(),
                        overall_progress: 0.0,
                        processed_bytes: 0,
                        total_bytes,
                        speed_bps: 0,
                    });
                }
                ProgressMessage::FileStarted { file_index, file_name, file_size: _, algorithm } => {
                    if let Some(progress) = &mut self.progress_info {
                        progress.current_file_index = file_index;
                        progress.current_file_name = file_name;
                        progress.current_algorithm = algorithm;
                        progress.current_file_progress = 0.0;
                    }
                }
                ProgressMessage::FileProgress { file_index: _, file_processed_bytes, file_size, total_processed_bytes, speed_bps } => {
                    if let Some(progress) = &mut self.progress_info {
                        progress.current_file_progress = if file_size > 0 {
                            file_processed_bytes as f32 / file_size as f32
                        } else {
                            1.0
                        };
                        progress.speed_bps = speed_bps;
                        progress.processed_bytes = total_processed_bytes;
                        
                        // 更新总体进度
                        if progress.total_bytes > 0 {
                            progress.overall_progress = progress.processed_bytes as f32 / progress.total_bytes as f32;
                        }
                    }
                    self.status_message = format!("正在处理: {} ({:.1}%)",
                        self.progress_info.as_ref().map(|p| p.current_file_name.clone()).unwrap_or_default(),
                        self.progress_info.as_ref().map(|p| p.current_file_progress * 100.0).unwrap_or(0.0)
                    );
                }
                ProgressMessage::FileCompleted { file_index: _, result: _ } => {
                    // 不在这里添加结果，等待AllCompleted统一处理
                }
                ProgressMessage::AllCompleted { results } => {
                    // 只添加文件处理的结果，文本输入的结果已经在compute_hashes中添加了
                    self.hash_results.extend(results);
                    self.task_status = TaskStatus::Completed;
                    self.status_message = format!("计算完成，共处理 {} 项", self.hash_results.len());
                    self.progress_info = None;
                }
                ProgressMessage::Error { error } => {
                    self.task_status = TaskStatus::Error(error.clone());
                    self.status_message = format!("计算失败: {}", error);
                    self.progress_info = None;
                }
                ProgressMessage::Cancelled => {
                    self.task_status = TaskStatus::Cancelled;
                    self.status_message = "计算已取消".to_string();
                    self.progress_info = None;
                }
            }
        }
        
        // 清理接收器和发送器
        if should_clear_receiver {
            self.progress_receiver = None;
            self.cancel_sender = None;
        }
    }

    /// 导出结果
    fn export_results(&self) {
        if self.hash_results.is_empty() {
            return;
        }

        let file_name = match self.export_format {
            ExportFormat::Text => "hash_results.txt",
            ExportFormat::Csv => "hash_results.csv",
            ExportFormat::Json => "hash_results.json",
        };

        if let Some(path) = FileDialog::new().set_file_name(file_name).save_file() {
            let content = self.format_results_for_export();
            if let Err(e) = fs::write(&path, content) {
                eprintln!("导出失败: {}", e);
            }
        }
    }

    /// 格式化结果用于导出
    fn format_results_for_export(&self) -> String {
        match self.export_format {
            ExportFormat::Text => self.format_as_text(),
            ExportFormat::Csv => self.format_as_csv(),
            ExportFormat::Json => self.format_as_json(),
        }
    }

    fn format_as_text(&self) -> String {
        let mut output = String::new();
        output.push_str(&format!(
            "哈希计算结果 - {}\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S")
        ));
        
        let selected_algorithms: Vec<String> = self.selected_algorithms
            .iter()
            .filter_map(|(algorithm, &selected)| {
                if selected { Some(algorithm.clone()) } else { None }
            })
            .collect();
        output.push_str(&format!("算法: {}\n\n", selected_algorithms.join(", ")));

        for result in &self.hash_results {
            output.push_str(&format!("文件: {}\n", result.file_path.display()));
            output.push_str(&format!("算法: {}\n", result.algorithm));
            match &result.result {
                Ok(hash_result) => {
                    output.push_str(&format!("哈希值: {}\n", hash_result.hash));
                    if self.show_file_sizes {
                        output.push_str(&format!("大小: {} 字节\n", hash_result.input_size));
                    }
                    if self.show_computation_time {
                        output.push_str(&format!("耗时: {} 毫秒\n", hash_result.duration_ms));
                    }
                }
                Err(e) => {
                    output.push_str(&format!("错误: {}\n", e));
                }
            }
            output.push_str("\n");
        }

        output
    }

    fn format_as_csv(&self) -> String {
        let mut output = String::new();
        output.push_str("文件路径,算法,哈希值,大小(字节),耗时(毫秒),错误信息\n");

        for result in &self.hash_results {
            let file_path = result.file_path.display().to_string();
            match &result.result {
                Ok(hash_result) => {
                    output.push_str(&format!(
                        "{},{},{},{},{},\n",
                        file_path,
                        result.algorithm,
                        hash_result.hash,
                        hash_result.input_size,
                        hash_result.duration_ms
                    ));
                }
                Err(e) => {
                    output.push_str(&format!("{},{},,,,{}\n", file_path, result.algorithm, e));
                }
            }
        }

        output
    }

    fn format_as_json(&self) -> String {
        serde_json::to_string_pretty(&self.hash_results).unwrap_or_else(|_| "{}".to_string())
    }
}

impl eframe::App for MyHasherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 处理进度消息
        self.handle_progress_messages();
        
        // 如果正在计算，请求重绘以更新进度条
        if matches!(self.task_status, TaskStatus::Computing) {
            ctx.request_repaint();
        }

        // 顶部菜单栏
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("文件", |ui| {
                    if ui.button("选择文件").clicked() {
                        self.select_files();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("导出结果").clicked() {
                        self.export_results();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("退出").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("插件", |ui| {
                    if ui.button("插件信息").clicked() {
                        self.show_plugin_info = true;
                        ui.close();
                    }
                    if ui.button("重新加载插件").clicked() {
                        match self.plugin_manager.load_all_plugins() {
                            Ok(count) => {
                                self.plugin_stats = self.plugin_manager.get_stats();
                                // 重新初始化算法选择状态
                                self.selected_algorithms.clear();
                                for algorithm in &self.plugin_stats.algorithms {
                                    self.selected_algorithms.insert(algorithm.clone(), false);
                                }
                                // 默认选中第一个算法
                                if let Some(first_algorithm) = self.plugin_stats.algorithms.first() {
                                    self.selected_algorithms.insert(first_algorithm.clone(), true);
                                }
                                self.status_message = format!("重新加载完成，共 {} 个插件", count);
                            }
                            Err(e) => {
                                self.status_message = format!("重新加载失败: {}", e);
                            }
                        }
                        ui.close();
                    }
                });

                ui.menu_button("帮助", |ui| {
                    if ui.button("关于").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });

        // 底部状态栏
        egui::TopBottomPanel::bottom("bottom_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("状态:");
                ui.label(&self.status_message);
                ui.separator();
                ui.label(format!("插件: {}", self.plugin_stats.total_plugins));
                ui.separator();
                match &self.task_status {
                    TaskStatus::Computing => {
                        ui.spinner();
                        ui.label("计算中...");
                    }
                    TaskStatus::Error(e) => {
                        ui.colored_label(egui::Color32::RED, format!("错误: {}", e));
                    }
                    _ => {}
                }
            });
        });

        // 主内容区域
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("哈希计算器");
            ui.separator();

            // 算法选择 - 改为勾选框
            ui.label("选择算法:");
            ui.separator();
            
            // 显示算法勾选框
            if self.plugin_stats.algorithms.is_empty() {
                ui.label("没有可用的算法插件");
            } else {
                ui.horizontal_wrapped(|ui| {
                    for algorithm in &self.plugin_stats.algorithms {
                        let mut selected = self.selected_algorithms.get(algorithm).copied().unwrap_or(false);
                        if ui.checkbox(&mut selected, algorithm).changed() {
                            self.selected_algorithms.insert(algorithm.clone(), selected);
                        }
                    }
                });
                
                // 添加全选/全不选按钮
                ui.horizontal(|ui| {
                    if ui.button("全选").clicked() {
                        for algorithm in &self.plugin_stats.algorithms {
                            self.selected_algorithms.insert(algorithm.clone(), true);
                        }
                    }
                    if ui.button("全不选").clicked() {
                        for algorithm in &self.plugin_stats.algorithms {
                            self.selected_algorithms.insert(algorithm.clone(), false);
                        }
                    }
                    
                    // 显示选中算法数量
                    let selected_count = self.selected_algorithms.values().filter(|&&v| v).count();
                    ui.label(format!("已选择: {} / {}", selected_count, self.plugin_stats.algorithms.len()));
                });
            }

            ui.separator();

            // 文本输入区域
            ui.collapsing("文本哈希", |ui| {
                ui.label("输入要计算哈希的文本:");
                ui.text_edit_multiline(&mut self.input_text);
            });

            ui.separator();

            // 文件选择区域
            ui.horizontal(|ui| {
                if ui.button("选择文件").clicked() {
                    self.select_files();
                }

                let button_text = if matches!(self.task_status, TaskStatus::Computing) {
                    "取消计算"
                } else {
                    "计算哈希"
                };
                
                if ui.button(button_text).clicked() {
                    self.compute_hashes();
                }

                ui.separator();

                if ui.button("清空结果").clicked() {
                    self.hash_results.clear();
                    self.selected_files.clear();
                    self.input_text.clear();
                    self.status_message = "已清空".to_string();
                }
            });

            // 显示进度条
            if let Some(progress) = &self.progress_info {
                ui.separator();
                ui.group(|ui| {
                    ui.heading("计算进度");
                    
                    // 当前文件信息
                    ui.horizontal(|ui| {
                        ui.label("当前文件:");
                        ui.label(&progress.current_file_name);
                        ui.separator();
                        ui.label("算法:");
                        ui.label(&progress.current_algorithm);
                    });
                    
                    // 当前文件进度条
                    ui.horizontal(|ui| {
                        ui.label("文件进度:");
                        let progress_bar = egui::ProgressBar::new(progress.current_file_progress)
                            .text(format!("{:.1}%", progress.current_file_progress * 100.0));
                        ui.add(progress_bar);
                    });
                    
                    // 总体进度条
                    ui.horizontal(|ui| {
                        ui.label("总体进度:");
                        let overall_progress_bar = egui::ProgressBar::new(progress.overall_progress)
                            .text(format!("{:.1}%", progress.overall_progress * 100.0));
                        ui.add(overall_progress_bar);
                    });
                    
                    // 进度信息
                    ui.horizontal(|ui| {
                        ui.label(format!("文件: {} / {}",
                            progress.current_file_index + 1,
                            progress.total_files
                        ));
                        ui.separator();
                        
                        // 格式化文件大小
                        let (processed_mb, total_mb) = (
                            progress.processed_bytes as f64 / 1024.0 / 1024.0,
                            progress.total_bytes as f64 / 1024.0 / 1024.0
                        );
                        ui.label(format!("数据: {:.1} / {:.1} MB", processed_mb, total_mb));
                        ui.separator();
                        
                        // 格式化速度
                        let speed_mb = progress.speed_bps as f64 / 1024.0 / 1024.0;
                        ui.label(format!("速度: {:.1} MB/s", speed_mb));
                    });
                });
            }

            // 显示选中的文件
            if !self.selected_files.is_empty() {
                ui.separator();
                ui.label(format!("已选择 {} 个文件:", self.selected_files.len()));
                egui::ScrollArea::vertical()
                    .id_salt("selected_files_scroll")
                    .max_height(100.0)
                    .show(ui, |ui| {
                        for file in &self.selected_files {
                            ui.label(file.display().to_string());
                        }
                    });
            }

            // 显示计算结果
            if !self.hash_results.is_empty() {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.heading("计算结果");
                    ui.separator();
                    if ui.button("导出").clicked() {
                        self.export_results();
                    }

                    // 导出格式选择
                    egui::ComboBox::from_label("格式")
                        .selected_text(format!("{:?}", self.export_format))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.export_format,
                                ExportFormat::Text,
                                "Text",
                            );
                            ui.selectable_value(&mut self.export_format, ExportFormat::Csv, "CSV");
                            ui.selectable_value(
                                &mut self.export_format,
                                ExportFormat::Json,
                                "JSON",
                            );
                        });
                });

                egui::ScrollArea::vertical()
                    .id_salt("results_scroll")
                    .show(ui, |ui| {
                    // 按文件分组显示结果
                    let mut file_results: std::collections::HashMap<PathBuf, Vec<&FileHashResult>> = std::collections::HashMap::new();
                    for result in &self.hash_results {
                        file_results.entry(result.file_path.clone()).or_insert_with(Vec::new).push(result);
                    }
                    
                    for (file_path, results) in file_results {
                        ui.group(|ui| {
                            ui.heading(format!("文件: {}", file_path.display()));
                            ui.separator();
                            
                            for result in results {
                                ui.horizontal(|ui| {
                                    ui.label(format!("算法: {}", result.algorithm));
                                    ui.separator();
                                    
                                    match &result.result {
                                        Ok(hash_result) => {
                                            ui.label("哈希值:");
                                            ui.text_edit_singleline(&mut hash_result.hash.clone());
                                            if ui.button("复制").clicked() {
                                                ui.ctx().copy_text(hash_result.hash.clone());
                                            }
                                        }
                                        Err(e) => {
                                            ui.colored_label(egui::Color32::RED, format!("错误: {}", e));
                                        }
                                    }
                                });
                                
                                if let Ok(hash_result) = &result.result {
                                    ui.horizontal(|ui| {
                                        if self.show_file_sizes {
                                            ui.label(format!("大小: {} 字节", hash_result.input_size));
                                        }
                                        if self.show_computation_time {
                                            ui.label(format!("耗时: {} 毫秒", hash_result.duration_ms));
                                        }
                                    });
                                }
                                ui.separator();
                            }
                        });
                    }
                });
            }
        });

        // 插件信息窗口
        if self.show_plugin_info {
            egui::Window::new("插件信息")
                .open(&mut self.show_plugin_info)
                .show(ctx, |ui| {
                    ui.label(format!("已加载插件数: {}", self.plugin_stats.total_plugins));
                    ui.separator();

                    for plugin_info in self.plugin_manager.get_plugin_list() {
                        ui.group(|ui| {
                            ui.label(format!("名称: {}", plugin_info.name));
                            ui.label(format!("版本: {}", plugin_info.version));
                            ui.label(format!("作者: {}", plugin_info.author));
                            ui.label(format!("算法: {}", plugin_info.algorithm));
                            ui.label(format!("描述: {}", plugin_info.description));
                        });
                    }
                });
        }

        // 关于窗口
        if self.show_about {
            egui::Window::new("关于")
                .open(&mut self.show_about)
                .show(ctx, |ui| {
                    ui.heading("My Hasher");
                    ui.label("版本: 0.1.0");
                    ui.separator();
                    ui.label("基于插件的哈希计算器");
                    ui.label("支持多种哈希算法，通过插件扩展功能");
                    ui.separator();
                    ui.label("使用 Rust + egui 开发");
                });
        }
    }
}
