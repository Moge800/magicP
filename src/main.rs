#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use ini::Ini;
use std::net::UdpSocket;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([400.0, 250.0])
            .with_title("Wake-on-LAN"),
        ..Default::default()
    };
    
    eframe::run_native(
        "Wake-on-LAN",
        options,
        Box::new(|_cc| Ok(Box::new(WolApp::new()))),
    )
}

struct WolApp {
    mac_address: String,
    broadcast_address: String,
    send_count: u32,
    status_message: String,
    config_path: PathBuf,
}

impl WolApp {
    fn new() -> Self {
        let config_path = Self::get_config_path();
        let (mac_address, broadcast_address, send_count) = Self::load_config(&config_path);
        
        Self {
            mac_address,
            broadcast_address,
            send_count,
            status_message: String::new(),
            config_path,
        }
    }
    
    fn get_config_path() -> PathBuf {
        let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("magicP");
        std::fs::create_dir_all(&path).ok();
        path.push("config.ini");
        path
    }
    
    fn load_config(path: &PathBuf) -> (String, String, u32) {
        if let Ok(conf) = Ini::load_from_file(path) {
            let section = conf.section(Some("Settings"));
            if let Some(s) = section {
                let mac = s.get("mac_address").unwrap_or("").to_string();
                let broadcast = s.get("broadcast_address").unwrap_or("255.255.255.255").to_string();
                let count = s.get("send_count").unwrap_or("3").parse().unwrap_or(3);
                return (mac, broadcast, count);
            }
        }
        (String::new(), "255.255.255.255".to_string(), 3)
    }
    
    fn save_config(&self) {
        let mut conf = Ini::new();
        conf.with_section(Some("Settings"))
            .set("mac_address", &self.mac_address)
            .set("broadcast_address", &self.broadcast_address)
            .set("send_count", &self.send_count.to_string());
        
        if let Err(e) = conf.write_to_file(&self.config_path) {
            eprintln!("設定保存エラー: {}", e);
        }
    }
    
    fn parse_mac_address(&self) -> Option<[u8; 6]> {
        let cleaned: String = self.mac_address
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        
        if cleaned.len() != 12 {
            return None;
        }
        
        let mut mac = [0u8; 6];
        for i in 0..6 {
            mac[i] = u8::from_str_radix(&cleaned[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(mac)
    }
    
    fn create_magic_packet(&self, mac: [u8; 6]) -> Vec<u8> {
        let mut packet = vec![0xFFu8; 6];
        for _ in 0..16 {
            packet.extend_from_slice(&mac);
        }
        packet
    }
    
    fn send_wol(&mut self) {
        let mac = match self.parse_mac_address() {
            Some(m) => m,
            None => {
                self.status_message = "❌ MACアドレスが無効です (例: AA:BB:CC:DD:EE:FF)".to_string();
                return;
            }
        };
        
        let packet = self.create_magic_packet(mac);
        
        let socket = match UdpSocket::bind("0.0.0.0:0") {
            Ok(s) => s,
            Err(e) => {
                self.status_message = format!("❌ ソケット作成エラー: {}", e);
                return;
            }
        };
        
        if let Err(e) = socket.set_broadcast(true) {
            self.status_message = format!("❌ ブロードキャスト設定エラー: {}", e);
            return;
        }
        
        let target = format!("{}:9", self.broadcast_address);
        
        let mut success_count = 0;
        for _ in 0..self.send_count {
            match socket.send_to(&packet, &target) {
                Ok(_) => success_count += 1,
                Err(e) => {
                    self.status_message = format!("❌ 送信エラー: {}", e);
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        
        self.status_message = format!(
            "✅ Magic Packet を {} 回送信しました\n   対象MAC: {}",
            success_count, self.mac_address
        );
        
        self.save_config();
    }
}

impl eframe::App for WolApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Wake-on-LAN Magic Packet 送信");
            
            ui.add_space(15.0);
            
            egui::Grid::new("input_grid")
                .num_columns(2)
                .spacing([10.0, 10.0])
                .show(ui, |ui| {
                    ui.label("MACアドレス:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mac_address)
                            .hint_text("AA:BB:CC:DD:EE:FF")
                            .desired_width(200.0)
                    );
                    ui.end_row();
                    
                    ui.label("ブロードキャスト:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.broadcast_address)
                            .hint_text("255.255.255.255")
                            .desired_width(200.0)
                    );
                    ui.end_row();
                    
                    ui.label("送信回数:");
                    ui.add(egui::Slider::new(&mut self.send_count, 1..=10));
                    ui.end_row();
                });
            
            ui.add_space(20.0);
            
            ui.horizontal(|ui| {
                ui.add_space(100.0);
                if ui.add_sized([150.0, 40.0], egui::Button::new("📤 送信")).clicked() {
                    self.send_wol();
                }
            });
            
            ui.add_space(15.0);
            
            if !self.status_message.is_empty() {
                ui.separator();
                ui.add_space(10.0);
                ui.label(&self.status_message);
            }
        });
    }
    
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
    }
}

