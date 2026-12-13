//! 资源管理器：盘符、目录浏览、排序、打开、删除到回收站。

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::time::SystemTime;

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::UI::Shell::{
    SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT,
};

use crate::util::{fmt_size, fmt_time, from_wide, to_wide};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
    Type,
}

impl SortKey {
    fn label(self) -> &'static str {
        match self {
            SortKey::Name => "名称",
            SortKey::Size => "大小",
            SortKey::Modified => "修改时间",
            SortKey::Type => "类型",
        }
    }
}

pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
}

#[derive(Clone)]
pub struct Drive {
    pub root: String,
    pub label: String,
    pub kind: &'static str,
    pub total: u64,
    pub free: u64,
}

fn drive_kind(t: u32) -> &'static str {
    match t {
        2 => "可移动",
        3 => "本地磁盘",
        4 => "网络",
        5 => "光驱",
        6 => "内存盘",
        _ => "未知",
    }
}

fn list_drives() -> Vec<Drive> {
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let wroot = to_wide(&root);
        let dtype = unsafe { GetDriveTypeW(wroot.as_ptr()) };
        if dtype == 1 {
            continue; // DRIVE_NO_ROOT_DIR
        }

        let mut name = vec![0u16; 260];
        let ok = unsafe {
            GetVolumeInformationW(
                wroot.as_ptr(),
                name.as_mut_ptr(),
                name.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        let label = if ok != 0 {
            let s = from_wide(&name);
            if s.is_empty() {
                "本地磁盘".to_owned()
            } else {
                s
            }
        } else {
            "驱动器".to_owned()
        };

        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(wroot.as_ptr(), &mut free_avail, &mut total, &mut total_free)
        };
        let (free, total) = if ok != 0 { (total_free, total) } else { (0, 0) };

        out.push(Drive {
            root,
            label,
            kind: drive_kind(dtype),
            total,
            free,
        });
    }
    out
}

/// 删到回收站
pub fn recycle(path: &PathBuf) -> bool {
    let mut from: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    from.push(0);
    from.push(0);

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    r == 0 && op.fAnyOperationsAborted == 0
}

pub struct Explorer {
    pub cwd: PathBuf,
    pub path_input: String,
    pub entries: Vec<Entry>,
    pub selected: Option<usize>,
    pub sort: SortKey,
    pub asc: bool,
    pub show_hidden: bool,
    pub drives: Vec<Drive>,
    pub status: String,
    pub history: Vec<PathBuf>,
    pub hist_pos: usize,
    pub new_folder: Option<String>,
}

impl Explorer {
    pub fn new() -> Self {
        let mut ex = Explorer {
            cwd: std::env::var("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("C:\\")),
            path_input: String::new(),
            entries: Vec::new(),
            selected: None,
            sort: SortKey::Name,
            asc: true,
            show_hidden: false,
            drives: list_drives(),
            status: String::new(),
            history: Vec::new(),
            hist_pos: 0,
            new_folder: None,
        };
        ex.refresh();
        ex
    }

    /// 过滤+排序后的 entries 下标
    fn visible(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.entries.len())
            .filter(|&i| self.show_hidden || !self.entries[i].hidden)
            .collect();
        let entries = &self.entries;
        v.sort_by(|&a, &b| {
            let (ea, eb) = (&entries[a], &entries[b]);
            let d = eb.is_dir.cmp(&ea.is_dir);
            if d != std::cmp::Ordering::Equal {
                return d;
            }
            let o = match self.sort {
                SortKey::Name => ea
                    .name
                    .to_lowercase()
                    .cmp(&eb.name.to_lowercase()),
                SortKey::Size => ea.size.cmp(&eb.size),
                SortKey::Modified => ea.modified.cmp(&eb.modified),
                SortKey::Type => ea
                    .path
                    .extension()
                    .map(|x| x.to_string_lossy().to_lowercase())
                    .cmp(
                        &eb.path
                            .extension()
                            .map(|x| x.to_string_lossy().to_lowercase()),
                    ),
            };
            if self.asc {
                o
            } else {
                o.reverse()
            }
        });
        v
    }

