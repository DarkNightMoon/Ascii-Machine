//! Flow workspace: node catalogue on the left, pan/zoom graph canvas with
//! node cards and orthogonal wires, node inspector on the right and a
//! floating evaluation preview.

use crate::app::{Drag, GlyphApp, InputTarget, Overlay, PathKind};
use crate::theme::{c, radius, space, text_size, Theme};
use crate::widgets::*;
use glyph_core::Value as GValue;
use glyph_flow::catalog::{self, ParamKind};
use gpui::prelude::*;
use gpui::{
    div, img, px, AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, ObjectFit,
    SharedString, Window,
};
use serde_json::Value as Json;
use std::collections::BTreeMap;

const TOOLBAR_H: f32 = 40.0;
const NODE_W: f32 = 200.0;
const NODE_HEADER: f32 = 30.0;
const SOCKET_ROW: f32 = 20.0;
const PAD: f32 = 24.0;

fn json_text(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Number(n) => n.to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Null => String::new(),
        other => other.to_string(),
    }
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

impl GlyphApp {
    pub fn render_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let vw = window.viewport_size().width.to_f64() as f32;
        let vh = window.viewport_size().height.to_f64() as f32;
        self.last_viewport_w = vw;
        self.last_viewport_h = vh;
        let show_left = self.ctl.left_panel && !self.ctl.hide_panels;
        let show_right = self.ctl.right_panel && !self.ctl.hide_panels;
        let cat_w = if show_left { FLOW_CATALOG_W } else { 0.0 };
        let insp_w = if show_right { RIGHT_W } else { 0.0 };
        let w = (vw - cat_w - insp_w).max(120.0);
        let h = (vh - TITLEBAR_H - STATUSBAR_H - TOOLBAR_H).max(120.0);

        let toolbar = self.flow_toolbar(theme, cx);
        let catalog = if show_left {
            Some(self.flow_catalog(theme, w, h, cx))
        } else {
            None
        };
        let canvas = self.flow_canvas(theme, w, h, cx);
        let inspector = if show_right {
            Some(self.flow_inspector(theme, cx))
        } else {
            None
        };

