use super::Tool;
use eframe::egui::*;

pub(super) fn swatches(editor: &crate::editor::Editor) -> [Color32; 24] {
    editor.palette().0.each_ref().map(|s| {
        let [r, g, b] = s.rgb;
        Color32::from_rgb(r, g, b)
    })
}
#[cfg(test)]
pub(super) static COLORS: std::sync::LazyLock<[Color32; 24]> = std::sync::LazyLock::new(|| {
    crate::palette::PALETTE.map(|[r, g, b]| Color32::from_rgb(r, g, b))
});
pub const WINE: Color32 = Color32::from_rgb(150, 52, 81);
pub const DARK: Color32 = Color32::from_rgb(103, 23, 50);
pub const PAPER: Color32 = Color32::from_rgb(246, 243, 239);
pub const BLUSH: Color32 = Color32::from_rgb(248, 229, 234);
pub const LINE: Color32 = Color32::from_rgb(230, 223, 217);
pub const INK: Color32 = Color32::from_rgb(48, 40, 45);
pub const MUTED: Color32 = Color32::from_rgb(112, 100, 106);

pub fn bold(label: &str, size: f32) -> RichText {
    RichText::new(label).font(FontId::new(size, FontFamily::Name("bold".into())))
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "noto".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "bold".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Bold.ttf")).into(),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "noto".into());
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), vec!["bold".into()]);
    ctx.set_fonts(fonts);
    let mut v = Visuals::light();
    v.panel_fill = Color32::WHITE;
    v.hyperlink_color = WINE;
    v.selection.bg_fill = BLUSH;
    v.selection.stroke = Stroke::new(1., DARK);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
    v.widgets.noninteractive.fg_stroke.color = INK;
    v.widgets.inactive.fg_stroke.color = INK;
    v.widgets.inactive.bg_fill = PAPER;
    v.widgets.inactive.weak_bg_fill = PAPER;
    v.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
    for w in [
        &mut v.widgets.active,
        &mut v.widgets.hovered,
        &mut v.widgets.open,
    ] {
        w.weak_bg_fill = BLUSH;
        w.bg_fill = BLUSH;
        w.bg_stroke = Stroke::new(1., WINE);
        w.fg_stroke.color = DARK;
    }
    v.weak_text_color = Some(MUTED);
    ctx.set_theme(Theme::Light);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size.y = 29.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.));
    });
}

pub fn tool(ui: &mut Ui, tool: Tool, selected: bool, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 47.), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label));
    let p = ui.painter();
    let color = if selected { DARK } else { INK };
    if selected || response.hovered() {
        p.rect_filled(rect, 9., if selected { BLUSH } else { PAPER });
    }
    let center = rect.center_top() + vec2(0., 18.);
    let stroke = Stroke::new(1.65, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| center + vec2(x, y)).collect(),
            stroke,
        ));
    };
    match tool {
        Tool::Line => {
            line(&[(-7., 7.), (7., -7.)]);
            for n in [-7., 7.] {
                p.circle_filled(center + vec2(n, -n), 2.6, color);
            }
        }
        Tool::Fill => {
            line(&[
                (-10., 1.),
                (-1., -8.),
                (7., 0.),
                (-2., 9.),
                (-10., 1.),
                (6., 1.),
            ]);
            line(&[(-5., -10.), (0., -2.)]);
            p.circle_filled(center + vec2(8., 7.), 2.4, color);
        }
        Tool::Draw => {
            line(&[
                (-9., 9.),
                (-8., 4.),
                (5., -9.),
                (9., -5.),
                (-4., 8.),
                (-9., 9.),
            ]);
            line(&[(2., -6.), (6., -2.)]);
        }
        Tool::Erase => {
            line(&[
                (-4., 8.),
                (-10., 2.),
                (1., -9.),
                (9., -1.),
                (0., 8.),
                (-4., 8.),
            ]);
            line(&[(-6., -2.), (2., 6.)]);
            line(&[(-4., 8.), (10., 8.)]);
        }
        Tool::Pick => {
            line(&[
                (-9., 9.),
                (-7., 3.),
                (1., -5.),
                (5., -1.),
                (-3., 7.),
                (-9., 9.),
            ]);
            line(&[(-1., -7.), (7., 1.)]);
            line(&[(2., -5.), (6., -9.), (9., -6.), (5., -2.)]);
        }
        Tool::Strand => {
            for y in [-8., 0., 8.] {
                p.circle_stroke(center + vec2(-4., y), 2.8, stroke);
            }
            line(&[(6., -8.), (6., 8.)]);
            line(&[(2., 4.), (6., 8.), (10., 4.)]);
        }
        Tool::Select => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    line(&[(x * 3., y * 9.), (x * 9., y * 9.), (x * 9., y * 3.)]);
                }
            }
        }
        Tool::Pan => {
            for (dx, dy) in [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)] {
                line(&[(0., 0.), (dx * 10., dy * 10.)]);
                line(&[
                    (6. * dx - 4. * dy, 6. * dy + 4. * dx),
                    (dx * 10., dy * 10.),
                    (6. * dx + 4. * dy, 6. * dy - 4. * dx),
                ]);
            }
        }
    }
    p.text(
        rect.center_bottom() - vec2(0., 5.),
        Align2::CENTER_BOTTOM,
        label,
        FontId::proportional(12.),
        color,
    );
    response
}

#[test]
fn late_system_theme_preserves_editor_palette() {
    let ctx = Context::default();
    ctx.run_ui(
        RawInput {
            system_theme: Some(Theme::Dark),
            ..Default::default()
        },
        |_| {},
    )
    .textures_delta
    .clear();
    setup(&ctx);
    ctx.run_ui(
        RawInput {
            system_theme: Some(Theme::Light),
            ..Default::default()
        },
        |_| {},
    )
    .textures_delta
    .clear();
    assert_eq!(ctx.global_style().visuals.selection.bg_fill, BLUSH);
}