    fn sort_by_key(&mut self, key: SortKey) {
        if self.sort == key {
            self.asc = !self.asc;
        } else {
            self.sort = key;
            self.asc = true;
        }
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        self.selected = None;
        match std::fs::read_dir(&self.cwd) {
            Ok(rd) => {
                for item in rd.flatten() {
                    let p = item.path();
                    let name = item.file_name().to_string_lossy().to_string();
                    let meta = item.metadata().ok();
                    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    let modified = meta.as_ref().and_then(|m| m.modified().ok());
                    let hidden = name.starts_with('.')
                        || meta
                            .as_ref()
                            .map(|m| (m.file_attributes() & 0x2) != 0)
                            .unwrap_or(false);
                    self.entries.push(Entry {
                        name,
                        path: p,
                        is_dir,
                        size,
                        modified,
                        hidden,
                    });
                }
                let n = self.entries.len();
                let shown = self.entries.iter().filter(|e| !e.hidden).count();
                self.status = if self.show_hidden {
                    format!("{n} 个项目")
                } else {
                    format!("{shown} 个项目（共 {n} 个，含隐藏）")
                };
            }
            Err(e) => {
                self.status = format!("读取失败: {e}");
            }
        }
        self.path_input = self.cwd.to_string_lossy().to_string();
    }

    fn navigate(&mut self, p: PathBuf) {
        if !p.exists() {
            self.status = format!("路径不存在: {}", p.display());
            return;
        }
        self.cwd = p;
        if self.hist_pos + 1 < self.history.len() {
            self.history.truncate(self.hist_pos + 1);
        }
        self.history.push(self.cwd.clone());
        self.hist_pos = self.history.len() - 1;
        self.refresh();
    }

    fn go_up(&mut self) {
        if let Some(p) = self.cwd.parent().map(|p| p.to_path_buf()) {
            self.navigate(p);
        }
    }

    fn back(&mut self) {
        if self.hist_pos > 0 {
            self.hist_pos -= 1;
            let p = self.history[self.hist_pos].clone();
            self.cwd = p;
            self.refresh();
        }
    }

    fn forward(&mut self) {
        if self.hist_pos + 1 < self.history.len() {
            self.hist_pos += 1;
            let p = self.history[self.hist_pos].clone();
            self.cwd = p;
            self.refresh();
        }
    }

    fn open_entry(&mut self, idx: usize) {
        let Some(e) = self.entries.get(idx) else { return };
        if e.is_dir {
            let p = e.path.clone();
            self.navigate(p);
        } else {
            crate::util::shell_open(&e.path);
        }
    }

    fn delete_selected(&mut self) {
        let Some(i) = self.selected else { return };
        let Some(e) = self.entries.get(i) else { return };
        let p = e.path.clone();
        if recycle(&p) {
            self.status = format!("已删除到回收站: {}", e.name);
            self.refresh();
        } else {
            self.status = format!("删除失败: {}", e.name);
        }
    }

