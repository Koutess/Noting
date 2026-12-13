use eframe::egui;

#[cfg(feature = "bundled-fonts")]
pub fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let mono = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
    let sans = include_bytes!("../assets/fonts/Inter-Regular.ttf");

    fonts.font_data.insert(
        "jetbrains".into(),
        egui::FontData::from_static(mono).into(),
    );
    fonts.font_data.insert(
        "inter".into(),
        egui::FontData::from_static(sans).into(),
    );

    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains".into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());

    ctx.set_fonts(fonts);
}

#[cfg(not(feature = "bundled-fonts"))]
pub fn setup(_: &egui::Context) {}
