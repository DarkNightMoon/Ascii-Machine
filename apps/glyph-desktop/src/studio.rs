//! Studio workspace: style browser, preview canvas, property inspector and
//! timeline. All edits go through the bridge controller.

use crate::app::{new_text_layer, Drag, GlyphApp, InputTarget, LeftTab, PathKind, RightTab};
use crate::theme::{c, radius, space, text_size, Theme};
use crate::widgets::*;
use glyph_core::params::{Control, NumKind};
use glyph_core::{Category, RenderMode, Value};
use glyph_gpui_bridge::ToastLevel;
use gpui::prelude::*;
use gpui::{
    div, img, px, AnyElement, App, ClickEvent, Context, MouseButton, MouseDownEvent, ObjectFit,
    SharedString, Window,
};

const TIMELINE_H: f32 = 64.0;

impl GlyphApp {
    pub fn render_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let vw = window.viewport_size().width.to_f64() as f32;
        self.last_viewport_h = window.viewport_size().height.to_f64() as f32;
        self.last_viewport_w = vw;
        let show_left = self.ctl.left_panel;
        let show_right = self.ctl.right_panel;
        let left = if show_left {
            self.studio_left(theme, cx)
        } else {
            div().into_any_element()
        };
        let right = if show_right {
            self.studio_right(theme, vw, cx)
        } else {
            div().into_any_element()
        };
        let center = self.studio_center(theme, vw, show_left, show_right, cx);
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .child(left)
            .child(center)
            .child(right)
            .into_any_element()
    }

    fn studio_left(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.left_tab;
        let tabs = div()
            .flex()
            .flex_row()
            .gap(px(space::XXS))
            .px(px(space::SM))
            .pt(px(space::SM))
            .pb(px(space::XS))
            .border_b(px(1.0))
            .border_color(c(theme.border))
            .child(tab_button(
                "lt-styles",
                theme,
                "Styles",
                tab == LeftTab::Styles,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.left_tab = LeftTab::Styles;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "lt-recipes",
                theme,
                "Recipes",
                tab == LeftTab::Recipes,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.left_tab = LeftTab::Recipes;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "lt-ai",
                theme,
                "AI",
                tab == LeftTab::Generate,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.left_tab = LeftTab::Generate;
                    cx.notify();
                }),
            ));

        let body = match tab {
            LeftTab::Styles => self.studio_style_list(theme, cx),
            LeftTab::Recipes => self.studio_recipe_list(theme, cx),
            LeftTab::Generate => self.studio_generate_panel(theme, cx),
        };
        div()
            .id("studio-left")
            .flex()
            .flex_col()
            .w(px(LEFT_W))
            .h_full()
            .bg(c(theme.panel_bg))
            .border_r(px(1.0))
            .border_color(c(theme.border))
            .child(tabs)
            .child(body)
            .into_any_element()
    }

    fn studio_style_list(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let search_focused = self.input_focus == Some(InputTarget::Search);
        let query = self.left_query.clone();
        let search = div()
            .px(px(space::SM))
            .pt(px(space::SM))
            .child(field_display(
                "style-search",
                theme,
                &query,
                "Search 91 styles…",
                search_focused,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.input_focus = Some(InputTarget::Search);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ));

        let selected_cat = self.selected_category;
        let mut cats: Vec<AnyElement> = Vec::new();
        cats.push(self.category_chip(theme, None, selected_cat.is_none(), cx));
        for cat in Category::ALL {
            cats.push(self.category_chip(theme, Some(cat), selected_cat == Some(cat), cx));
        }
        let categories = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(space::XS))
            .px(px(space::SM))
            .py(px(space::SM))
            .children(cats);

        let q = query.to_lowercase();
        let allow_pro = self.ctl.allow_pro;
        let current = self.ctl.state.mode;
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut shown = 0usize;
        for mode in RenderMode::ALL {
            if let Some(cat) = selected_cat {
                if mode.category() != cat {
                    continue;
                }
            }
            if !q.is_empty()
                && !mode.name().to_lowercase().contains(&q)
                && !mode.id().to_lowercase().contains(&q)
            {
                continue;
            }
            shown += 1;
            let locked = !mode.is_free() && !allow_pro;
            let selected = mode.id() == current.id();
            let id_str = mode.id();
            let row_bg = if selected {
                theme.accent_soft
            } else {
                theme.panel_bg
            };
            let hover_bg = theme.hover_bg;
            let label_color = if locked {
                theme.text_faint
            } else if selected {
                theme.accent
            } else {
                theme.text
            };
            rows.push(
                div()
                    .id(SharedString::from(format!("mode-{id_str}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .h(px(30.0))
                    .px(px(space::MD))
                    .rounded(px(radius::SM))
                    .bg(c(row_bg))
                    .cursor_pointer()
                    .hover(move |s| s.bg(c(hover_bg)))
                    .child(
                        txt(mode.name(), label_color, text_size::MD)
                            .font_weight(gpui::FontWeight::MEDIUM),
                    )
                    .child(if locked {
                        chip(theme, "Pro", theme.warning).into_any_element()
                    } else if selected {
                        chip(theme, "Active", theme.accent).into_any_element()
                    } else {
                        div()
                            .text_size(px(text_size::XS))
                            .text_color(c(theme.text_faint))
                            .child(mode.category().id())
                            .into_any_element()
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let res = this.ctl.set_mode(id_str);
                        if let Err(e) = res {
                            this.ctl.error(&e);
                        } else {
                            this.selected_tile = None;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let count = txt(format!("{shown} styles"), theme.text_faint, text_size::XS);
        let list = div()
            .id("style-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .px(px(space::XS))
            .gap(px(1.0))
            .overflow_y_scroll()
            .children(rows);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(search)
            .child(categories)
            .child(div().px(px(space::MD)).pb(px(space::XS)).child(count))
            .child(list)
            .into_any_element()
    }

    fn category_chip(
        &mut self,
        theme: Theme,
        cat: Option<Category>,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label: &'static str = match cat {
            None => "All",
            Some(c) => c.id(),
        };
        let short = match label {
            "All" => "All",
            "asciiText" => "ASCII",
            "pixelBlocks" => "Pixel",
            "printPaper" => "Print",
            "blurFocus" => "Blur",
            "glitchSignal" => "Glitch",
            "lightColor" => "Light",
            "materialTexture" => "Material",
            other => other,
        };
        let hover = theme.hover_bg;
        div()
            .id(SharedString::from(format!("cat-{label}")))
            .flex()
            .items_center()
            .h(px(24.0))
            .px(px(space::SM))
            .rounded(px(radius::PILL))
            .text_size(px(text_size::SM))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(c(if selected {
                theme.accent_text
            } else {
                theme.text_muted
            }))
            .when(selected, |s| s.bg(c(theme.accent)))
            .when(!selected, |s| {
                s.bg(c(theme.panel_alt)).hover(move |s| s.bg(c(hover)))
            })
            .cursor_pointer()
            .child(short)
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.selected_category = cat;
                cx.notify();
            }))
            .into_any_element()
    }

    fn studio_recipe_list(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let library = glyph_presets::Library::new(self.ctl.store.data_dir.clone());
        let entries = library.search_user(&self.left_query);
        let mut rows: Vec<AnyElement> = Vec::new();
        if entries.is_empty() {
            rows.push(
                empty_state(
                    theme,
                    "No saved recipes",
                    "Tune a style, then save it as a reusable recipe.",
                )
                .into_any_element(),
            );
        }
        for entry in entries {
            let id = entry.id.clone();
            let name = entry.recipe.name.clone();
            let recipe = entry.recipe.clone();
            rows.push(
                div()
                    .id(SharedString::from(format!("recipe-{id}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .h(px(32.0))
                    .px(px(space::MD))
                    .rounded(px(radius::SM))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(theme.hover_bg)))
                    .child(txt(name, theme.text, text_size::MD))
                    .child(txt("Apply", theme.accent, text_size::SM))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        if let Err(e) = this.ctl.apply_recipe(&recipe) {
                            this.ctl.error(&e);
                        } else {
                            this.ctl.toast(ToastLevel::Success, "Recipe applied");
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let save_button = button(
            "recipe-save",
            theme,
            "+ Save current style",
            BtnKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.open_path_dialog(PathKind::RecipeName, "", cx);
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .gap(px(space::SM))
            .p(px(space::MD))
            .child(save_button)
            .child(
                div()
                    .id("recipe-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(2.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }

    fn studio_generate_panel(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let prompt_focused = matches!(
            self.input_focus,
            Some(InputTarget::Path(PathKind::GenDirection))
        );
        let prompt = self.input_buf.clone();
        let aspects = glyph_presets::generative::ASPECT_RATIOS;
        let current_aspect = self.gen_aspect.clone();
        let mut aspect_buttons: Vec<AnyElement> = Vec::new();
        for a in aspects {
            let picked = current_aspect == a;
            aspect_buttons.push(
                div()
                    .id(SharedString::from(format!("aspect-{a}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(24.0))
                    .px(px(space::SM))
                    .rounded(px(radius::SM))
                    .text_size(px(text_size::SM))
                    .text_color(c(if picked {
                        theme.accent_text
                    } else {
                        theme.text_muted
                    }))
                    .when(picked, |s| s.bg(c(theme.accent)))
                    .when(!picked, |s| s.bg(c(theme.panel_alt)))
                    .cursor_pointer()
                    .child(a)
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.gen_aspect = a.to_string();
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let strength = self.gen_strength;
        let groups: Vec<glyph_presets::generative::GenGroup> =
            glyph_presets::generative::GenGroup::ALL.to_vec();
        let mut preset_rows: Vec<AnyElement> = Vec::new();
        for group in groups {
            preset_rows.push(caps(theme, group.label()).into_any_element());
            let presets: Vec<String> = glyph_presets::generative::GEN_PRESETS
                .iter()
                .filter(|p| p.group == group)
                .map(|p| format!("{} — {}", p.id, p.name))
                .collect();
            for label in presets.into_iter().take(40) {
                let pid = label.split(" — ").next().unwrap_or("").to_string();
                let tip = label.clone();
                preset_rows.push(
                    div()
                        .id(SharedString::from(format!("gen-{pid}")))
                        .flex()
                        .items_center()
                        .h(px(24.0))
                        .px(px(space::SM))
                        .rounded(px(radius::SM))
                        .cursor_pointer()
                        .text_size(px(text_size::SM))
                        .text_color(c(theme.text_muted))
                        .hover(|s| s.bg(c(theme.hover_bg)).text_color(c(theme.text)))
                        .child(tip)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.selected_gen_preset = pid.clone();
                            this.ctl
                                .toast(ToastLevel::Info, format!("Preset {pid} selected"));
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .gap(px(space::SM))
            .p(px(space::MD))
            .child(caps(theme, "PROMPT / DIRECTION"))
            .child(field_display(
                "gen-prompt",
                theme,
                &prompt,
                "e.g. risograph poster of a lighthouse",
                prompt_focused,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.input_focus = Some(InputTarget::Path(PathKind::GenDirection));
                    this.input_buf.clear();
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ))
            .child(caps(theme, "ASPECT RATIO"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(space::XS))
                    .children(aspect_buttons),
            )
            .child(caps(
                theme,
                format!("STYLE STRENGTH {:.0}%", strength * 100.0),
            ))
            .child(
                div()
                    .id("gen-strength")
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .child(slider_visual(theme, strength, false))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                            let x = ev.position.x.to_f64() as f32;
                            let t = ((x
                                - (LEFT_W - RIGHT_W + SLIDER_PAD + SLIDER_LABEL_W + SLIDER_GAP))
                                / SLIDER_TRACK_W)
                                .clamp(0.0, 1.0);
                            this.gen_strength = t;
                            cx.notify();
                        }),
                    ),
            )
            .child(button(
                "gen-run",
                theme,
                "Generate with AI",
                BtnKind::Primary,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.ctl_generate(cx);
                }),
            ))
            .child(caps(theme, "171 PRESET DIRECTIONS"))
            .child(
                div()
                    .id("gen-presets")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(1.0))
                    .overflow_y_scroll()
                    .children(preset_rows),
            )
            .into_any_element()
    }

    fn studio_center(
        &mut self,
        theme: Theme,
        vw: f32,
        show_left: bool,
        show_right: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let left_w = if show_left { LEFT_W } else { 0.0 };
        let right_w = if show_right { RIGHT_W } else { 0.0 };
        let canvas_w = (vw - left_w - right_w).max(1.0);
        let vh = self.last_viewport_h;
        let canvas_h = (vh - TITLEBAR_H - STATUSBAR_H - TIMELINE_H).max(1.0);
        let image = self.studio_cache.source(self.ctl.preview.as_deref());
        let source = self.ctl.source.clone();
        let (bw, bh) = self
            .ctl
            .preview
            .as_ref()
            .map(|b| (b.width as f32, b.height as f32))
            .unwrap_or((0.0, 0.0));
        let zoom = self.ctl.zoom;
        let (pan_x, pan_y) = self.ctl.pan;

        let canvas: AnyElement = if self.ctl.compare_on && source.is_some() {
            let split = (canvas_w * self.ctl.compare).clamp(0.0, canvas_w);
            let mut original_el: AnyElement = div().into_any_element();
            if let Some(b) = source.as_ref() {
                if let Some(rs) = self.compare_cache.source(Some(b)) {
                    let (ow, oh) = fit_dims(
                        b.width as f32,
                        b.height as f32,
                        split - 24.0,
                        canvas_h - 24.0,
                        zoom,
                    );
                    original_el = div()
                        .absolute()
                        .left(px(12.0))
                        .top(px(((canvas_h - oh) / 2.0).max(0.0)))
                        .w(px(ow))
                        .h(px(oh))
                        .child(img(rs).w_full().h_full().object_fit(ObjectFit::Contain))
                        .into_any_element();
                }
            }
            let (pw, ph) = fit_dims(
                bw,
                bh,
                (canvas_w - split - 24.0).max(1.0),
                canvas_h - 24.0,
                zoom,
            );
            let preview_el: AnyElement = if let Some(src) = image {
                div()
                    .absolute()
                    .left(px(split + 12.0))
                    .top(px(((canvas_h - ph) / 2.0).max(0.0)))
                    .w(px(pw))
                    .h(px(ph))
                    .child(img(src).w_full().h_full().object_fit(ObjectFit::Contain))
                    .into_any_element()
            } else {
                div().into_any_element()
            };
            div()
                .id("studio-canvas-compare")
                .relative()
                .flex_1()
                .min_h(px(0.))
                .h_full()
                .bg(c(theme.canvas_bg))
                .overflow_hidden()
                .child(original_el)
                .child(preview_el)
                .child(
                    div()
                        .id("compare-handle")
                        .absolute()
                        .left(px(split - 8.0))
                        .top(px(0.0))
                        .w(px(16.0))
                        .h(px(canvas_h))
                        .cursor_ew_resize()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev: &MouseDownEvent, _w, cx| {
                                this.drag = Some(Drag::CompareSplit);
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(7.0))
                                .top(px(0.0))
                                .w(px(2.0))
                                .h(px(canvas_h))
                                .bg(c(theme.accent)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(space::MD))
                        .top(px(space::MD))
                        .child(chip(theme, "ORIGINAL", theme.text_muted)),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(space::MD))
                        .top(px(space::MD))
                        .child(chip(theme, "PROCESSED", theme.accent)),
                )
                .into_any_element()
        } else if let Some(src) = image {
            let (dw, dh) = fit_dims(bw, bh, canvas_w - 48.0, canvas_h - 48.0, zoom);
            let x = (canvas_w - dw) / 2.0 + pan_x;
            let y = (canvas_h - dh) / 2.0 + pan_y;
            div()
                .id("studio-canvas")
                .relative()
                .flex_1()
                .min_h(px(0.))
                .h_full()
                .bg(c(theme.canvas_bg))
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        let (px0, py0) = this.ctl.pan;
                        this.drag = Some(Drag::StudioPan {
                            start_x: ev.position.x.to_f64() as f32,
                            start_y: ev.position.y.to_f64() as f32,
                            pan_x: px0,
                            pan_y: py0,
                        });
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(dw))
                        .h(px(dh))
                        .rounded(px(radius::SM))
                        .shadow_2xl()
                        .overflow_hidden()
                        .child(img(src).w_full().h_full().object_fit(ObjectFit::Contain)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(space::MD))
                        .top(px(space::MD))
                        .child(chip(
                            theme,
                            format!("{} × {}  ·  {:.0}%", bw as u32, bh as u32, zoom * 100.0),
                            theme.text_muted,
                        )),
                )
                .into_any_element()
        } else {
            div()
                .id("studio-canvas-empty")
                .relative()
                .flex_1()
                .min_h(px(0.))
                .h_full()
                .bg(c(theme.canvas_bg))
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(space::LG))
                .child(bold(
                    "Drop an image here, or open one",
                    theme.text,
                    text_size::XL,
                ))
                .child(txt(
                    "PNG, JPEG, WebP, BMP or TIFF. Your original never leaves this computer.",
                    theme.text_muted,
                    text_size::MD,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(space::SM))
                        .child(button(
                            "empty-open",
                            theme,
                            "Open image…",
                            BtnKind::Primary,
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.pick_file(PathKind::OpenImage, cx);
                            }),
                        ))
                        .child(button(
                            "empty-video",
                            theme,
                            "Open video…",
                            BtnKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.pick_file(PathKind::OpenVideo, cx);
                            }),
                        ))
                        .child(button(
                            "empty-path",
                            theme,
                            "Enter a path",
                            BtnKind::Ghost,
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                let initial = this.ctl.preferences.last_import_dir.clone();
                                this.open_path_dialog(PathKind::OpenImage, &initial, cx);
                            }),
                        )),
                )
                .into_any_element()
        };

        let timeline = self.studio_timeline(theme, left_w + 2.0, canvas_w, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .overflow_hidden()
            .child(canvas)
            .child(timeline)
            .into_any_element()
    }

    fn studio_timeline(
        &mut self,
        theme: Theme,
        track_x: f32,
        canvas_w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pb = self.ctl.playback.clone();
        let duration = pb.duration_s.max(0.01);
        let fraction = (pb.time as f32 / duration).clamp(0.0, 1.0);
        let track_w = (canvas_w - 180.0).max(60.0);
        let x0 = track_x + 150.0;
        let fill_w = (track_w * fraction).max(2.0);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(space::SM))
            .w_full()
            .h(px(TIMELINE_H))
            .px(px(space::MD))
            .bg(c(theme.panel_bg))
            .border_t(px(1.0))
            .border_color(c(theme.border))
            .child(icon_button(
                "tl-prev",
                theme,
                "◀",
                false,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let _ = this.ctl.step_frame(-1);
                    cx.notify();
                }),
            ))
            .child(icon_button(
                "tl-play",
                theme,
                if pb.playing { "❚❚" } else { "▶" },
                pb.playing,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.ctl.toggle_playback();
                    cx.notify();
                }),
            ))
            .child(icon_button(
                "tl-next",
                theme,
                "▶|",
                false,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let _ = this.ctl.step_frame(1);
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(88.0))
                    .pb(px(space::XS))
                    .child(bold(format!("{:.2}s", pb.time), theme.text, text_size::SM))
                    .child(txt(
                        format!("of {:.1}s · {}fps", pb.duration_s, pb.fps),
                        theme.text_faint,
                        text_size::XS,
                    )),
            )
            .child(div().w(px(1.0)).h(px(28.0)).bg(c(theme.border)))
            .child(
                div()
                    .id("studio-timeline")
                    .relative()
                    .flex_1()
                    .h(px(34.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                            let x = ev.position.x.to_f64() as f32;
                            let t = ((x - x0) / track_w).clamp(0.0, 1.0) * duration;
                            let _ = this.ctl.set_playhead_live(t);
                            this.drag = Some(Drag::StudioScrub {
                                track_x: x0,
                                width: track_w,
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(track_w))
                            .h(px(8.0))
                            .rounded(px(radius::PILL))
                            .bg(c(theme.input_bg))
                            .border_1()
                            .border_color(c(theme.border))
                            .child(
                                div()
                                    .w(px(fill_w.min(track_w)))
                                    .h(px(6.0))
                                    .rounded(px(radius::PILL))
                                    .bg(c(theme.accent)),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(150.0 + track_w * fraction - 5.0))
                            .top(px(4.0))
                            .w(px(10.0))
                            .h(px(26.0))
                            .rounded(px(radius::SM))
                            .bg(c(theme.text))
                            .border_1()
                            .border_color(c(theme.panel_bg)),
                    ),
            )
            .child(keycap(theme, format!("frame {}", pb.frame)))
            .into_any_element()
    }

    fn studio_right(&mut self, theme: Theme, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.right_tab;
        let tabs = div()
            .flex()
            .flex_row()
            .gap(px(space::XXS))
            .px(px(space::SM))
            .pt(px(space::SM))
            .pb(px(space::XS))
            .border_b(px(1.0))
            .border_color(c(theme.border))
            .child(tab_button(
                "rt-style",
                theme,
                "Style",
                tab == RightTab::Style,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.right_tab = RightTab::Style;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "rt-fx",
                theme,
                "Effects",
                tab == RightTab::Effects,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.right_tab = RightTab::Effects;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "rt-grade",
                theme,
                "Grade",
                tab == RightTab::Grade,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.right_tab = RightTab::Grade;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "rt-text",
                theme,
                "Text",
                tab == RightTab::Text,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.right_tab = RightTab::Text;
                    cx.notify();
                }),
            ))
            .child(tab_button(
                "rt-crop",
                theme,
                "Crop",
                tab == RightTab::Crop,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.right_tab = RightTab::Crop;
                    cx.notify();
                }),
            ));
        let body = match tab {
            RightTab::Style => self.studio_style_controls(theme, vw, cx),
            RightTab::Effects => self.studio_effects(theme, cx),
            RightTab::Grade => self.studio_grade(theme, vw, cx),
            RightTab::Crop => self.studio_crop(theme, vw, cx),
            RightTab::Text => self.studio_text(theme, vw, cx),
        };
        div()
            .id("studio-right")
            .flex()
            .flex_col()
            .w(px(RIGHT_W))
            .h_full()
            .bg(c(theme.panel_bg))
            .border_l(px(1.0))
            .border_color(c(theme.border))
            .child(tabs)
            .child(body)
            .into_any_element()
    }

    fn studio_style_controls(
        &mut self,
        theme: Theme,
        vw: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.ctl.state.mode;
        let controls = self.ctl.state.controls_for_mode();
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(bold(mode.name(), theme.text, text_size::LG))
                        .child(txt(mode.category().id(), theme.text_faint, text_size::XS)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(space::XS))
                        .child(button(
                            "style-reset",
                            theme,
                            "Reset",
                            BtnKind::Ghost,
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                let res = this.ctl.reset_mode_params_live();
                                if let Err(e) = res {
                                    this.ctl.error(&e);
                                }
                                cx.notify();
                            }),
                        ))
                        .child(button(
                            "style-seed",
                            theme,
                            "Shuffle",
                            BtnKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.ctl.randomize_seed();
                                cx.notify();
                            }),
                        )),
                )
                .into_any_element(),
        );
        let tiles: Vec<&'static glyph_core::Tile> = glyph_core::tiles::tiles_for_mode(mode);
        if !tiles.is_empty() {
            let mut chips: Vec<AnyElement> = Vec::new();
            for tile in tiles.into_iter().take(12) {
                let id = tile.id;
                let selected = self.selected_tile.as_deref() == Some(id);
                chips.push(
                    div()
                        .id(SharedString::from(format!("tile-{id}")))
                        .flex()
                        .items_center()
                        .h(px(24.0))
                        .px(px(space::SM))
                        .rounded(px(radius::PILL))
                        .text_size(px(text_size::SM))
                        .text_color(c(if selected {
                            theme.accent_text
                        } else {
                            theme.text
                        }))
                        .bg(c(if selected {
                            theme.accent
                        } else {
                            theme.panel_alt
                        }))
                        .cursor_pointer()
                        .child(tile.name)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            let res = this.ctl.apply_tile(id);
                            if let Err(e) = res {
                                this.ctl.error(&e);
                            } else {
                                this.selected_tile = Some(id.to_string());
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child(caps(theme, "STYLE PRESETS"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(space::XS))
                            .children(chips),
                    )
                    .into_any_element(),
            );
        }
        rows.push(divider(theme).into_any_element());
        for (spec, value) in controls {
            let key = spec.key.to_string();
            let label = spec.label;
            match spec.control {
                Control::Slider {
                    kind,
                    min,
                    max,
                    step: _,
                    unit,
                } => {
                    let v = value
                        .to_f32()
                        .unwrap_or_else(|| spec.default.to_f32().unwrap_or(min));
                    let frac = ((v - min) / (max - min)).clamp(0.0, 1.0);
                    let text_val = if kind == NumKind::Int {
                        format!("{:.0}{}", v, unit)
                    } else {
                        format!("{:.2}{}", v, unit)
                    };
                    let k = key.clone();
                    rows.push(self.slider_row(
                        theme,
                        format!("param-{key}"),
                        label,
                        &text_val,
                        frac,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            let vw = window.viewport_size().width.to_f64() as f32;
                            let x = ev.position.x.to_f64() as f32;
                            let t = this.slider_fraction(vw, x);
                            let val = min + (max - min) * t;
                            let val = if kind == NumKind::Int {
                                (val.round() as i32) as f64
                            } else {
                                val as f64
                            };
                            this.ctl.checkpoint_ui("Adjust parameter");
                            let _ = this.ctl.set_param_live(&k, Value::Num(val));
                            this.drag = Some(Drag::Param {
                                key: k.clone(),
                                min,
                                max,
                            });
                            cx.notify();
                        }),
                    ));
                }
                Control::Toggle => {
                    let on = value.as_bool().unwrap_or(false);
                    let k = key.clone();
                    rows.push(
                        div()
                            .w_full()
                            .h(px(26.0))
                            .child(checkbox(
                                format!("toggle-{key}"),
                                theme,
                                on,
                                label,
                                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.ctl.checkpoint_ui("Toggle parameter");
                                    let _ = this.ctl.set_param_live(&k, Value::Bool(!on));
                                    cx.notify();
                                }),
                            ))
                            .into_any_element(),
                    );
                }
                Control::Select(options) => {
                    let current = value
                        .as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| spec.default.as_str().unwrap_or("").to_string());
                    let mut opts: Vec<AnyElement> = Vec::new();
                    for opt in options {
                        let picked = current == *opt;
                        let k = key.clone();
                        let o = opt.to_string();
                        opts.push(
                            div()
                                .id(SharedString::from(format!("opt-{key}-{opt}")))
                                .flex()
                                .items_center()
                                .h(px(22.0))
                                .px(px(space::XS + 2.0))
                                .rounded(px(radius::SM))
                                .text_size(px(text_size::XS))
                                .text_color(c(if picked {
                                    theme.accent_text
                                } else {
                                    theme.text_muted
                                }))
                                .bg(c(if picked {
                                    theme.accent
                                } else {
                                    theme.panel_alt
                                }))
                                .cursor_pointer()
                                .child(*opt)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.ctl.checkpoint_ui("Change parameter");
                                    let _ = this.ctl.set_param_live(&k, Value::Str(o.clone()));
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                    }
                    rows.push(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::XS))
                            .child(txt(label, theme.text_muted, text_size::SM))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(space::XS))
                                    .children(opts),
                            )
                            .into_any_element(),
                    );
                }
                Control::Color => {
                    let rgb = value.as_color().unwrap_or([255, 255, 255, 255]);
                    let label_c = label;
                    let cval = Value::Color(rgb);
                    let v2 = Value::Color([255 - rgb[0], 255 - rgb[1], 255 - rgb[2], 255]);
                    rows.push(
                        div()
                            .id(SharedString::from(format!("color-{key}")))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .h(px(26.0))
                            .cursor_pointer()
                            .child(txt(label_c, theme.text_muted, text_size::SM))
                            .child(
                                div()
                                    .w(px(44.0))
                                    .h(px(18.0))
                                    .rounded(px(radius::SM))
                                    .border_1()
                                    .border_color(c(theme.border_strong))
                                    .bg(gpui::rgba(
                                        (rgb[0] as u32) << 24
                                            | (rgb[1] as u32) << 16
                                            | (rgb[2] as u32) << 8
                                            | 0xff,
                                    )),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.ctl.checkpoint_ui("Change colour");
                                let _ = this.ctl.set_param_live(
                                    &key,
                                    if rgb == [255, 255, 255, 255] {
                                        v2.clone()
                                    } else {
                                        cval.clone()
                                    },
                                );
                                cx.notify();
                            }))
                            .into_any_element(),
                    );
                }
                Control::Text => {
                    let current = value.as_str().unwrap_or("").to_string();
                    let focused = matches!(
                        &self.input_focus,
                        Some(InputTarget::Path(PathKind::TextContent))
                    );
                    let key2 = key.clone();
                    rows.push(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::XS))
                            .child(txt(label, theme.text_muted, text_size::SM))
                            .child(field_display(
                                format!("text-{key}"),
                                theme,
                                &current,
                                "type…",
                                focused,
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.input_focus =
                                        Some(InputTarget::Path(PathKind::TextContent));
                                    this.input_buf = this
                                        .ctl
                                        .state
                                        .get(&key2)
                                        .and_then(|v| v.as_str().map(|s| s.to_string()))
                                        .unwrap_or_default();
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            ))
                            .into_any_element(),
                    );
                }
                Control::Point => {
                    rows.push(
                        txt(
                            format!("{label}: {}", value.to_f32().unwrap_or(0.0)),
                            theme.text_muted,
                            text_size::SM,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        let _ = vw;
        div()
            .id("style-controls")
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .p(px(space::MD))
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    fn slider_row(
        &self,
        theme: Theme,
        id: String,
        label: &str,
        value_text: &str,
        fraction: f32,
        on_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let active =
            matches!(&self.drag, Some(Drag::Param { key, .. }) if id.ends_with(key.as_str()));
        div()
            .id(SharedString::from(id))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SLIDER_GAP))
            .w_full()
            .h(px(24.0))
            .cursor_ew_resize()
            .child(div().w(px(SLIDER_LABEL_W)).overflow_hidden().child(txt(
                label.to_string(),
                theme.text_muted,
                text_size::SM,
            )))
            .child(
                div()
                    .w(px(SLIDER_TRACK_W))
                    .child(slider_visual(theme, fraction, active)),
            )
            .child(div().w(px(SLIDER_VALUE_W)).flex().justify_end().child(txt(
                value_text.to_string(),
                theme.text,
                text_size::XS,
            )))
            .on_mouse_down(MouseButton::Left, on_down)
            .into_any_element()
    }

    fn studio_effects(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let specs: Vec<&'static glyph_effects::EffectSpec> =
            glyph_effects::effect_specs().iter().collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(caps(theme, "POST EFFECTS · FIXED PIPELINE ORDER").into_any_element());
        for spec in specs {
            let key = spec.key.to_string();
            let entry = match self.ctl.post.entries.get(spec.key) {
                Some(glyph_effects::FxEntry::On(map)) => Some(map),
                _ => None,
            };
            let enabled = entry.is_some();
            let locked = spec.pro && !self.ctl.allow_pro;
            let expanded = self.selected_effect.as_deref() == Some(spec.key);
            let label_color = if locked { theme.text_faint } else { theme.text };
            let mut block: Vec<AnyElement> = Vec::new();
            block.push(
                div()
                    .id(SharedString::from(format!("fx-{key}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .h(px(26.0))
                    .px(px(space::XS))
                    .rounded(px(radius::SM))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(theme.hover_bg)))
                    .child(checkbox(
                        format!("fx-on-{key}"),
                        theme,
                        enabled,
                        "",
                        cx.listener({
                            let key_t = key.clone();
                            move |this, _: &ClickEvent, _w, cx| {
                                match this.ctl.toggle_post_effect(&key_t) {
                                    Ok(_) => {
                                        if this.selected_effect.as_deref() != Some(key_t.as_str()) {
                                            this.selected_effect = None;
                                        }
                                    }
                                    Err(e) => this.ctl.error(&e),
                                }
                                cx.notify();
                            }
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(space::XS))
                            .flex_1()
                            .child(txt(spec.label, label_color, text_size::MD))
                            .when(spec.pro, |s| s.child(chip(theme, "Pro", theme.warning))),
                    )
                    .child(txt(
                        if expanded { "−" } else { "+" },
                        theme.text_faint,
                        text_size::MD,
                    ))
                    .on_click(cx.listener({
                        let key_sel = key.clone();
                        move |this, _: &ClickEvent, _w, cx| {
                            this.selected_effect =
                                if this.selected_effect.as_deref() == Some(key_sel.as_str()) {
                                    None
                                } else {
                                    Some(key_sel.clone())
                                };
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
            if expanded && !locked {
                for p in &spec.params {
                    let pname = p.key.to_string();
                    let target = crate::app::Drag::PostParam {
                        effect: spec.key.to_string(),
                        param: pname.clone(),
                        min: 0.0,
                        max: 100.0,
                    };
                    let _ = target;
                    if let Control::Slider { min, max, .. } = &p.control {
                        let cur = entry
                            .and_then(|m| m.get(p.key))
                            .and_then(|v| v.to_f32())
                            .unwrap_or_else(|| p.default.to_f32().unwrap_or(*min));
                        let frac = ((cur - min) / (max - min)).clamp(0.0, 1.0);
                        let eff_key = spec.key.to_string();
                        let pkey = pname.clone();
                        let (lo, hi) = (*min, *max);
                        block.push(self.slider_row(
                            theme,
                            format!("fx-param-{key}-{pname}"),
                            p.label,
                            &format!("{cur:.1}"),
                            frac,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                let vw = window.viewport_size().width.to_f64() as f32;
                                let x = ev.position.x.to_f64() as f32;
                                let t = this.slider_fraction(vw, x);
                                let val = lo + (hi - lo) * t;
                                this.ctl.checkpoint_ui("Adjust effect");
                                let _ = this.ctl.set_post_param_live(
                                    &eff_key,
                                    &pkey,
                                    Value::Num(val as f64),
                                );
                                this.drag = Some(Drag::PostParam {
                                    effect: eff_key.clone(),
                                    param: pkey.clone(),
                                    min: lo,
                                    max: hi,
                                });
                                cx.notify();
                            }),
                        ));
                    }
                }
            }
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XXS))
                    .child(div().flex().flex_col().children(block))
                    .child(divider(theme))
                    .into_any_element(),
            );
        }
        div()
            .id("effects-list")
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .p(px(space::MD))
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    fn studio_grade(&mut self, theme: Theme, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let g = self.ctl.grade.clone();
        let levels = g.levels.clone().unwrap_or_default();
        let rows: Vec<AnyElement> = vec![
            self.grade_slider(
                theme,
                cx,
                0,
                "Saturation",
                g.saturation,
                0.0,
                200.0,
                &format!("{:.0}%", g.saturation),
            ),
            self.grade_slider(
                theme,
                cx,
                1,
                "Hue shift",
                g.hue,
                -180.0,
                180.0,
                &format!("{:.0}°", g.hue),
            ),
            self.grade_slider(
                theme,
                cx,
                2,
                "Overlay opacity",
                g.overlay_opacity,
                0.0,
                100.0,
                &format!("{:.0}%", g.overlay_opacity),
            ),
            divider(theme).into_any_element(),
            caps(theme, "LEVELS").into_any_element(),
            self.grade_slider(
                theme,
                cx,
                3,
                "Input black",
                levels.in_black,
                0.0,
                254.0,
                &format!("{:.0}", levels.in_black),
            ),
            self.grade_slider(
                theme,
                cx,
                4,
                "Input white",
                levels.in_white,
                2.0,
                255.0,
                &format!("{:.0}", levels.in_white),
            ),
            self.grade_slider(
                theme,
                cx,
                5,
                "Gamma",
                levels.gamma,
                0.05,
                4.0,
                &format!("{:.2}", levels.gamma),
            ),
        ];
        let _ = vw;
        div()
            .id("grade-controls")
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .p(px(space::MD))
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn grade_slider(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        field: u8,
        label: &str,
        value: f32,
        min: f32,
        max: f32,
        text: &str,
    ) -> AnyElement {
        let frac = ((value - min) / (max - min)).clamp(0.0, 1.0);
        let active = matches!(self.drag, Some(Drag::Grade { field: f, .. }) if f == field);
        div()
            .id(SharedString::from(format!("grade-{field}")))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SLIDER_GAP))
            .w_full()
            .h(px(24.0))
            .cursor_ew_resize()
            .child(div().w(px(SLIDER_LABEL_W)).overflow_hidden().child(txt(
                label.to_string(),
                theme.text_muted,
                text_size::SM,
            )))
            .child(
                div()
                    .w(px(SLIDER_TRACK_W))
                    .child(slider_visual(theme, frac, active)),
            )
            .child(div().w(px(SLIDER_VALUE_W)).flex().justify_end().child(txt(
                text.to_string(),
                theme.text,
                text_size::XS,
            )))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    let vw = window.viewport_size().width.to_f64() as f32;
                    let x = ev.position.x.to_f64() as f32;
                    let t = ((x - slider_track_x(vw)) / SLIDER_TRACK_W).clamp(0.0, 1.0);
                    let val = min + (max - min) * t;
                    this.drag = Some(Drag::Grade { field, min, max });
                    this.apply_grade_field(field, val, cx);
                }),
            )
            .into_any_element()
    }

    pub(crate) fn apply_crop_field(&mut self, field: u8, value: f32, cx: &mut Context<Self>) {
        let mut crop = self.ctl.doc.crop;
        match field {
            0 => {
                crop.w = crop.w.min(1.0 - value);
                crop.x = value;
            }
            1 => {
                crop.h = crop.h.min(1.0 - value);
                crop.y = value;
            }
            2 => crop.w = value.clamp(0.05, 1.0 - crop.x),
            3 => crop.h = value.clamp(0.05, 1.0 - crop.y),
            _ => {}
        }
        if let Err(e) = self.ctl.set_crop(crop) {
            self.ctl.error(&e);
        }
        cx.notify();
    }

    fn crop_slider(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        field: u8,
        label: &str,
        value: f32,
    ) -> AnyElement {
        let frac = value.clamp(0.0, 1.0);
        let active = matches!(self.drag, Some(Drag::Crop { field: f }) if f == field);
        div()
            .id(SharedString::from(format!("crop-{field}")))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SLIDER_GAP))
            .w_full()
            .h(px(24.0))
            .cursor_ew_resize()
            .child(div().w(px(SLIDER_LABEL_W)).overflow_hidden().child(txt(
                label.to_string(),
                theme.text_muted,
                text_size::SM,
            )))
            .child(
                div()
                    .w(px(SLIDER_TRACK_W))
                    .child(slider_visual(theme, frac, active)),
            )
            .child(div().w(px(SLIDER_VALUE_W)).flex().justify_end().child(txt(
                format!("{:.0}%", value * 100.0),
                theme.text,
                text_size::XS,
            )))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    let vw = window.viewport_size().width.to_f64() as f32;
                    let x = ev.position.x.to_f64() as f32;
                    let t = ((x - slider_track_x(vw)) / SLIDER_TRACK_W).clamp(0.0, 1.0);
                    this.drag = Some(Drag::Crop { field });
                    this.apply_crop_field(field, t, cx);
                }),
            )
            .into_any_element()
    }

    fn studio_crop(&mut self, theme: Theme, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let crop = self.ctl.doc.crop;
        let mut rows: Vec<AnyElement> =
            vec![caps(theme, "CROP · ROTATE · FLIP").into_any_element()];
        rows.push(self.crop_slider(theme, cx, 0, "Left", crop.x));
        rows.push(self.crop_slider(theme, cx, 1, "Top", crop.y));
        rows.push(self.crop_slider(theme, cx, 2, "Width", crop.w));
        rows.push(self.crop_slider(theme, cx, 3, "Height", crop.h));

        rows.push(caps(theme, "ROTATION").into_any_element());
        let mut rotate_row: Vec<AnyElement> = Vec::new();
        for deg in [0, 90, 180, 270] {
            rotate_row.push(
                button(
                    format!("crop-rot-{deg}"),
                    theme,
                    if deg == 0 {
                        "0°".to_string()
                    } else {
                        format!("{deg}°")
                    },
                    if crop.rotation == deg {
                        BtnKind::Primary
                    } else {
                        BtnKind::Ghost
                    },
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let mut next = this.ctl.doc.crop;
                        next.rotation = deg;
                        if let Err(e) = this.ctl.set_crop(next) {
                            this.ctl.error(&e);
                        }
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
        }
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(space::XS))
                .w_full()
                .children(rotate_row)
                .into_any_element(),
        );
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(space::XS))
                .w_full()
                .child(
                    button(
                        "crop-rot-cw",
                        theme,
                        "Rotate 90° CW",
                        BtnKind::Ghost,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            let mut next = this.ctl.doc.crop;
                            next.rotation = (next.rotation + 90).rem_euclid(360);
                            if let Err(e) = this.ctl.set_crop(next) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                )
                .child(
                    button(
                        "crop-rot-ccw",
                        theme,
                        "Rotate 90° CCW",
                        BtnKind::Ghost,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            let mut next = this.ctl.doc.crop;
                            next.rotation = (next.rotation + 270).rem_euclid(360);
                            if let Err(e) = this.ctl.set_crop(next) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                )
                .into_any_element(),
        );

        rows.push(caps(theme, "FLIP").into_any_element());
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(space::XS))
                .w_full()
                .child(
                    button(
                        "crop-flip-h",
                        theme,
                        if crop.flip_h {
                            "Flip H · on"
                        } else {
                            "Flip H"
                        },
                        if crop.flip_h {
                            BtnKind::Primary
                        } else {
                            BtnKind::Ghost
                        },
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            let mut next = this.ctl.doc.crop;
                            next.flip_h = !next.flip_h;
                            if let Err(e) = this.ctl.set_crop(next) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                )
                .child(
                    button(
                        "crop-flip-v",
                        theme,
                        if crop.flip_v {
                            "Flip V · on"
                        } else {
                            "Flip V"
                        },
                        if crop.flip_v {
                            BtnKind::Primary
                        } else {
                            BtnKind::Ghost
                        },
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            let mut next = this.ctl.doc.crop;
                            next.flip_v = !next.flip_v;
                            if let Err(e) = this.ctl.set_crop(next) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                )
                .into_any_element(),
        );

        rows.push(
            div()
                .pt(px(space::SM))
                .child(
                    button(
                        "crop-reset",
                        theme,
                        "Reset crop",
                        BtnKind::Ghost,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            if let Err(e) = this.ctl.set_crop(glyph_project::Crop::default()) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                )
                .into_any_element(),
        );
        let _ = vw;

        div()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .p(px(space::MD))
            .children(rows)
            .into_any_element()
    }

    fn studio_text(&mut self, theme: Theme, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let has_text = self.ctl.text.is_some();
        let layer = self.ctl.text.clone().unwrap_or_else(new_text_layer);
        let mut rows: Vec<AnyElement> = Vec::new();
        if !has_text {
            rows.push(bold("Text layer", theme.text, text_size::LG).into_any_element());
            rows.push(
                txt(
                    "Add a title or caption rendered over the styled output.",
                    theme.text_muted,
                    text_size::SM,
                )
                .into_any_element(),
            );
            rows.push(
                button(
                    "text-add",
                    theme,
                    "+ Add text layer",
                    BtnKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                        let layer = new_text_layer();
                        let res = this.ctl.set_text_live(Some(layer));
                        if let Err(e) = res {
                            this.ctl.error(&e);
                        }
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
        } else {
            let focused = matches!(
                self.input_focus,
                Some(InputTarget::Path(PathKind::TextContent))
            );
            rows.push(caps(theme, "CONTENT").into_any_element());
            rows.push(
                field_display(
                    "text-content",
                    theme,
                    &layer.text,
                    "Type text…",
                    focused,
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.input_focus = Some(InputTarget::Path(PathKind::TextContent));
                        this.input_buf = this
                            .ctl
                            .text
                            .as_ref()
                            .map(|t| t.text.clone())
                            .unwrap_or_default();
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
            let frac = ((layer.size - 8.0) / (200.0 - 8.0)).clamp(0.0, 1.0);
            rows.push(self.slider_row(
                theme,
                "text-size".to_string(),
                "Size",
                &format!("{:.0}px", layer.size),
                frac,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    let vw = window.viewport_size().width.to_f64() as f32;
                    let x = ev.position.x.to_f64() as f32;
                    let t = this.slider_fraction(vw, x);
                    let val = 8.0 + (200.0 - 8.0) * t;
                    this.ctl.checkpoint_ui("Adjust text");
                    this.apply_text_size(val, cx);
                    this.drag = Some(Drag::TextSize {
                        min: 8.0,
                        max: 200.0,
                    });
                }),
            ));
            let bold_on = layer.bold;
            rows.push(
                checkbox(
                    "text-bold",
                    theme,
                    bold_on,
                    "Bold",
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let mut l = this.ctl.text.clone().unwrap_or_else(new_text_layer);
                        l.bold = !bold_on;
                        this.ctl.checkpoint_ui("Toggle text bold");
                        let res = this.ctl.set_text_live(Some(l));
                        if let Err(e) = res {
                            this.ctl.error(&e);
                        }
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
            let shadow_on = layer.shadow;
            rows.push(
                checkbox(
                    "text-shadow",
                    theme,
                    shadow_on,
                    "Drop shadow",
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let mut l = this.ctl.text.clone().unwrap_or_else(new_text_layer);
                        l.shadow = !shadow_on;
                        this.ctl.checkpoint_ui("Toggle text shadow");
                        let res = this.ctl.set_text_live(Some(l));
                        if let Err(e) = res {
                            this.ctl.error(&e);
                        }
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
            for (label, align) in [("Left", "left"), ("Center", "center"), ("Right", "right")] {
                let picked = layer.align == align;
                rows.push(
                    div()
                        .id(SharedString::from(format!("text-align-{align}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_1()
                        .h(px(24.0))
                        .rounded(px(radius::SM))
                        .text_size(px(text_size::SM))
                        .text_color(c(if picked {
                            theme.accent_text
                        } else {
                            theme.text_muted
                        }))
                        .bg(c(if picked {
                            theme.accent
                        } else {
                            theme.panel_alt
                        }))
                        .cursor_pointer()
                        .child(label)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            let mut l = this.ctl.text.clone().unwrap_or_else(new_text_layer);
                            l.align = align.to_string();
                            this.ctl.checkpoint_ui("Align text");
                            let res = this.ctl.set_text_live(Some(l));
                            if let Err(e) = res {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
            rows.push(
                button(
                    "text-remove",
                    theme,
                    "Remove text layer",
                    BtnKind::Danger,
                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.ctl.checkpoint_ui("Remove text");
                        let res = this.ctl.set_text_live(None);
                        if let Err(e) = res {
                            this.ctl.error(&e);
                        }
                        cx.notify();
                    }),
                )
                .into_any_element(),
            );
        }
        let _ = vw;
        div()
            .id("text-controls")
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .p(px(space::MD))
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }
}

pub fn fit_dims(bw: f32, bh: f32, avail_w: f32, avail_h: f32, zoom: f32) -> (f32, f32) {
    if bw <= 0.0 || bh <= 0.0 {
        return (1.0, 1.0);
    }
    let scale = (avail_w.max(1.0) / bw).min(avail_h.max(1.0) / bh) * zoom;
    ((bw * scale).max(1.0), (bh * scale).max(1.0))
}
