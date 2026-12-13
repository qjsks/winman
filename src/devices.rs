//! 设备管理器：SetupAPI 枚举 PnP 设备、按类别分组、显示状态与详情。

use std::collections::BTreeMap;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Status, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW,
    DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA, SPDRP_CLASS, SPDRP_DEVICEDESC, SPDRP_DRIVER,
    SPDRP_FRIENDLYNAME, SPDRP_MFG,
};

use crate::util::{from_wide, to_wide};

pub struct Device {
    pub name: String,
    pub class_raw: String,
    pub class_cn: String,
    pub instance_id: String,
    pub mfg: String,
    pub driver: String,
    pub problem: u32,
    pub status: u32,
}

impl Device {
    pub fn healthy(&self) -> bool {
        self.problem == 0 && (self.status & 0x400) == 0 // DN_HAS_PROBLEM
    }
}

fn class_cn(raw: &str) -> String {
    let cn = match raw {
        "Display" => "显示适配器",
        "Net" => "网络适配器",
        "USB" => "通用串行总线控制器",
        "HIDClass" => "人机接口设备",
        "Keyboard" => "键盘",
        "Mouse" => "鼠标和其他指针设备",
        "DiskDrive" => "磁盘驱动器",
        "Volume" => "存储卷",
        "SCSIAdapter" => "存储控制器",
        "HDC" => "IDE ATA/ATAPI 控制器",
        "Processor" => "处理器",
        "System" => "系统设备",
        "SoftwareDevice" => "软件设备",
        "AudioEndpoint" => "音频端点",
        "MEDIA" => "声音、视频和游戏控制器",
        "Monitor" => "监视器",
        "Biometric" => "生物识别设备",
        "Bluetooth" => "蓝牙",
        "PrintQueue" => "打印机",
        "Image" => "图像设备",
        "Camera" => "摄像头",
        "Media" => "影像设备",
        "Battery" => "电池",
        "Computer" => "计算机",
        "Firmware" => "固件",
        "SecurityDevices" => "安全设备",
        "SmartCardReader" => "智能卡读卡器",
        "WPD" => "便携设备",
        "USBDevice" => "USB 设备",
        "SmartCard" => "智能卡",
        "Sensors" => "传感器",
        "Ports" => "端口（COM 和 LPT）",
        "Modem" => "调制解调器",
        "PCMCIA" => "PCMCIA 适配器",
        "1394" => "IEEE 1394 主机控制器",
        "Dot4" => "Dot4 设备",
        _ => "",
    };
    if cn.is_empty() {
        raw.to_owned()
    } else {
        cn.to_owned()
    }
}

unsafe fn get_prop(
    hdev: isize,
    info: &mut SP_DEVINFO_DATA,
    prop: u32,
) -> Option<String> {
    let mut buf = vec![0u8; 2048];
    let mut kind = 0u32;
    let mut need = 0u32;
    let ok = unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            hdev,
            info,
            prop,
            &mut kind,
            buf.as_mut_ptr(),
            buf.len() as u32,
            &mut need,
        )
    };
    if ok == 0 || need == 0 {
        return None;
    }
    let n = (need as usize).min(buf.len());
    let words: Vec<u16> = buf[..n]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s = from_wide(&words);
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

