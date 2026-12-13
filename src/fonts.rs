//! 系统字体加载：egui 默认字体不含 CJK，这里把 Windows 自带中文字体塞进去。

use std::sync::Arc;

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // 优先单字形 TTF（ttc 集合字体部分版本解析不了）
    const CANDIDATES: &[&str] = &[
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];

    let mut loaded = None;
    for p in CANDIDATES {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 100_000 {
                loaded = Some((*p, bytes));
                break;
            }
        }
    }

    if let Some((path, bytes)) = loaded {
        eprintln!("[font] 使用中文字体: {path} ({} KB)", bytes.len() / 1024);
        fonts
            .font_data
            .insert("cjk".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        // 追加到末尾：默认字体（含 emoji/符号）优先，缺字才回落到中文字体
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("cjk".to_owned());
        }
    } else {
        eprintln!("[font] 没找到中文字体，界面里的中文会显示成方块");
    }

    ctx.set_fonts(fonts);
}
