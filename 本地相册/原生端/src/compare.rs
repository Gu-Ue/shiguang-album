use super::*;
use crate::ui::{accent, muted};

// Both panes use the same fractional point in the original, including mixed aspect ratios.
pub(super) struct Pair {
    ids: Vec<String>,
    left: usize,
    right: usize,
    scale: f32,
    center: Vec2,
}
impl Pair {
    fn new(ids: Vec<String>) -> Self {
        Self { ids, left: 0, right: 1, scale: 1., center: Vec2::splat(0.5) }
    }
    fn step(&mut self, by: isize) {
        let n = self.ids.len() as isize;
        if n < 3 { return; }
        loop {
            self.right = (self.right as isize + by.signum()).rem_euclid(n) as usize;
            if self.left != self.right { break }
        }
    }
    fn reset(&mut self) { self.scale = 1.; self.center = Vec2::splat(0.5); }
    fn offset(&self, pane: Vec2, wh: Vec2) -> Vec2 {
        let limit = ((wh - pane) * 0.5).max(Vec2::ZERO);
        ((Vec2::splat(0.5) - self.center) * wh).clamp(-limit, limit)
    }
    fn magnify(&mut self, scale: f32, pane: Vec2, fit: Vec2, pointer: Vec2) {
        let old = fit * self.scale;
        let local = pointer - self.offset(pane, old);
        self.scale = scale.clamp(1., 10.);
        if self.scale == 1. { self.reset(); return; }
        self.center = (Vec2::splat(0.5) + local / old - pointer / (fit * self.scale))
            .clamp(Vec2::ZERO, Vec2::splat(1.));
    }
}

impl App {
    pub(super) fn start_compare(&mut self) {
        let ids: Vec<_> = self.filtered.iter().map(|i| &self.photos[*i])
            .filter(|p| self.selection.contains(&p.id) && !p.video && !p.version.is_empty())
            .map(|p| p.id.clone()).collect();
        if ids.len() < 2 {
            self.say("请选至少两张已有预览的照片，视频不参与比较");
            return;
        }
        if self.tour == 0 && self.dialog.kind.is_empty() {
            self.compare = Some(Pair::new(ids));
            self.until = Instant::now();
        }
    }