    fn selection_info(&mut self) -> Option<(String, String, bool)> {
        let i = self.selected?;
        let e = self.entries.get(i)?;
        Some((
            e.path.to_string_lossy().to_string(),
            e.name.clone(),
            e.is_dir,
        ))
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // ---------- 工具栏 ----------
        ui.horizontal(|ui| {
            let btn = |ui: &mut egui::Ui, icon: &str, tip: &str| -> bool {
                ui.add(egui::Button::new(icon).min_size(egui::vec2(30.0, 24.0)))
                    .on_hover_text(tip)
                    .clicked()
            };
            if btn(ui, "◀", "后退") {
                self.back();
            }
            if btn(ui, "▶", "前进") {
                self.forward();
            }
            if btn(ui, "↑", "上一级") {
                self.go_up();
            }
            if btn(ui, "⟳", "刷新") {
                self.refresh();
            }
            ui.separator();
            if ui.button("新建文件夹").clicked() {
                self.new_folder = Some("新建文件夹".into());
            }
            let sel = self.selection_info();
            if let Some((_, name, _)) = &sel {
                if ui.button(format!("删除「{name}」")).clicked() {
                    self.delete_selected();
                }
            }
            ui.separator();
            ui.checkbox(&mut self.show_hidden, "隐藏项");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("sort_key")
                    .selected_text(format!("排序: {}", self.sort.label()))
                    .show_ui(ui, |ui| {
                        for k in [SortKey::Name, SortKey::Size, SortKey::Modified, SortKey::Type] {
                            if ui.selectable_label(self.sort == k, k.label()).clicked() {
                                self.sort_by_key(k);
                            }
                        }
                    });
            });
        });

        // ---------- 地址栏 ----------
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.path_input)
                    .desired_width(f32::INFINITY)
                    .hint_text("输入路径后回车"),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let p = PathBuf::from(self.path_input.trim().to_string());
                self.navigate(p);
            }
        });

        // ---------- 新建文件夹 ----------
        let mut clear_new = false;
        if let Some(mut name) = self.new_folder.take() {
            let mut submit = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                ui.label("文件夹名:");
                let r = ui.text_edit_singleline(&mut name);
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                if ui.button("创建").clicked() {
                    submit = true;
                }
                if ui.button("取消").clicked() {
                    cancel = true;
                }
            });
            if submit {
                let target = self.cwd.join(&name);
                match std::fs::create_dir(&target) {
                    Ok(_) => {
                        self.status = format!("已创建 {name}");
                        self.refresh();
                        clear_new = true;
                    }
                    Err(e) => {
                        self.status = format!("创建失败: {e}");
                        self.new_folder = Some(name);
                    }
                }
            } else if !cancel {
                self.new_folder = Some(name);
            }
        }
        let _ = clear_new;

        ui.separator();

        // ---------- 盘符侧栏 ----------
        egui::SidePanel::left("drives_panel")
            .resizable(true)
            .default_width(220.0)
            .show_inside(ui, |ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("此电脑").strong());
                ui.add_space(4.0);
                let drives = self.drives.clone();
                let mut target: Option<PathBuf> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for d in &drives {
                        let text = format!("{}{}", &d.root[..2], if d.total > 0 {
                            format!("  {}", d.label)
                        } else {
                            String::new()
                        });
                        let is_cur = self.cwd.starts_with(&d.root);
                        if ui.selectable_label(is_cur, egui::RichText::new(text).strong()).clicked()
                        {
                            target = Some(PathBuf::from(&d.root));
                        }
                        if d.total > 0 {
                            let used = (d.total - d.free) as f64 / d.total as f64;
                            ui.add(
                                egui::ProgressBar::new(used as f32)
                                    .desired_width(ui.available_width() - 8.0)
                                    .text(format!("剩 {}", fmt_size(d.free))),
                            );
                        }
                        ui.label(egui::RichText::new(d.kind).small().weak());
                        ui.add_space(8.0);
                    }
                });
                ui.separator();
                if ui.button("刷新盘符").clicked() {
                    self.drives = list_drives();
                }
                if let Some(t) = target {
                    self.navigate(t);
                }
            });

        // ---------- 文件列表 ----------
        let vis = self.visible();
        let mut open_idx: Option<usize> = None;
        let mut new_sel: Option<usize> = self.selected;

        egui::ScrollArea::both()
            .id_salt("file_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("file_grid")
                    .num_columns(4)
                    .striped(true)
                    .spacing([18.0, 3.0])
                    .show(ui, |ui| {
                        let hdr = |ui: &mut egui::Ui, t: &str, k: SortKey, cur: SortKey, asc: bool| {
                            let mark = if cur == k {
                                if asc {
                                    " ↑"
                                } else {
                                    " ↓"
                                }
                            } else {
                                ""
                            };
                            ui.label(egui::RichText::new(format!("{t}{mark}")).strong());
                        };
                        hdr(ui, "名称", SortKey::Name, self.sort, self.asc);
                        hdr(ui, "大小", SortKey::Size, self.sort, self.asc);
                        hdr(ui, "修改时间", SortKey::Modified, self.sort, self.asc);
                        hdr(ui, "类型", SortKey::Type, self.sort, self.asc);
                        ui.end_row();

                        if vis.is_empty() {
                            ui.label(egui::RichText::new("（空目录）").weak());
                            ui.end_row();
                        }

                        for &i in &vis {
                            let e = &self.entries[i];
                            let icon = if e.is_dir { "▸" } else { "·" };
                            let col = if e.is_dir {
                                egui::Color32::from_rgb(120, 180, 255)
                            } else {
                                ui.visuals().text_color()
                            };
                            let resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("{icon} {}", e.name)).color(col),
                                )
                                .sense(egui::Sense::click())
                                .truncate(),
                            );
                            if resp.clicked() {
                                new_sel = Some(i);
                            }
                            if resp.double_clicked() {
                                open_idx = Some(i);
                            }
                            let (sz, tm, ty) = (
                                if e.is_dir {
                                    String::new()
                                } else {
                                    fmt_size(e.size)
                                },
                                e.modified.map(fmt_time).unwrap_or_else(|| "-".into()),
                                if e.is_dir {
                                    "文件夹".to_owned()
                                } else {
                                    e.name
                                        .rsplit_once('.')
                                        .map(|(_, x)| format!("{} 文件", x.to_uppercase()))
                                        .unwrap_or_else(|| "文件".to_owned())
                                },
                            );
                            ui.label(sz);
                            ui.label(tm);
                            ui.label(egui::RichText::new(ty).weak());
                            ui.end_row();
                        }
                    });
            });

        self.selected = new_sel;
        if let Some(i) = open_idx {
            self.open_entry(i);
        }

        // ---------- 状态栏 ----------
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&self.status).small().weak());
            if let Some((path, _, _)) = self.selection_info() {
                ui.separator();
                let txt = ui.add(
                    egui::Label::new(egui::RichText::new(&path).small().weak())
                        .truncate(),
                );
                if txt.clicked() {
                    ui.ctx().copy_text(path.clone());
                }
                txt.on_hover_text("点击复制完整路径");
            }
        });
    }
}