        let mut row = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_hidden();
        if let Some(c) = catalog {
            row = row.child(c);
        }
        row = row.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .child(toolbar)
                .child(canvas),
        );
        if let Some(i) = inspector {
            row = row.child(i);
        }
        row.into_any_element()
    }

    fn flow_toolbar(&self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let zoom = self.ctl.flow.view.zoom;
        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(space::SM))
            .h(px(TOOLBAR_H))
            .px(px(space::MD))
            .flex_none()
            .bg(c(theme.panel_bg))
            .border_b(px(1.0))
            .border_color(c(theme.border))
            .child(bold("Flow", theme.text, text_size::LG))
            .child(div().w(px(1.0)).h(px(18.0)).bg(c(theme.border)))
            .child(button(
                "flow-run",
                theme,
                "Run graph",
                BtnKind::Primary,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.run_flow(cx);
                }),
            ))
            .child(button(
                "flow-layout",
                theme,
                "Auto layout",
                BtnKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.cyl_flow_layout();
                    cx.notify();
                }),
            ))
            .child(button(
                "flow-fit",
                theme,
                "Fit",
                BtnKind::Ghost,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.flow_fit();
                    cx.notify();
                }),
            ))
            .child(icon_button(
                "flow-preview-toggle",
                theme,
                "PV",
                self.flow_show_preview,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.flow_show_preview = !this.flow_show_preview;
                    cx.notify();
                }),
            ))
            .child(txt(
                format!("zoom {:.0}%", zoom * 100.0),
                theme.text_faint,
                text_size::XS,
            ))
            .child(div().flex_1());
        if let Some(err) = &self.ctl.flow_error {
            bar = bar.child(txt(truncate_label(err, 80), theme.danger, text_size::SM));
        } else {
            bar = bar.child(txt(
                format!(
                    "{} nodes · {} links · {} eval / {} cached",
                    self.ctl.flow.nodes.len(),
                    self.ctl.flow.edges.len(),
                    self.ctl.flow_evaluated,
                    self.ctl.flow_cached
                ),
                theme.text_faint,
                text_size::XS,
            ));
        }
        bar.into_any_element()
    }

    fn cyl_flow_layout(&mut self) {
        self.ctl.flow.auto_layout(250.0, 130.0);
        self.ctl.checkpoint_ui("Auto layout");
        self.ctl.set_flow_view(16.0, 16.0, 1.0);
    }

    fn flow_fit(&mut self) {
        let nodes = &self.ctl.flow.nodes;
        if nodes.is_empty() {
            self.ctl.set_flow_view(0.0, 0.0, 1.0);
            return;
        }
        let min_x = nodes.iter().map(|n| n.x).fold(f32::MAX, f32::min);
        let min_y = nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
        let max_x = nodes.iter().map(|n| n.x).fold(f32::MIN, f32::max) + NODE_W;
        let max_y = nodes.iter().map(|n| n.y).fold(f32::MIN, f32::max) + NODE_HEADER + 120.0;
        let avail_w = (self.last_viewport_w
            - (if self.ctl.left_panel && !self.ctl.hide_panels {
                FLOW_CATALOG_W
            } else {
                0.0
            })
            - (if self.ctl.right_panel && !self.ctl.hide_panels {
                RIGHT_W
            } else {
                0.0
            })
            - PAD * 2.0)
            .max(120.0);
        let avail_h =
            (self.last_viewport_h - TITLEBAR_H - STATUSBAR_H - TOOLBAR_H - PAD * 2.0).max(120.0);
        let zx = avail_w / (max_x - min_x).max(1.0);
        let zy = avail_h / (max_y - min_y).max(1.0);
        let zoom = zx.min(zy).clamp(0.25, 1.5);
        let vx = (avail_w - (max_x - min_x) * zoom) * 0.5 / zoom - min_x;
        let vy = (avail_h - (max_y - min_y) * zoom) * 0.5 / zoom - min_y;
        self.ctl.set_flow_view(vx, vy, zoom);
    }

    fn flow_catalog(
        &mut self,
        theme: Theme,
        canvas_w: f32,
        canvas_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(space::MD))
                .pt(px(space::SM))
                .pb(px(space::XS))
                .child(caps(theme, "NODE LIBRARY"))
                .child(txt(
                    format!("{}", catalog::CATALOG.len()),
                    theme.text_faint,
                    text_size::XS,
                ))
                .into_any_element(),
        );
        for cat in catalog::categories() {
            rows.push(section_header(theme, cat).into_any_element());
            for spec in catalog::nodes_in_category(cat) {
                let kind = spec.kind.to_string();
                let title = spec.title;
                let ty = format!(
                    "{:?}",
                    spec.outputs
                        .first()
                        .map(|s| s.ty)
                        .unwrap_or(glyph_flow::SocketType::Image)
                );
                rows.push(
                    div()
                        .id(SharedString::from(format!("cat-{}", spec.kind)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .h(px(28.0))
                        .px(px(space::MD))
                        .rounded(px(radius::SM))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(theme.hover_bg)))
                        .child(txt(title.to_string(), theme.text, text_size::SM))
                        .child(txt(ty, theme.text_faint, text_size::XS))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.flow_add_at(&kind, canvas_w, canvas_h);
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(FLOW_CATALOG_W))
            .h_full()
            .bg(c(theme.panel_bg))
            .border_r(px(1.0))
            .border_color(c(theme.border))
            .child(
                div()
                    .id("flow-catalog-list")
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }

    fn flow_add_at(&mut self, kind: &str, canvas_w: f32, canvas_h: f32) {
        let (vx, vy, zoom) = (
            self.ctl.flow.view.x,
            self.ctl.flow.view.y,
            self.ctl.flow.view.zoom.max(0.25),
        );
        let n = self.ctl.flow.nodes.len() as f32;
        let x =
            (canvas_w * 0.45 / zoom - vx - NODE_W * 0.5 + (n % 5.0) * 26.0).max(-vx + PAD / zoom);
        let y = (canvas_h * 0.35 / zoom - vy - 40.0 + (n % 4.0) * 30.0).max(-vy + PAD / zoom);
        match self.ctl.add_flow_node(kind, x, y) {
            Ok(_) => {
                self.ctl_render_flow();
                if let Some(err) = self.ctl.flow_error.clone() {
                    self.ctl.toast(
                        glyph_gpui_bridge::ToastLevel::Warning,
                        truncate_label(&err, 120),
                    );
                }
            }
            Err(e) => self.ctl.error(&e),
        }
    }

    fn flow_canvas(&mut self, theme: Theme, w: f32, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let (vx, vy, zoom) = (
            self.ctl.flow.view.x,
            self.ctl.flow.view.y,
            self.ctl.flow.view.zoom.max(0.25),
        );
        let selected: Vec<String> = self.ctl.flow.view.selected.clone();
        let nodes: Vec<(String, String, bool, BTreeMap<String, Json>)> = self
            .ctl
            .flow
            .nodes
            .iter()
            .map(|n| (n.id.clone(), n.kind.clone(), n.bypass, n.params.clone()))
            .collect();
        let edges: Vec<(String, String, String, String)> = self
            .ctl
            .flow
            .edges
            .iter()
            .map(|e| {
                (
                    e.from.node.clone(),
                    e.from.socket.clone(),
                    e.to.node.clone(),
                    e.to.socket.clone(),
                )
            })
            .collect();

        let mut pos: BTreeMap<String, (f32, f32, f32, f32)> = BTreeMap::new();
        for n in &self.ctl.flow.nodes {
            let spec = catalog::spec(&n.kind);
            let in_n = spec.map(|s| s.inputs.len()).unwrap_or(0);
            let out_n = spec.map(|s| s.outputs.len()).unwrap_or(0);
            let rows = in_n.max(out_n).max(1) as f32;
            let nh = NODE_HEADER + rows * SOCKET_ROW + 10.0;
            let sx = (n.x + vx) * zoom + PAD;
            let sy = (n.y + vy) * zoom + PAD;
            pos.insert(n.id.clone(), (sx, sy, NODE_W, nh));
        }

        let mut layers: Vec<AnyElement> = Vec::new();

        // Wires first, so node cards draw above them.
        for (idx, (from_node, from_socket, to_node, to_socket)) in edges.iter().enumerate() {
            let (Some(&(fx, fy, fw, _)), Some(&(tx, ty, _, _))) =
                (pos.get(from_node), pos.get(to_node))
            else {
                continue;
            };
            let fkind = nodes
                .iter()
                .find(|n| &n.0 == from_node)
                .map(|n| n.1.as_str());
            let tkind = nodes.iter().find(|n| &n.0 == to_node).map(|n| n.1.as_str());
            let oi = fkind
                .and_then(catalog::spec)
                .and_then(|s| s.outputs.iter().position(|o| o.name == from_socket))
                .unwrap_or(0) as f32;
            let ii = tkind
                .and_then(catalog::spec)
                .and_then(|s| s.inputs.iter().position(|o| o.name == to_socket))
                .unwrap_or(0) as f32;
            let x1 = fx + fw;
            let y1 = fy + NODE_HEADER + 10.0 + oi * SOCKET_ROW;
            let x2 = tx;
            let y2 = ty + NODE_HEADER + 10.0 + ii * SOCKET_ROW;
            let mid = (x1 + x2) * 0.5;
            let active = selected.contains(from_node) || selected.contains(to_node);
            let color = if active {
                theme.accent
            } else {
                theme.text_faint
            };
            let hover = theme.accent_hover;

            let a = (
                from_node.clone(),
                from_socket.clone(),
                to_node.clone(),
                to_socket.clone(),
            );
            let b = a.clone();
            let cseg = a.clone();
            let mk = |id: String,
                      left: f32,
                      top: f32,
                      ww: f32,
                      hh: f32,
                      cx: &mut Context<Self>|
             -> AnyElement {
                let st = a.clone();
                div()
                    .id(SharedString::from(id))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(ww.max(2.0)))
                    .h(px(hh.max(2.0)))
                    .bg(c(color))
                    .hover(move |s| s.bg(c(hover)))
                    .child(div().size_full().bg(c(color)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        let changed = this.ctl.disconnect_flow(&st.0, &st.1, &st.2, &st.3);
                        if changed {
                            this.ctl
                                .toast(glyph_gpui_bridge::ToastLevel::Info, "Connection removed");
                            this.ctl_render_flow();
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            };
            layers.push(mk(
                format!("wire-h1-{idx}"),
                x1.min(mid),
                y1 - 1.0,
                (mid - x1).abs(),
                2.0,
                cx,
            ));
            layers.push(mk(
                format!("wire-v-{idx}"),
                mid - 1.0,
                y1.min(y2),
                2.0,
                (y2 - y1).abs(),
                cx,
            ));
            layers.push(mk(
                format!("wire-h2-{idx}"),
                mid.min(x2),
                y2 - 1.0,
                (x2 - mid).abs(),
                2.0,
                cx,
            ));
            let _ = (b, cseg);
        }

        // Node cards.
        for (id, kind, bypass, params) in &nodes {
            let Some(&(sx, sy, nw, nh)) = pos.get(id) else {
                continue;
            };
            let spec = catalog::spec(kind);
            let is_sel = selected.contains(id);
            let inputs: &[glyph_flow::catalog::SocketSpec] = spec.map(|s| s.inputs).unwrap_or(&[]);
            let outputs: &[glyph_flow::catalog::SocketSpec] =
                spec.map(|s| s.outputs).unwrap_or(&[]);
            let rows = inputs.len().max(outputs.len()).max(1);
            let wired_in = self.flow_wire.is_none();
            let wire_active = self.flow_wire.as_ref().is_some_and(|(wn, _)| wn == id);

            let id_down = id.clone();
            let mut card = div()
                .id(SharedString::from(format!("flow-node-{id}")))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(nw))
                .h(px(nh))
                .rounded(px(radius::MD))
                .bg(c(theme.raised_bg))
                .border_1()
                .border_color(c(if is_sel {
                    theme.accent
                } else if wire_active {
                    theme.accent_hover
                } else {
                    theme.border_strong
                }))
                .overflow_hidden()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        let x = ev.position.x.to_f64() as f32;
                        let y = ev.position.y.to_f64() as f32;
                        this.ctl.select_flow_node(Some(&id_down));
                        this.drag = Some(Drag::FlowNode {
                            id: id_down.clone(),
                            last_x: x,
                            last_y: y,
                            moved: false,
                        });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .h(px(NODE_HEADER))
                        .px(px(space::SM))
                        .bg(c(theme.input_bg))
                        .border_b(px(1.0))
                        .border_color(c(theme.border))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(space::XS))
                                .child(txt(
                                    truncate_label(
                                        spec.map(|s| s.title).unwrap_or(kind.as_str()),
                                        18,
                                    ),
                                    theme.text,
                                    text_size::SM,
                                ))
                                .when(*bypass, |s| s.child(chip(theme, "bypass", theme.warning))),
                        )
                        .child(txt(id.clone(), theme.text_faint, text_size::XS)),
                );

            let mut body = div().relative().w_full().h(px((nh - NODE_HEADER).max(1.0)));
            for i in 0..rows {
                let row_top = 6.0 + i as f32 * SOCKET_ROW;
                if let Some(sock) = inputs.get(i) {
                    let connected = edges.iter().any(|e| &e.2 == id && e.3 == sock.name);
                    let wired = connected || self.flow_wire.is_some();
                    let dot_color = if connected {
                        theme.accent
                    } else if wired {
                        theme.accent_hover
                    } else {
                        theme.border_strong
                    };
                    let node_id = id.clone();
                    let socket = sock.name.to_string();
                    body = body.child(
                        div()
                            .id(SharedString::from(format!("flow-in-{id}-{}", sock.name)))
                            .absolute()
                            .left(px(-5.0))
                            .top(px(row_top - 4.0))
                            .size(px(12.0))
                            .rounded(px(6.0))
                            .bg(c(dot_color))
                            .border_1()
                            .border_color(c(theme.panel_bg))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev: &MouseDownEvent, _w, cx| {
                                    this.flow_click_input(&node_id, &socket);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            ),
                    );
                    body = body.child(div().absolute().left(px(12.0)).top(px(row_top)).child(txt(
                        sock.name.to_string(),
                        if connected {
                            theme.text
                        } else {
                            theme.text_muted
                        },
                        text_size::XS,
                    )));
                }
                if let Some(sock) = outputs.get(i) {
                    let is_src = self
                        .flow_wire
                        .as_ref()
                        .is_some_and(|(wn, ws)| wn == id && ws == sock.name);
                    let out_connected = edges.iter().any(|e| &e.0 == id && e.1 == sock.name);
                    let dot_color = if is_src {
                        theme.accent_hover
                    } else if out_connected {
                        theme.accent
                    } else {
                        theme.border_strong
                    };
                    let node_id = id.clone();
                    let socket = sock.name.to_string();
                    body = body.child(
                        div()
                            .id(SharedString::from(format!("flow-out-{id}-{}", sock.name)))
                            .absolute()
                            .right(px(-5.0))
                            .top(px(row_top - 4.0))
                            .size(px(12.0))
                            .rounded(px(6.0))
                            .bg(c(dot_color))
                            .border_1()
                            .border_color(c(theme.panel_bg))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev: &MouseDownEvent, _w, cx| {
                                    this.flow_click_output(&node_id, &socket);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            ),
                    );
                    body =
                        body.child(div().absolute().right(px(12.0)).top(px(row_top)).child(txt(
                            sock.name.to_string(),
                            theme.text_muted,
                            text_size::XS,
                        )));
                }
            }
            let _ = (&params, wired_in);
            card = card.child(body);
            layers.push(card.into_any_element());
        }

        // Floating preview panel.
        if self.flow_show_preview {
            if let Some(preview) = self.ctl.flow_preview.clone() {
                if let Some(src) = self.flow_cache.source(Some(preview.as_ref())) {
                    let pw = 232.0;
                    let ph = (pw * preview.height as f32 / preview.width.max(1) as f32)
                        .clamp(80.0, 260.0);
                    layers.push(
                        div()
                            .id("flow-preview-panel")
                            .absolute()
                            .right(px(14.0))
                            .top(px(14.0))
                            .w(px(pw + 12.0))
                            .rounded(px(radius::MD))
                            .bg(c(theme.panel_bg))
                            .border_1()
                            .border_color(c(theme.border_strong))
                            .overflow_hidden()
                            .occlude()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .px(px(space::SM))
                                    .h(px(24.0))
                                    .child(caps(theme, "FLOW PREVIEW"))
                                    .child(txt(
                                        format!("{}×{}", preview.width, preview.height),
                                        theme.text_faint,
                                        text_size::XS,
                                    )),
                            )
                            .child(
                                div()
                                    .w(px(pw + 12.0))
                                    .h(px(ph))
                                    .bg(c(theme.canvas_bg))
                                    .child(
                                        img(src)
                                            .absolute()
                                            .left(px(6.0))
                                            .top(px(0.0))
                                            .w(px(pw))
                                            .h(px(ph))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            )
                            .into_any_element(),
                    );
                }
            }
        }

        // Empty helper text.
        if nodes.is_empty() {
            layers.push(
                div()
                    .absolute()
                    .left(px(PAD + 8.0))
                    .top(px(PAD + 8.0))
                    .w(px((w - PAD * 2.0 - 16.0).max(120.0)))
                    .child(empty_state(
                        theme,
                        "Your flow graph is empty",
                        "Pick nodes from the library on the left, then click an output socket and an input socket to connect them. Drag the canvas to pan and scroll to zoom.",
                    ))
                    .into_any_element(),
            );
        }

        let vx0 = vx;
        let vy0 = vy;
        div()
            .id("flow-canvas")
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w(px(w))
            .h(px(h))
            .bg(c(theme.canvas_bg))
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                    let x = ev.position.x.to_f64() as f32;
                    let y = ev.position.y.to_f64() as f32;
                    if this.flow_wire.is_some() {
                        this.flow_wire = None;
                    }
                    this.ctl.select_flow_node(None);
                    this.drag = Some(Drag::FlowPan {
                        start_x: x,
                        start_y: y,
                        view_x: vx0,
                        view_y: vy0,
                    });
                    cx.notify();
                }),
            )
            .children(layers)
            .into_any_element()
    }

    fn flow_click_output(&mut self, node: &str, socket: &str) {
        match &self.flow_wire {
            Some((n, s)) if n.as_str() == node && s.as_str() == socket => {
                self.flow_wire = None;
            }
            Some((n, s)) => {
                let other = (n.clone(), s.clone());
                let res = self.ctl.connect_flow(&other.0, &other.1, node, socket);
                match res {
                    Ok(()) => {
                        self.flow_wire = None;
                        self.ctl_render_flow();
                    }
                    Err(e) => {
                        self.ctl.error(&e);
                        self.flow_wire = Some((node.to_string(), socket.to_string()));
                    }
                }
            }
            None => {
                self.flow_wire = Some((node.to_string(), socket.to_string()));
                self.ctl.select_flow_node(Some(node));
            }
        }
    }

    fn flow_click_input(&mut self, node: &str, socket: &str) {
        if let Some((from_node, from_socket)) = self.flow_wire.clone() {
            if from_node == node && from_socket == socket {
                self.flow_wire = None;
                return;
            }
            match self
                .ctl
                .connect_flow(&from_node, &from_socket, node, socket)
            {
                Ok(()) => {
                    self.flow_wire = None;
                    self.ctl_render_flow();
                }
                Err(e) => {
                    self.ctl.error(&e);
                }
            }
            return;
        }
        // Clicking a connected input detaches its incoming wire.
        let incoming = self
            .ctl
            .flow
            .edges
            .iter()
            .find(|e| e.to.node == node && e.to.socket == socket)
            .map(|e| {
                (
                    e.from.node.clone(),
                    e.from.socket.clone(),
                    e.to.node.clone(),
                    e.to.socket.clone(),
                )
            });
        if let Some((fn_, fs_, tn, ts)) = incoming {
            if self.ctl.disconnect_flow(&fn_, &fs_, &tn, &ts) {
                self.ctl
                    .toast(glyph_gpui_bridge::ToastLevel::Info, "Connection removed");
                self.ctl_render_flow();
            }
        } else {
            self.ctl.select_flow_node(Some(node));
        }
    }

    fn flow_inspector(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let selected_id = self.ctl.flow.view.selected.first().cloned();
        let mut body: Vec<AnyElement> = Vec::new();

        if let Some(id) = selected_id {
            let node = self.ctl.flow.node(&id).cloned();
            if let Some(node) = node {
                let spec = catalog::spec(&node.kind);
                body.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(bold(
                            spec.map(|s| s.title)
                                .unwrap_or(node.kind.as_str())
                                .to_string(),
                            theme.text,
                            text_size::LG,
                        ))
                        .child(txt(node.id.clone(), theme.text_faint, text_size::XS))
                        .into_any_element(),
                );
                if let Some(spec) = spec {
                    body.push(
                        txt(spec.description, theme.text_faint, text_size::SM).into_any_element(),
                    );
                }
                body.push(divider(theme).into_any_element());

                let bypass = node.bypass;
                let nid = node.id.clone();
                body.push(
                    checkbox(
                        format!("flow-byp-{}", node.id),
                        theme,
                        bypass,
                        "Bypass node",
                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.ctl.toggle_flow_bypass(&nid);
                            this.ctl_render_flow();
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                );

                let mut actions = div().flex().flex_row().gap(px(space::SM)).w_full();
                let nid_dup = node.id.clone();
                actions = actions.child(button(
                    "flow-dup",
                    theme,
                    "Duplicate",
                    BtnKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        match this.ctl.duplicate_flow_node(&nid_dup) {
                            Ok(id) => this.ctl.toast(
                                glyph_gpui_bridge::ToastLevel::Success,
                                format!("Duplicated as {id}"),
                            ),
                            Err(e) => this.ctl.error(&e),
                        }
                        cx.notify();
                    }),
                ));
                let nid_del = node.id.clone();
                actions = actions.child(button(
                    "flow-del",
                    theme,
                    "Delete",
                    BtnKind::Danger,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.ctl.remove_flow_node(&nid_del);
                        cx.notify();
                    }),
                ));
                body.push(actions.into_any_element());
                body.push(divider(theme).into_any_element());

                if let Some(spec) = spec {
                    if !spec.params.is_empty() {
                        body.push(section_header(theme, "PARAMETERS").into_any_element());
                        for p in spec.params {
                            let cur_json = node.params.get(p.key).cloned();
                            let current = cur_json
                                .as_ref()
                                .map(json_text)
                                .unwrap_or_else(|| p.default.to_string());
                            match p.kind {
                                ParamKind::Bool => {
                                    let on = cur_json
                                        .as_ref()
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(p.default == "true");
                                    let nid = node.id.clone();
                                    let key = p.key;
                                    body.push(
                                        checkbox(
                                            format!("flow-{}-{}", node.id, p.key),
                                            theme,
                                            on,
                                            p.label,
                                            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                                let res = this.ctl.set_flow_param_live(
                                                    &nid,
                                                    key,
                                                    GValue::Bool(!on),
                                                );
                                                this.report(res, cx);
                                                this.ctl_render_flow();
                                                cx.notify();
                                            }),
                                        )
                                        .into_any_element(),
                                    );
                                }
                                ParamKind::Choice(options) => {
                                    body.push(caps(theme, p.label).into_any_element());
                                    let mut chips_row = div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(space::XS))
                                        .w_full();
                                    for opt in options {
                                        let active = current == *opt;
                                        let nid = node.id.clone();
                                        let key = p.key;
                                        let oval = opt.to_string();
                                        chips_row = chips_row.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "flow-opt-{}-{}-{}",
                                                    node.id, p.key, opt
                                                )))
                                                .cursor_pointer()
                                                .rounded(px(radius::SM))
                                                .border_1()
                                                .border_color(c(if active {
                                                    theme.accent
                                                } else {
                                                    theme.border
                                                }))
                                                .when(active, |s| s.bg(c(theme.accent_soft)))
                                                .child(chip(
                                                    theme,
                                                    *opt,
                                                    if active {
                                                        theme.accent
                                                    } else {
                                                        theme.text_muted
                                                    },
                                                ))
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _w, cx| {
                                                        let res = this.ctl.set_flow_param_live(
                                                            &nid,
                                                            key,
                                                            GValue::Str(oval.clone()),
                                                        );
                                                        this.report(res, cx);
                                                        this.ctl_render_flow();
                                                        cx.notify();
                                                    },
                                                )),
                                        );
                                    }
                                    body.push(chips_row.into_any_element());
                                }
                                _ => {
                                    let nid = node.id.clone();
                                    let key = p.key.to_string();
                                    let initial = current.clone();
                                    body.push(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .w_full()
                                            .child(caps(theme, p.label))
                                            .child(field_display(
                                                format!("flow-val-{}-{}", node.id, p.key),
                                                theme,
                                                &current,
                                                "click to edit",
                                                false,
                                                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                                    this.input_buf = initial.clone();
                                                    this.input_focus = Some(InputTarget::Path(
                                                        PathKind::FlowParam {
                                                            node: nid.clone(),
                                                            key: key.clone(),
                                                        },
                                                    ));
                                                    this.overlay =
                                                        Overlay::Path(PathKind::FlowParam {
                                                            node: nid.clone(),
                                                            key: key.clone(),
                                                        });
                                                    cx.notify();
                                                }),
                                            ))
                                            .into_any_element(),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        } else {
            body.push(bold("Inspector", theme.text, text_size::LG).into_any_element());
            body.push(
                txt(
                    "Select a node to edit parameters. Click an output socket, then an input socket, to connect nodes. Click a wire to remove it.",
                    theme.text_faint,
                    text_size::SM,
                )
                .into_any_element(),
            );
            body.push(divider(theme).into_any_element());
            body.push(section_header(theme, "RUN").into_any_element());
            let stats = vec![
                ("Nodes", self.ctl.flow.nodes.len().to_string()),
                ("Links", self.ctl.flow.edges.len().to_string()),
                ("Evaluated", self.ctl.flow_evaluated.to_string()),
                ("Cached", self.ctl.flow_cached.to_string()),
                (
                    "Cycles",
                    if self.ctl.flow.has_cycle() {
                        "yes".to_string()
                    } else {
                        "no".to_string()
                    },
                ),
            ];
            for (k, v) in stats {
                body.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(txt(k.to_string(), theme.text_muted, text_size::SM))
                        .child(txt(v, theme.text, text_size::SM))
                        .into_any_element(),
                );
            }
            if let Some(preview) = &self.ctl.flow_preview {
                body.push(divider(theme).into_any_element());
                body.push(
                    txt(
                        format!(
                            "Last run produced a {}×{} image.",
                            preview.width, preview.height
                        ),
                        theme.text_faint,
                        text_size::SM,
                    )
                    .into_any_element(),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(RIGHT_W))
            .h_full()
            .bg(c(theme.panel_bg))
            .border_l(px(1.0))
            .border_color(c(theme.border))
            .child(
                div()
                    .id("flow-inspector-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .p(px(space::MD))
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }
}
