use super::*;
use crate::ui::{accent, thumb, title};
fn label(g: &Value) -> String {
    let name = st(&g["name"]);
    if name.is_empty() {
        "未命名".into()
    } else {
        name
    }
}
pub(crate) fn action(u: &mut Ui, s: &str) -> bool {
    let color = accent(u);
    let response = u.add(
        Button::new(RichText::new(s).color(if u.visuals().dark_mode {
            Color32::BLACK
        } else {
            Color32::WHITE
        }))
        .fill(color),
    );
    if response.hovered() {
        crate::ui::glow(u, response.rect, 1., 10)
    }
    response.clicked()
}
impl App {
    pub fn cards(&mut self, u: &mut Ui) {
        let people = self.mode == People;
        let gap = if people { 18. } else { 23. };
        let width = u.available_width() - 14.;
        if !people {
            self.layout.width = width;
            self.layout.cols = ((width + gap) / (self.album_width + gap)).floor().max(1.) as usize;
            if self.dialog.kind.is_empty() && !u.ctx().memory(|m| m.any_popup_open()) {
                self.wheel(u, true);
            }
        }
        let cols = ((width + gap) / if people { 178. } else { self.album_width + gap })
            .floor()
            .max(1.) as usize;
        let w = ((width + gap) / cols as f32).floor() - gap;
        let h = if people { w } else { (w / 1.22).round() };
        let mut cards = vec![];
        let q = self.search.to_lowercase();
        if people {
            for g in arr(&self.groups["groups"]) {
                let count = arr(&g["ids"]).len();
                if (self.singles || count > 1 || flag(&g["edited"]) || !st(&g["name"]).is_empty())
                    && label(g).to_lowercase().contains(&q)
                {
                    cards.push((
                        label(g),
                        st(&g["cover"]),
                        count,
                        st(&g["id"]),
                        Some(&g["box"]),
                        0,
                    ));
                }
            }
        } else {
            let words = q.split_whitespace().collect::<Vec<_>>();
            for (name, items) in &self.albums {
                let mut count = 0;
                let mut videos = 0;
                let mut cover: Option<&Photo> = None;
                for &idx in items {
                    let p = &self.photos[idx];
                    if !words.iter().all(|t| p.search.contains(t)) {
                        continue;
                    }
                    count += 1;
                    videos += usize::from(p.video);
                    if cover.is_none_or(|old| (!p.video, &p.date) > (!old.video, &old.date)) {
                        cover = Some(p)
                    }
                }
                if let Some(p) = cover {
                    cards.push((
                        name.clone(),
                        p.id.clone(),
                        count,
                        String::new(),
                        None,
                        videos,
                    ))
                }
            }
            let rank = |n: &str| {
                if n.ends_with("/DCIM/Camera") {
                    0
                } else if n.contains("/DCIM/MyAlbums/") {
                    1
                } else if n.ends_with("/Screenshots") {
                    2
                } else if n.contains("/Pictures/") {
                    3
                } else {
                    4
                }
            };
            cards.sort_by(|a, b| {
                rank(&a.0).cmp(&rank(&b.0)).then_with(|| {
                    let ka: Vec<u16> = a.0.encode_utf16().chain([0]).collect();
                    let kb: Vec<u16> = b.0.encode_utf16().chain([0]).collect();
                    unsafe { StrCmpLogicalW(ka.as_ptr(), kb.as_ptr()) }.cmp(&0)
                })
            });
        }
        let mut chosen = None;
        let mut picked = HashSet::new();
        if !people && self.selecting {
            for id in &self.selection {
                if let Some(&idx) = self.index.get(id) {
                    picked.insert(self.photos[idx].album.clone());
                }
            }
        }
        if cards.is_empty() {
            u.label(if people && self.groups.is_null() {
                "正在读取本机人物索引…"
            } else {
                "暂时没有匹配的项目"
            });
            return;
        }
        let mut sc = ScrollArea::vertical().id_salt(("cards", people, self.tour > 0));
        if let Some(y) = self.layout.jump.take() {
            sc = sc.vertical_scroll_offset(y)
        }
        u.spacing_mut().item_spacing = vec2(gap, 16.);
        let cards_area = sc.show_rows(u, h + 74., cards.len().div_ceil(cols), |u, range| {
            for row in range {
                u.horizontal(|u| {
                    for (name, key, count, gid, b, videos) in
                        cards.iter().skip(row * cols).take(cols)
                    {
                        let (r, res) = u.allocate_exact_size(vec2(w, h + 74.), Sense::click());
                        let cover = Rect::from_min_size(r.min, vec2(w, h));
                        let t = u.ctx().animate_bool_with_time(res.id, res.hovered(), 0.13);
                        if t > 0. {
                            u.painter().rect_filled(
                                r.expand(5.),
                                18,
                                accent(u).gamma_multiply(0.105 * t),
                            );
                        }
                        if !people
                            && (self.docs.contains(key)
                                || ["卡证", "证件", "卡包", "钱包"]
                                    .iter()
                                    .any(|x| crate::ui::album_label(name).contains(x)))
                        {
                            u.painter()
                                .rect_filled(cover, 18, accent(u).gamma_multiply(0.10));
                            u.painter().text(
                                cover.center(),
                                Align2::CENTER_CENTER,
                                "\u{e8d4}",
                                FontId::proportional(50.),
                                accent(u),
                            );
                        } else {
                            thumb(u, &mut self.images, key, cover, *b);
                        }
                        if t > 0. {
                            crate::ui::glow(u, cover, t, if people { 32 } else { 18 });
                        }
                        let painter = u.painter_at(r);
                        let caption = if people {
                            name.as_str()
                        } else {
                            crate::ui::album_label(name)
                        };
                        let font = crate::ui::heading(17.);
                        let mut short = caption.to_owned();
                        while short.chars().count() > 1
                            && painter
                                .layout_no_wrap(short.clone(), font.clone(), Color32::WHITE)
                                .size()
                                .x
                                > w - 14.
                        {
                            if short.ends_with('…') {
                                short.pop();
                            }
                            short.pop();
                            short.push('…');
                        }
                        let origin = cover.left_bottom() + vec2(5., 13.);
                        painter.text(
                            origin,
                            Align2::LEFT_TOP,
                            short,
                            font,
                            if res.hovered() {
                                accent(u)
                            } else {
                                u.visuals().text_color()
                            },
                        );
                        let meta = if *videos > 0 {
                            format!("{count} 项  ·  {videos} 个视频")
                        } else {
                            format!("{count} 项")
                        };
                        painter.text(
                            origin + vec2(0., 27.),
                            Align2::LEFT_TOP,
                            meta,
                            FontId::proportional(14.),
                            crate::ui::muted(u),
                        );
                        if self.dialog.kind.is_empty() && self.tour == 0 {
                            res.clone().on_hover_text(name);
                        }
                        if !people && self.selecting {
                            let active = picked.contains(name);
                            let center = cover.min + vec2(21., 21.);
                            painter.circle_filled(
                                center,
                                12.,
                                if active {
                                    accent(u)
                                } else {
                                    Color32::from_black_alpha(110)
                                },
                            );
                            painter.circle_stroke(
                                center,
                                12.,
                                Stroke::new(1.5_f32, Color32::WHITE),
                            );
                            if active {
                                painter.rect_stroke(
                                    cover,
                                    18,
                                    Stroke::new(3_f32, accent(u)),
                                    StrokeKind::Inside,
                                );
                                painter.text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    "\u{e73e}",
                                    FontId::proportional(15.),
                                    u.visuals().panel_fill,
                                );
                            }
                        }
                        let res = res.on_hover_cursor(CursorIcon::PointingHand);
                        if !people
                            && (res.secondary_clicked()
                                || (res.clicked()
                                    && (self.selecting || u.input(|i| i.modifiers.ctrl))))
                        {
                            self.selecting = true;
                            let mods = u.input(|i| i.modifiers);
                            let start = self
                                .anchor_pick
                                .as_ref()
                                .filter(|_| mods.shift && res.clicked())
                                .and_then(|id| cards.iter().position(|c| c.0 == *id));
                            let mut range = HashSet::new();
                            if let Some(a) = start {
                                let end = cards.iter().position(|c| c.0 == *name).unwrap();
                                range.extend(
                                    cards[a.min(end)..=a.max(end)].iter().map(|c| c.0.as_str()),
                                );
                                if !mods.ctrl {
                                    self.selection.clear()
                                }
                            } else {
                                self.anchor_pick = Some(name.clone());
                                range.insert(name.as_str());
                            }
                            let remove = start.is_none() && picked.contains(name);
                            for &idx in &self.filtered {
                                let p = &self.photos[idx];
                                if range.contains(p.album.as_str()) {
                                    if remove {
                                        self.selection.remove(&p.id);
                                    } else {
                                        self.selection.insert(p.id.clone());
                                    }
                                }
                            }
                        } else if res.clicked() {
                            chosen = Some((name.clone(), gid.clone()))
                        }
                    }
                });
            }
        });
        self.layout.top = cards_area.state.offset.y;
        if let Some((name, gid)) = chosen {
            self.searching = false;
            self.search.clear();
            if people {
                self.person = gid
            } else {
                self.mode = All;
                self.album = name
            }
            self.rebuild()
        }
    }
    pub fn trash_ui(&mut self, u: &mut Ui) {
        if arr(&self.trash).is_empty() {
            u.label("回收站是空的");
            return;
        }
        u.weak("移入满 30 天后自动永久删除，请及时恢复。");
        let mut restore = None;
        ScrollArea::vertical().show(u, |u| {
            for item in arr(&self.trash) {
                u.horizontal(|u| {
                    if u.button("恢复原位置").clicked() {
                        restore = Some(st(&item["trashId"]))
                    }
                    u.vertical(|u| {
                        u.strong(st(&item["name"]));
                        u.weak(format!(
                            "{}    {}",
                            st(&item["deletedAt"]),
                            st(&item["path"])
                        ));
                    });
                });
                u.separator();
            }
        });
        if let Some(id) = restore {
            self.dialog("恢复文件");
            self.dialog.ids = vec![id];
        }
    }
    pub fn tools(&mut self, u: &mut Ui, menu: bool) {
        let can_add = if let Some(j) = self.view {
            !self.photos[self.filtered[j]].video
        } else {
            self.selection
                .iter()
                .any(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video))
        };
        let names = if self.person.is_empty() {
            vec!["添加到人物", "移动到相册", "移入回收站"]
        } else {
            vec!["移出人物", "归到其他人物"]
        };
        for name in names {
            if name == "添加到人物" && !can_add {
                continue;
            }
            if u.button(name).clicked() {
                if menu {
                    u.close_menu()
                }
                self.dialog(name);
            }
        }
    }
    pub fn dialog(&mut self, k: &str) {
        if k == "相册管理" {
            self.client.get("backup-status");
        }
        let mut ids = if let Some(j) = self.view {
            vec![self.photos[self.filtered[j]].id.clone()]
        } else {
            self.selection.iter().cloned().collect::<Vec<_>>()
        };
        if k == "添加到人物" {
            ids.retain(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video));
            self.client.get("people")
        }
        self.dialog = Dialog {
            kind: k.into(),
            ids,
            ..Default::default()
        };
    }
    fn choose_people(&mut self, u: &mut Ui, multiple: bool) {
        u.label(if multiple {
            "可同时勾选多个人物，原文件不变"
        } else {
            "选择要转入的人物，仅调整分组"
        });
        u.add(TextEdit::singleline(&mut self.dialog.filter).hint_text("搜索人物名字"));
        let q = self.dialog.filter.to_lowercase();
        let groups: Vec<_> = arr(&self.groups["groups"])
            .iter()
            .filter(|g| g["id"] != self.person && label(g).to_lowercase().contains(&q))
            .collect();
        ScrollArea::vertical()
            .min_scrolled_height(198.)
            .max_height(198.)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show_rows(u, 53., groups.len(), |u, range| {
                for i in range {
                    let g = groups[i];
                    let id = st(&g["id"]);
                    u.horizontal(|u| {
                        let (r, res) = u.allocate_exact_size(Vec2::splat(52.), Sense::click());
                        thumb(u, &mut self.images, &st(&g["cover"]), r, Some(&g["box"]));
                        let selected = self.dialog.targets.contains(&id);
                        if u.selectable_label(
                            selected,
                            format!(
                                "{}   {}    {} 项",
                                if selected { "\u{e73e}" } else { "" },
                                label(g),
                                arr(&g["ids"]).len()
                            ),
                        )
                        .clicked()
                            || res.clicked()
                        {
                            if !multiple {
                                self.dialog.targets.clear()
                            }
                            if !selected {
                                self.dialog.targets.insert(id);
                            }
                        }
                    });
                }
            });
        if u.add_enabled_ui(!self.dialog.targets.is_empty(), |u| action(u, "确认归组"))
            .inner
        {
            let mut body = json!({"revision":self.groups["revision"],"ids":self.dialog.ids});
            if multiple {
                body["addTo"] = json!(self.dialog.targets)
            } else {
                body["source"] = json!(self.person);
                body["target"] = json!(self.dialog.targets.iter().next());
            }
            self.post("person-correct", body)
        }
    }
    fn hub(&mut self, u: &mut Ui) {
        let h = &self.phone;
        let active = flag(&h["active"]);
        let usb = flag(&h["usb"]);
        let paired = flag(&h["paired"]);
        let running = flag(&h["running"]);
        let mut command = "";
        let status = if running {
            "正在同步"
        } else if usb {
            "数据线浏览已开启"
        } else if flag(&h["recent"]) {
            "手机已连接"
        } else if active {
            "等待手机连接"
        } else if paired {
            "已记住配对设备"
        } else {
            "首次使用请先配对"
        };
        let hint = if running {
            "同步期间请保持连接"
        } else if active {
            "只读浏览 · 原件保存在电脑上"
        } else if paired {
            "开启连接后，手机会尝试自动重连"
        } else {
            "开启无线连接后，用手机输入配对码"
        };
        let color = accent(u);
        Frame::new()
            .inner_margin(13)
            .corner_radius(14)
            .fill(color.gamma_multiply(0.08))
            .show(u, |u| {
                u.set_width(434.);
                u.horizontal(|u| {
                    let (r, _) = u.allocate_exact_size(vec2(122., 62.), Sense::hover());
                    let paint = u.painter();
                    let pt = |x, y| r.min + vec2(x, y);
                    let line = Stroke::new(2_f32, color);
                    for (x, y, w, h) in [(3., 7., 58., 39.), (92., 9., 25., 44.)] {
                        paint.rect_stroke(
                            Rect::from_min_size(pt(x, y), vec2(w, h)),
                            5,
                            line,
                            StrokeKind::Inside,
                        );
                    }
                    for (x, y, xx, yy) in [
                        (4., 37., 60., 37.),
                        (32., 45., 32., 54.),
                        (18., 54., 46., 54.),
                        (102., 47., 107., 47.),
                        (23., 22., 30., 28.),
                        (30., 28., 41., 16.),
                    ] {
                        paint.line_segment([pt(x, y), pt(xx, yy)], line);
                    }
                    for x in [69., 77., 85.] {
                        paint.circle_filled(pt(x, 29.), 1.9, Color32::from_rgb(197, 166, 91));
                    }
                    u.vertical(|u| {
                        u.spacing_mut().item_spacing.y = 5.;
                        u.label(RichText::new(status).font(crate::ui::heading(19.)));
                        u.colored_label(crate::ui::muted(u), RichText::new(hint).size(14.));
                    });
                });
            });
        if let Some(tab) = crate::ui::segments(
            u,
            &["无线看原图", "数据线同步"],
            self.dialog.usb_tab as usize,
        ) {
            self.dialog.usb_tab = tab == 1;
            self.dialog.confirm = false;
        }
        let primary = |u: &mut Ui, label: &str, enabled: bool| {
            let text = if u.visuals().dark_mode {
                Color32::from_rgb(14, 44, 35)
            } else {
                Color32::WHITE
            };
            let res = u
                .add_enabled_ui(enabled, |u| {
                    u.add_sized(
                        [460., 41.],
                        Button::new(RichText::new(label).color(text).strong()).fill(color),
                    )
                })
                .inner;
            if res.hovered() {
                crate::ui::glow(u, res.rect, 1., 10)
            }
            res.clicked()
        };
        if !self.dialog.usb_tab {
            u.label(if usb {
                "正在使用数据线浏览。切换到无线前，请先停止当前连接。"
            } else if paired {
                "手机与电脑网络互通时，可直接查看原图、播放视频。"
            } else {
                "在手机「管理 → 连接电脑」中输入电脑地址和配对码。"
            });
            if primary(
                u,
                if active {
                    "停止连接"
                } else {
                    "开启只读连接"
                },
                active || !self.host.is_empty(),
            ) {
                command = if active { "stop" } else { "start" }
            }
            if active && !usb && !st(&h["pin"]).is_empty() {
                u.horizontal_wrapped(|u| {
                    u.strong(st(&h["host"]));
                    u.heading(st(&h["pin"]));
                    u.label(format!("剩余 {} 秒", n(&h["seconds"])));
                });
            }
            u.collapsing("配对与网络设置", |u| {
                if !active {
                    ComboBox::from_id_salt("ip")
                        .width(360.)
                        .selected_text(if self.host.is_empty() {
                            "选择电脑网络"
                        } else {
                            &self.host
                        })
                        .show_ui(u, |u| {
                            for choice in arr(&h["choices"]) {
                                u.selectable_value(
                                    &mut self.host,
                                    st(&choice[0]),
                                    format!("{}   {}", st(&choice[1]), st(&choice[0])),
                                );
                            }
                        });
                } else if !usb {
                    u.label(format!("电脑地址    {}", st(&h["host"])));
                    if u.button("更新配对码").clicked() {
                        command = "pin"
                    }
                }
                u.label("校园网可能隔离设备，连不上时可改用热点或数据线。");
                if active && paired && u.button("解除所有配对…").clicked() {
                    self.dialog.confirm = true
                }
                if self.dialog.confirm && active {
                    u.label("将停止连接，保留手机上的离线预览。");
                    if action(u, "确认解除配对") {
                        command = "forget";
                        self.dialog.confirm = false
                    }
                }
            });
        } else {
            u.label("解锁已授权的手机并接上数据线。导入新原件、更新离线预览，保留手机原件。接入指定 U 盘时也会备份。");
            if primary(
                u,
                if running {
                    "正在同步…"
                } else {
                    "开始一键同步"
                },
                !running,
            ) {
                command = "sync"
            }
            if u.add_enabled_ui(usb || paired, |u| {
                u.add_sized(
                    [460., 38.],
                    Button::new(if usb {
                        "停止数据线浏览"
                    } else {
                        "用数据线看原图"
                    }),
                )
            })
            .inner
            .clicked()
            {
                command = if usb { "stop" } else { "usb" }
            }
            if running {
                u.label(st(&h["progress"]));
            }
            for line in arr(&h["result"]["lines"]) {
                u.label(st(line));
            }
            let updated = st(&h["updated"]);
            u.colored_label(
                crate::ui::muted(u),
                format!(
                    "{}    ·    {} 项待备份",
                    if updated.is_empty() {
                        "暂无同步记录".into()
                    } else {
                        format!("上次同步  {updated}")
                    },
                    n(&h["pending"])
                ),
            );
        }
        if !command.is_empty() {
            self.phone_cmd(command)
        }
    }
    pub fn panels(&mut self, c: &Context) {
        if self.tour > 0 {
            self.guide(c);
            return;
        }
        if self.dialog.kind.is_empty() {
            return;
        }
        let k = self.dialog.kind.clone();
        let mut close = false;
        let result=Modal::new(Id::new(("panel",&k))).frame(Frame::window(&c.style()).inner_margin(22)).show(c,|u|{
 u.set_width(480.);u.spacing_mut().item_spacing.y=13.;
 u.horizontal(|u|{title(u,&k);u.with_layout(Layout::right_to_left(Align::Center),|u|{if u.button("关闭").clicked(){close=true}});});
 u.separator();
 u.add_enabled_ui(self.busy.is_empty(),|u|{let usb_tab=self.dialog.usb_tab;let mut body=|u:&mut Ui|{u.set_width(464.);
 let count=self.dialog.ids.len();
 match k.as_str(){
 "跨设备删除同步"=>{
 u.strong("手机原件");
 u.label("连接 USB 并解锁手机，在手机上勾选。保留、收藏和未核实的文件会跳过。");
 if u.button("在手机上核对").clicked(){self.dialog.confirm=false;self.dialog.targets.clear();self.post("cross-review",json!({"action":"phone"}));}
 if !self.dialog.cross["phone"].is_null(){u.label(st(&self.dialog.cross["phone"]));}
 u.separator();
 u.horizontal(|ui|{ui.strong("U 盘备份");if ui.button("重新核对").clicked(){self.dialog.confirm=false;self.dialog.targets.clear();self.post("cross-review",json!({"action":"scan"}));}});
 u.label("仅列出登记备份中内容一致的文件。删除后无法从 U 盘恢复。");
 let data=&self.dialog.cross;
 if !data["count"].is_null(){u.label(format!("电脑删除记录 {} 项",n(&data["count"])));}
 u.label(st(&data["message"]));
 let chosen=self.dialog.targets.len();
 if !arr(&data["items"]).is_empty(){
 if self.dialog.confirm {
 u.strong(format!("永久删除勾选的 {chosen} 个 U 盘文件？"));
 u.horizontal(|ui|{if ui.button("返回核对").clicked(){self.dialog.confirm=false;}
 if ui.button("确认永久删除").clicked(){self.post("cross-review",json!({"action":"remove","confirm":"USB_PERMANENT","keys":self.dialog.targets}));self.dialog.confirm=false;}});
 }else{
 if u.add_enabled(chosen>0,Button::new(format!("删除所选（{chosen}）"))).clicked(){self.dialog.confirm=true;}
 }
 let review=&mut self.dialog;
 for row in arr(&review.cross["items"]){
 let key=st(&row["key"]);
 let mut checked=review.targets.contains(&key);
 if review.confirm&&!checked{continue}
 u.horizontal(|ui|{
 if flag(&row["thumb"]) && !st(&row["version"]).is_empty() {
     let (r,_) = ui.allocate_exact_size(vec2(54.,54.),Sense::hover());
     if ui.is_rect_visible(r) {
         thumb(ui,&mut self.images,&format!("review-{key}?v={}",st(&row["version"])),r,None);
     }
 } else {ui.weak("无预览");}
 if ui.add_enabled(!review.confirm,Checkbox::new(&mut checked,st(&row["path"]))).changed(){
 if checked{review.targets.insert(key);}else{review.targets.remove(&key);}
 }
 });
 }
 }
 if self.busy=="cross-review"{u.spinner();u.label("正在核对，请勿拔出设备…");}
 },
 "相册管理"=>{
 u.label(format!("{} 项    ·    {}",self.photos.len(),fmt_size(self.photos.iter().map(|p|p.size).sum())));
 u.horizontal(|u|{
 if action(u,"扫描新增文件"){self.post("rescan",json!({}));close=true}
 if u.button("相册回收站").clicked(){self.go(Trash);close=true}
 });
 if u.button("跨设备删除同步  ›").clicked(){self.dialog("跨设备删除同步");self.post("cross-review",json!({"action":"scan"}));}
 u.separator();u.strong("U 盘备份");
 let b=&self.backup;
 if b.is_null(){u.spinner();u.label("正在读取备份记录…");}else if n(&b["total"])>0{u.label(if flag(&b["interrupted"]){"备份尚未完成"}else{match st(&b["phase"]).as_str(){"complete"=>"上次备份已校验","verify"=>"正在校验",_=>"正在复制"}});u.add(ProgressBar::new(n(&b["bytes"]) as f32/n(&b["total"]) as f32));
 u.label(format!("{} / {} 项   {}    {}",n(&b["count"]),n(&b["files"]),fmt_size(n(&b["bytes"])),st(&b["updated"])));if n(&b["pending"])>0{u.label(format!("{} 项待备份，请插入指定 U 盘后运行同步。",n(&b["pending"])));}}else{u.label("暂无备份记录");}
 },
 "连接手机"=>self.hub(u),
 "照片信息"=>{if let Some(j)=self.view{let p=&self.photos[self.filtered[j]];
 u.strong(&p.name);u.label(format!("{}   {}    {}",p.date,p.place,p.source));u.label(fmt_size(p.size));let path=PathBuf::from(&self.root).join(&p.path).display().to_string();u.label(&path);
 if u.button("复制路径").clicked(){c.copy_text(path)}
 }},
 "移入回收站"=>{u.label(format!("将把电脑上选中的 {count} 项移入本地回收站，保留 30 天后自动永久删除。手机和 U 盘保留原件。同步时跳过相同内容，恢复后取消对应记录。"));if action(u,"确认移入回收站"){self.post("delete",json!({"ids":self.dialog.ids}))}},
 "恢复文件"=>{u.label("恢复到原始目录，已有同名文件时不覆盖。");if action(u,"确认恢复"){self.post("restore",json!({"ids":self.dialog.ids}))}},
 "移动到相册"=>{u.label(format!("移动 {count} 个电脑原文件，同名文件不会覆盖。"));
 ComboBox::from_id_salt("dest").width(456.).height(210.).truncate().selected_text(if self.dialog.text.is_empty(){"选择已有目录"}else{&self.dialog.text}).show_ui(u,|u|{for a in self.albums.keys(){if u.add_sized([426.,34.],Button::new(a).truncate().selected(self.dialog.text==*a)).on_hover_text(a).clicked(){self.dialog.text=a.clone();u.close_menu();}}});
 u.add_sized([456.,38.],TextEdit::singleline(&mut self.dialog.text).hint_text("或输入新目录，例如 杭州/旅行"));
 if u.add_enabled_ui(!self.dialog.text.trim().is_empty(),|u|action(u,"确认移动")).inner{self.post("move",json!({"ids":self.dialog.ids,"album":self.dialog.text.trim()}))}
 },
 "添加到人物"|"归到其他人物"=>self.choose_people(u,k=="添加到人物"),
 "移出人物"=>{u.label(format!("仅从该人物移出 {count} 项，不移动或删除文件。"));if action(u,"确认移出"){self.post("person-correct",json!({"revision":self.groups["revision"],"source":self.person,"target":null,"ids":self.dialog.ids}))}},
 "修改名字"|"新建人物"=>{
 if u.add(TextEdit::singleline(&mut self.dialog.text).char_limit(40).hint_text("输入人物名字")).changed(){self.dialog.confirm=false}
 let name=self.dialog.text.trim().to_owned();
 if self.dialog.confirm{u.colored_label(accent(u),"已有同名人物，合并后不能一键拆分。");}
 if (k=="修改名字"||!name.is_empty())&&action(u,if self.dialog.confirm{"确认合并"}else if name.is_empty(){"清除名字"}else{"保存"}){
 if k=="修改名字"{
 if !name.is_empty()&&!self.dialog.confirm&&arr(&self.groups["groups"]).iter().any(|g|g["id"]!=self.person&&g["name"]==name){self.dialog.confirm=true}
 else{self.post("person-name",json!({"id":self.person,"name":name}))}
 }else if let Some(b)=self.face{
 self.post("person-sample",json!({"id":self.dialog.ids[0],"name":name,"box":[b.left(),b.top(),b.width(),b.height()],"join":self.dialog.confirm}))
 }}
 },_=>{}
 }
 };
 if matches!(k.as_str(),"连接手机"|"照片信息"|"相册管理"|"跨设备删除同步"){ScrollArea::vertical().id_salt((&k,usb_tab)).min_scrolled_height((c.screen_rect().height()-190.).min(470.)).max_height((c.screen_rect().height()-190.).min(540.)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(u,body);}else{body(u);}
 });

 });
        if self.busy.is_empty() && (close || result.should_close()) {
            self.dialog = Default::default()
        }
    }
}