pub fn enumerate() -> Result<Vec<Device>, String> {
    let mut out = Vec::new();
    unsafe {
        let hdev = SetupDiGetClassDevsW(
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        );
        if hdev == isize::MAX || hdev == 0 {
            return Err(format!("SetupDiGetClassDevsW 失败: {}", std::io::Error::last_os_error()));
        }

        let mut idx = 0u32;
        loop {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(hdev, idx, &mut info) == 0 {
                break;
            }
            idx += 1;

            let desc = get_prop(hdev, &mut info, SPDRP_DEVICEDESC);
            let friendly = get_prop(hdev, &mut info, SPDRP_FRIENDLYNAME);
            let class_raw = get_prop(hdev, &mut info, SPDRP_CLASS).unwrap_or_default();
            let mfg = get_prop(hdev, &mut info, SPDRP_MFG).unwrap_or_default();
            let driver = get_prop(hdev, &mut info, SPDRP_DRIVER).unwrap_or_default();

            let mut idbuf = vec![0u16; 1024];
            let mut need = 0u32;
            let _ = SetupDiGetDeviceInstanceIdW(
                hdev,
                &mut info,
                idbuf.as_mut_ptr(),
                idbuf.len() as u32,
                &mut need,
            );
            let instance_id = from_wide(&idbuf);

            let mut status = 0u32;
            let mut problem = 0u32;
            let _ = CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0);

            let name = friendly
                .or(desc)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| instance_id.clone());

            out.push(Device {
                name,
                class_cn: class_cn(&class_raw),
                class_raw,
                instance_id,
                mfg,
                driver,
                problem,
                status,
            });
        }

        SetupDiDestroyDeviceInfoList(hdev);
    }
    out.sort_by(|a, b| a.class_cn.cmp(&b.class_cn).then(a.name.cmp(&b.name)));
    Ok(out)
}

pub struct Devices {
    pub list: Vec<Device>,
    pub groups: BTreeMap<String, Vec<usize>>,
    pub class_sel: Option<String>,
    pub selected: Option<usize>,
    pub filter: String,
    pub error: Option<String>,
    pub only_problem: bool,
}

impl Devices {
    pub fn new() -> Self {
        let mut d = Devices {
            list: Vec::new(),
            groups: BTreeMap::new(),
            class_sel: None,
            selected: None,
            filter: String::new(),
            error: None,
            only_problem: false,
        };
        d.reload();
        d
    }