    pub(super) fn compare_view(&mut self, c: &Context) {
        let mut pair = self.compare.take().unwrap();
        let mut close = c.input(|i| i.key_pressed(Key::Escape) ||
            i.pointer.button_pressed(PointerButton::Extra1));
        let mut swap = false;
        let mut step = c.input(|i| i.key_pressed(Key::ArrowRight) as isize
            - i.key_pressed(Key::ArrowLeft) as isize);
        let mut reset = c.input(|i| i.key_pressed(Key::Num0));
        let cycle = pair.ids.len() > 2;
        TopBottomPanel::top("compare_bar").show_separator_line(false).exact_height(62.).show(c, |u| {
            u.horizontal_centered(|u| {
                u.add_space(10.);
                close |= crate::ui::back_button(u,"返回并保留选择  Esc").clicked();
                u.label(RichText::new("并排比较").size(20.).strong());
                u.label(RichText::new(format!("{} 张", pair.ids.len())).color(muted(u)));
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    u.add_space(10.);
                    if cycle {
                        if u.button("下一张  ›").on_hover_text("只更换右侧  →").clicked() { step = 1; }
                        if u.button("‹  上一张").on_hover_text("只更换右侧  ←").clicked() { step = -1; }
                    }
                    swap = u.button("交换左右").clicked();
                    reset |= u.button("还原").on_hover_text("按 0 还原").clicked();
                    u.label(RichText::new(format!("{:.0}%", pair.scale * 100.)).color(accent(u)));
                });
            });
        });
        if close {
            self.images.clear_large();
            if self.favorite_filter() { self.rebuild(); }
            c.request_repaint();
            return;
        }
        if swap { std::mem::swap(&mut pair.left, &mut pair.right); }
        if reset { pair.reset(); }
        if step != 0 { pair.step(step); }
        let ids = [pair.ids[pair.left].clone(), pair.ids[pair.right].clone()];
        if !ids.iter().all(|id| self.index.contains_key(id)) {
            self.images.clear_large();
            self.say("相册已更新，请重新选择照片");
            return;
        }
        let paths = ids.each_ref().map(|id| format!("/compare/{}", self.images.versioned(id)));
        self.images.set_pair(&paths[0], &paths[1]);
        TopBottomPanel::bottom("compare_hint").show_separator_line(false).exact_height(40.).show(c, |u| {
            u.horizontal_centered(|u| {
                u.add_space(12.);
                let help = if cycle { "左侧固定    ← → 换右图    " } else { "" };
                u.label(RichText::new(format!("{help}滚轮或双击缩放    拖动同步查看    1 / 2 收藏    Esc 返回")).size(14.).color(muted(u)));
            });
        });
        CentralPanel::default().show(c, |u| {
            let area = u.available_rect_before_wrap().shrink(6.);
            let width = (area.width() - 12.) / 2.;
            let dark = u.visuals().dark_mode;
            for side in 0..2 {
                let id = &ids[side];
                let panel = Rect::from_min_size(area.min + vec2(side as f32 * (width + 12.), 0.),
                    vec2(width, area.height()));
                let name = self.photos[self.index[id]].name.clone();
                let saved = self.favorites.contains(id);
                let number = if side == 0 { pair.left } else { pair.right } + 1;
                let title = format!("{}  ·  {number}    {name}", if side == 0 { "参照" } else { "候选" });
                let key = if side == 0 { Key::Num1 } else { Key::Num2 };
                let star = Rect::from_min_size(panel.right_top() - vec2(110., 0.), vec2(110., 38.));
                let color=if saved{if dark{Color32::from_rgb(255,154,162)}else{Color32::from_rgb(174,43,71)}}else{u.visuals().text_color()};
                let fav=u.put(star,Button::new(crate::icons::caption(u,if saved{"已收藏"}else{"收藏"},color)));
                crate::icons::draw(u.painter(),fav.rect.left_center()+vec2(if saved{22.}else{28.},0.),18.,color,if saved{"已收藏"}else{"个人收藏"});
                if fav.clicked() ||
                    c.input(|i| i.key_pressed(key) && i.modifiers.is_none()) {
                    self.toggle_favorites(vec![id.clone()],false);
                }
                let title_rect = Rect::from_min_size(panel.min, vec2(width-122.,38.));
                u.put(title_rect, Label::new(RichText::new(title).strong()).truncate())
                    .on_hover_text(name);
                let r = Rect::from_min_max(panel.min + vec2(0., 48.), panel.max);
                let paint = u.painter_at(r);
                paint.rect_filled(r,14,if self.frost {frost::tint(dark,96)}else{u.visuals().extreme_bg_color});
                let res = u.interact(r, u.id().with(("pane", side)), Sense::click_and_drag())
                    .on_hover_cursor(if pair.scale > 1. {CursorIcon::Grab} else {CursorIcon::ZoomIn});
                let path = paths[side].clone();
                let full = self.images.image(path.clone());
                let preview = full.or_else(|| self.images.image(
                    format!("/thumb/{}", self.images.versioned(id))));
                if let Some((texture,size)) = preview {
                    let fit = size * (r.size()/size).min_elem();
                    let mouse = res.hover_pos().unwrap_or(r.center()) - r.center();
                    let wheel = if res.hovered() { c.input(|i| i.smooth_scroll_delta.y) } else {0.};
                    if res.double_clicked() {
                        pair.magnify(if pair.scale > 1. {1.} else {2.5}, r.size(), fit, mouse);
                    } else if wheel != 0. {
                        pair.magnify(pair.scale * (wheel * 0.004).exp(), r.size(), fit, mouse);
                    }
                    let wh = fit * pair.scale;
                    if res.dragged() && pair.scale > 1. {
                        let offset = pair.offset(r.size(), wh) + res.drag_motion();
                        pair.center = (Vec2::splat(0.5) - offset / wh).clamp(Vec2::ZERO, Vec2::splat(1.));
                    }
                    if res.dragged() || res.double_clicked() || wheel != 0. { c.request_repaint(); }
                    let target = Rect::from_center_size(r.center()+pair.offset(r.size(),wh),wh);
                    paint.image(texture,target,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
                }
                if full.is_none() {
                    let rect = Rect::from_center_size(r.center_bottom() - vec2(0., 26.),vec2(150.,36.));
                    if self.images.failed(&path) {
                        if u.put(rect,Button::new("未能加载 · 重试")).clicked() { self.images.retry(); }
                    } else {
                        paint.rect_filled(rect, 18, Color32::from_black_alpha(174));
                        paint.text(rect.center(),Align2::CENTER_CENTER,"正在读取照片…",FontId::proportional(14.),Color32::WHITE);
                    }
                }
            }
        });
        self.compare = Some(pair);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_left_never_repeated_and_wraps() {
        let mut p = Pair::new(vec!["a".into(),"b".into(),"c".into()]);
        p.step(-1); assert_eq!((p.left,p.right),(0,2));
        p.step(1); assert_eq!((p.left,p.right),(0,1));
        std::mem::swap(&mut p.left,&mut p.right);
        p.step(1); assert_eq!((p.left,p.right),(1,2));
    }
    #[test]
    fn zoom_keeps_pointer_and_clamps_portraits() {
        let mut p = Pair::new(vec!["a".into(),"b".into()]);
        let fit=vec2(600.,400.);
        let point=vec2(80.,40.);
        p.magnify(2.,fit,fit,point);
        assert!((p.offset(fit, fit*2.)+point).length()<0.01);
        assert_eq!(p.offset(fit,vec2(200.,1600.)).x,0.);
        p.magnify(0.,fit,fit,point);assert_eq!(p.scale,1.);
        assert_eq!(p.center,Vec2::splat(0.5));
    }
}