    pub fn reload(&mut self) {
        self.groups.clear();
        self.selected = None;
        match enumerate() {
            Ok(list) => {
                for (i, dev) in list.iter().enumerate() {
                    self.groups
                        .entry(dev.class_cn.clone())
                        .or_default()
                        .push(i);
                }
                self.list = list;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e);
                self.list.clear();
            }
        }
    }

    fn is_selected_class(&self, c: &str) -> bool {
        self.class_sel.as_deref() == Some(c)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("⟳ 重新扫描").clicked() {
                self.reload();
            }
            ui.checkbox(&mut self.only_problem, "只看有问题的设备");
            ui.separator();
            let mut bad = 0;
            for d in &self.list {
                if !d.healthy() {
                    bad += 1;
                }
            }
            ui.label(format!("共 {} 台设备", self.list.len()));
            if bad > 0 {
                ui.label(egui::RichText::new(format!("⚠ {bad} 台异常")).color(egui::Color32::from_rgb(240, 160, 80)));
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("筛选设备名 / 实例 ID")
                    .desired_width(260.0),
            );
        });

        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::RED, format!("枚举失败: {e}"));
            return;
        }

        ui.separator();

        // ---- 左侧类别 ----
        let flt = self.filter.to_lowercase();
        let mut sorted_classes: Vec<(String, usize, usize)> = Vec::new();
        for (cls, idxs) in &self.groups {
            let bad = idxs.iter().filter(|&&i| !self.list[i].healthy()).count();
            let total = idxs.len();
            if self.only_problem && bad == 0 {
                continue;
            }
            if !flt.is_empty() {
                let hit = idxs.iter().any(|&i| {
                    let d = &self.list[i];
                    d.name.to_lowercase().contains(&flt)
                        || d.instance_id.to_lowercase().contains(&flt)
                });
                if !hit {
                    continue;
                }
            }
            sorted_classes.push((cls.clone(), total, bad));
        }
        sorted_classes.sort_by(|a, b| a.0.cmp(&b.0));

        egui::SidePanel::left("dev_classes")
            .resizable(true)
            .default_width(230.0)
            .show_inside(ui, |ui| {
                ui.add_space(4.0);
                if ui
                    .selectable_label(self.class_sel.is_none(), egui::RichText::new("全部设备").strong())
                    .clicked()
                {
                    self.class_sel = None;
                }
                ui.add_space(4.0);
                let mut pick: Option<Option<String>> = None;
                egui::ScrollArea::vertical()
                    .id_salt("classes_scroll")
                    .show(ui, |ui| {
                        for (cls, total, bad) in &sorted_classes {
                            let mut text = cls.clone();
                            if *bad > 0 {
                                text.push_str(&format!("  ({bad} 异常)"));
                            } else {
                                text.push_str(&format!("  ({total})"));
                            }
                            let label = if *bad > 0 {
                                egui::RichText::new(text).color(egui::Color32::from_rgb(240, 160, 80))
                            } else {
                                egui::RichText::new(text)
                            };
                            if ui.selectable_label(self.is_selected_class(cls), label).clicked() {
                                pick = Some(Some(cls.clone()));
                            }
                        }
                    });
                if let Some(p) = pick {
                    self.class_sel = p;
                }
            });

        // ---- 右侧设备 ----
        let mut open_selected: Option<usize> = None;
        egui::ScrollArea::vertical()
            .id_salt("dev_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let classes: Vec<String> = if let Some(cls) = self.class_sel.clone() {
                    vec![cls]
                } else {
                    sorted_classes.iter().map(|x| x.0.clone()).collect()
                };

                for cls in classes {
                    let Some(idxs) = self.groups.get(&cls) else { continue };
                    let shown: Vec<usize> = idxs
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let d = &self.list[i];
                            if self.only_problem && d.healthy() {
                                return false;
                            }
                            if flt.is_empty() {
                                return true;
                            }
                            d.name.to_lowercase().contains(&flt)
                                || d.instance_id.to_lowercase().contains(&flt)
                        })
                        .collect();
                    if shown.is_empty() {
                        continue;
                    }

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("▾ {cls}")).strong().size(15.0));
                    ui.add_space(2.0);

                    for i in shown {
                        let d = &self.list[i];
                        let healthy = d.healthy();
                        let icon = if healthy { "✓" } else { "⚠" };
                        let color = if healthy {
                            egui::Color32::from_rgb(120, 200, 130)
                        } else {
                            egui::Color32::from_rgb(240, 160, 80)
                        };
                        let text = egui::RichText::new(format!("{icon}  {}", d.name)).color(
                            if healthy {
                                ui.visuals().text_color()
                            } else {
                                color
                            },
                        );
                        let resp = ui.add(
                            egui::Label::new(text)
                                .sense(egui::Sense::click())
                                .truncate(),
                        );
                        if resp.clicked() {
                            open_selected = Some(i);
                        }
                        if !healthy {
                            ui.label(
                                egui::RichText::new(format!(
                                    "      问题代码 {}  状态 0x{:X}",
                                    d.problem, d.status
                                ))
                                .small()
                                .color(color),
                            );
                        }
                    }
                }
            });

        if let Some(i) = open_selected {
            self.selected = Some(i);
        }

        // ---- 详情 ----
        if let Some(i) = self.selected {
            if let Some(d) = self.list.get(i) {
                ui.separator();
                egui::CollapsingHeader::new("设备详情")
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::Grid::new("dev_detail")
                            .num_columns(2)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                ui.label("名称");
                                ui.label(&d.name);
                                ui.end_row();
                                ui.label("类别");
                                ui.label(format!("{}（{}）", d.class_cn, d.class_raw));
                                ui.end_row();
                                ui.label("制造商");
                                ui.label(if d.mfg.is_empty() { "-" } else { &d.mfg });
                                ui.end_row();
                                ui.label("驱动键");
                                ui.label(if d.driver.is_empty() { "-" } else { &d.driver });
                                ui.end_row();
                                ui.label("状态");
                                if d.healthy() {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(120, 200, 130),
                                        "工作正常",
                                    );
                                } else {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(240, 160, 80),
                                        format!("异常（问题代码 {}）", d.problem),
                                    );
                                }
                                ui.end_row();
                                ui.label("实例 ID");
                                let r = ui.add(
                                    egui::Label::new(egui::RichText::new(&d.instance_id).monospace())
                                        .truncate(),
                                );
                                if r.clicked() {
                                    ui.ctx().copy_text(d.instance_id.clone());
                                }
                                r.on_hover_text("点击复制");
                                ui.end_row();
                            });
                    });
            }
        }

        let _ = to_wide(""); // 保持 import 使用
    }
}
