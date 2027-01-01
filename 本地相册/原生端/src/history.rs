use super::*;
use crate::ui::{accent, thumb};

#[derive(Default)]
pub struct History {
    data: Value,
    error: String,
    notice: Option<Notice>,
    pub page_key: (String, usize),
}

struct Notice {
    text: String,
    token: String,
    left: Duration,
    last: Instant,
    paused: bool,
}

impl Notice {
    fn tick(&mut self, now: Instant, pause: bool) {
        if !self.paused {
            self.left = self
                .left
                .saturating_sub(now.saturating_duration_since(self.last));
        }
        self.paused = pause;
        self.last = now;
    }
}

impl History {
    pub fn notify(&mut self, change: &Value) {
        self.notice = Some(Notice {
            text: st(&change["title"]),
            token: st(&change["token"]),
            left: Duration::from_secs(8),
            last: Instant::now(),
            paused: false,
        });
    }
    pub fn loaded(&mut self, data: Value) {
        self.error.clear();
        self.page_key = (st(&data["meta"]["token"]), n(&data["page"]));
        self.data = data;
    }
    pub fn failed(&mut self, error: String) {
        self.data = Value::Null;
        self.error = error;
    }
}

fn shortcut(c: &Context) -> bool {
    if c.wants_keyboard_input() || c.memory(|m| m.any_popup_open()) {
        return false;
    }
    c.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z))
}

fn comparison_row(u:&mut Ui,left:&str,from:&str,right:&str,to:&str){
    let width=((u.available_width()-36.)*0.5).floor();
    let ink=u.visuals().text_color();
    let quiet=crate::ui::muted(u);
    let tint=accent(u);
    let make=|s:&str,size,color|{
        let mut job=egui::text::LayoutJob::simple(s.to_owned(),FontId::proportional(size),color,(width-14.).max(20.));
        job.halign=Align::Center;
        u.painter().layout_job(job)
    };
    let titles=[make(left,12.,quiet),make(right,12.,quiet)];
    let values=[make(from,15.,ink),make(to,15.,tint)];
    let h=titles[0].size().y.max(titles[1].size().y);
    let body=values[0].size().y.max(values[1].size().y);
    let (area,_)=u.allocate_exact_size(vec2(u.available_width(),h+body+28.),Sense::hover());
    if !u.is_rect_visible(area){return;}
    let p=u.painter();
    for i in 0..2{
        let r=Rect::from_min_size(area.min+vec2(i as f32*(width+36.),0.),vec2(width,area.height()));
        p.rect_filled(r,13,ink.gamma_multiply(0.061));
        p.galley(pos2(r.center().x,r.top()+10.),titles[i].clone(),quiet);
        p.galley(pos2(r.center().x,r.top()+17.+h),values[i].clone(),ink);
    }
    crate::icons::draw(&p,area.center(),19.,quiet,"右箭头");
}

impl App {
    pub fn history_open(&mut self, token: &str, page: usize) {
        if !self.busy.is_empty() {
            return;
        }
        self.history = History::default();
        self.dialog("最近操作");
        let mut req = json!({"action":"history","page":page});
        if !token.is_empty() {
            req["token"] = json!(token);
        }
        self.work_call(req);
    }

    pub fn history_keys(&mut self, c: &Context) {
        if self.ready
            && self.tour == 0
            && self.dialog.kind.is_empty()
            && self.view.is_none()
            && self.compare.is_none()
            && self.slides.is_none()
            && self.busy.is_empty()
            && shortcut(c)
        {
            self.history_open("latest", 0);
        }
    }

    pub fn history_notice(&mut self, c: &Context) {
        let Some(card) = self.history.notice.as_mut() else {
            return;
        };
        let now = Instant::now();
        if self.view.is_some()
            || self.compare.is_some()
            || self.slides.is_some()
            || self.tour != 0
            || !self.dialog.kind.is_empty()
            || !self.busy.is_empty()
            || c.memory(|m| m.is_popup_open(crate::ui::selection_menu_id()))
            || self.until > now
        {
            card.tick(now, true);
            return;
        }
        let inset = if self.collapsed {
            0.
        } else if c.screen_rect().width() > 1100. {
            109.
        } else {
            92.
        };
        let mut open = false;
        let mut focus = false;
        let mut dismiss = false;
        let appear=motion::appear(c,Id::new(("undo card",&card.text)),0.21);
        let r = Area::new("history-notice".into())
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(inset, crate::ui::notice_offset(c,26.,appear)))
            .movable(false)
            .show(c, |u| {
                Frame::popup(u.style())
                    .inner_margin(12)
                    .corner_radius(16.)
                    .show(u, |u| {
                        u.horizontal(|u| {
                            crate::icons::inline(u,"完成",17.,accent(u));
                            let brief: String = card.text.chars().take(25).collect();
                            let brief = if brief != card.text {
                                brief + "…"
                            } else {
                                brief
                            };
                            u.label(brief);
                            let show =
                                u.button(RichText::new("查看并撤销").color(accent(u)).strong());
                            let close = crate::icons::close(u,"关闭提示",27.);
                            open = show.clicked();
                            dismiss = close.clicked();
                            focus = show.has_focus() || close.has_focus();
                        });
                    });
            });
        card.tick(now, focus || r.response.contains_pointer());
        if open {
            let token = card.token.clone();
            self.history_open(&token, 0);
        } else if dismiss || card.left.is_zero() {
            self.history.notice = None;
            c.request_repaint();
        } else if !card.paused {
            c.request_repaint_after(card.left);
        }
    }

    pub fn history_panel(&mut self, u: &mut Ui) {
        let h = &self.history;
        if !h.error.is_empty() {
            u.label(&h.error);
            if u.button("重新查看最近操作").clicked() {
                self.history_open("", 0);
            }
            return;
        }
        let d = &h.data;
        if d.is_null() {
            u.spinner();
            return;
        }
        if d["records"].is_array() {
            let list = arr(&d["records"]);
            if list.is_empty() {
                u.label("还没有整理记录");
                return;
            }
            u.label("最新操作排在前面，按顺序撤销 · 最多 100 条");
            let mut chosen = None;
            for (i, item) in list.iter().enumerate() {
                u.add_space(6.);
                u.horizontal(|u| {
                    u.label(
                        RichText::new(format!(
                            "{}   ·   {}",
                            st(&item["time"]),
                            st(&item["source"])
                        ))
                        .color(crate::ui::muted(u)),
                    );
                    if i == 0 && !st(&item["token"]).starts_with("old-") {
                        u.colored_label(accent(u), "最新 · 可预览撤销");
                    }
                });
                let label = format!("{}   ›", st(&item["title"]));
                if u.push_id(i, |u| {
                    u.add(
                        Button::new(label)
                            .wrap()
                            .min_size(vec2(u.available_width(), 36.)),
                    )
                })
                .inner
                .clicked()
                {
                    chosen = Some(st(&item["token"]));
                }
            }
            if let Some(token) = chosen {
                self.history_open(&token, 0)
            }
            return;
        }
        let meta = &d["meta"];
        let reason = st(&d["reason"]);
        u.spacing_mut().item_spacing.y = 6.;
        let tint=accent(u);
        let quiet=crate::ui::muted(u);
        let back=u.horizontal_wrapped(|u|{
            let back=crate::ui::back_button(u,"返回全部记录").clicked();
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                u.label(RichText::new(format!("{} · {}",st(&meta["time"]),st(&meta["source"]))).size(12.).color(quiet));
            });
            back
        }).inner;
        if back { self.history_open("",0);return; }
        u.add_space(7.);
        let items=arr(&d["items"]);
        let single=items.iter().filter(|x|!st(&x["photo"]).is_empty()).count()==1;
        let lead=if single{items.iter().find(|x|!st(&x["photo"]).is_empty())}else{None};
        let safe=|x:&Value| {
            let id=st(&x["photo"]);
            !id.is_empty()&&!self.docs.contains(&id)&&self.images.versions.get(&id)==Some(&st(&x["version"]))
        };
        let first=lead.filter(|x|safe(x));
        let preview:Vec<bool>=items.iter().map(safe).collect();
        u.horizontal(|u|{
            if let Some(item)=first {
                let (r,_)=u.allocate_exact_size(Vec2::splat(48.),Sense::hover());
                if u.is_rect_visible(r){thumb(u,&mut self.images,&st(&item["photo"]),r,None);}
            }
            u.vertical(|u|{
                u.set_max_width(u.available_width());
                u.add(Label::new(RichText::new(st(&meta["title"])).font(crate::ui::heading(17.))).wrap());
                if let Some(x)=first{u.add(Label::new(RichText::new(st(&x["name"])).size(13.).color(quiet)).wrap());}
            });
        });
        if !reason.is_empty(){u.colored_label(crate::panels::warning_color(u),&reason);}
        let mut extras=vec![];
        for (i,x) in items.iter().enumerate() {
            let values=arr(&x["values"]);
            if values.is_empty() {extras.push(x);continue;}
            u.add_space(6.);
            if !single||st(&x["photo"]).is_empty(){
                u.horizontal(|u|{
                    if preview[i] {
                        let (r,_)=u.allocate_exact_size(Vec2::splat(38.),Sense::hover());
                        if u.is_rect_visible(r){thumb(u,&mut self.images,&st(&x["photo"]),r,None);}
                    }
                    u.add(Label::new(RichText::new(st(&x["name"])).strong()).wrap());
                });
            }
            for value in values{
                let label=st(&value["label"]);
                let before=st(&value["previous"]);
                let after=st(&value["result"]);
                let undo=if reason.is_empty(){"撤销后"}else{"操作前"};
                let recorded=if reason.is_empty(){"当前"}else{"操作后"};
                comparison_row(u,&format!("{recorded}{label}"),&after,undo,&before);
            }
        }
        for x in extras {
            u.add_space(5.);
            let name=st(&x["name"]);
            let detail=st(&x["detail"]);
            if name=="新增相册"&&detail.starts_with("撤销将移除") {
                let names=detail.split_once('\n').map_or("",|(_,s)|s);
                u.add(Label::new(RichText::new(format!("同时移除本次新建的相册「{names}」。")).color(quiet)).wrap());
            }else{
                u.add(Label::new(RichText::new(name).strong()).wrap());
                u.add(Label::new(RichText::new(detail).color(quiet)).wrap());
            }
        }
        if reason.is_empty(){
            u.add_space(5.);
            let effect=st(&d["effect"]);
            u.colored_label(tint,if effect=="将恢复左侧原值，原文件不变"{
                if items.iter().any(|v|v["values"].is_array()){"✓  原照片保留在原位置"}else{"✓  恢复操作前的状态，原照片保留"}
            }else{effect.as_str()});
        }
    }

    pub fn history_footer(&mut self, u: &mut Ui) {
        let d = &self.history.data;
        let token = st(&d["meta"]["token"]);
        if token.is_empty() {
            return;
        }
        let page = n(&d["page"]);
        let reason = st(&d["reason"]);
        let mut go = None;
        u.add_space(6.);
        if page > 0 || flag(&d["more"]) {
            u.horizontal(|u| {
                if page > 0 && u.button("上一页").clicked() {
                    go = Some(page - 1);
                }
                u.label(format!("第 {} 页 · 共 {} 条明细", page + 1, n(&d["total"])));
                if flag(&d["more"]) && u.button("下一页").clicked() {
                    go = Some(page + 1);
                }
            });
        }
        if let Some(page) = go {
            self.history_open(&token, page);
            return;
        }
        u.allocate_ui_with_layout(
            vec2(u.available_width(), 38.),
            Layout::right_to_left(Align::Center),
            |u| {
                if reason.is_empty()
                    && !token.is_empty()
                    && u.add(crate::panels::primary(u,"确认撤销",false))
                        .clicked()
                {
                    self.work_call(json!({"action":"undo","token":token}));
                }
                u.add_space((u.available_width()-92.).max(0.));
                if u.button(if reason.is_empty() {
                    "取消"
                } else {
                    "关闭详情"
                })
                .clicked()
                {
                    self.dialog = Default::default();
                    return;
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_keeps_remaining_time() {
        let start = Instant::now();
        let mut h = History::default();
        h.notify(&json!({"token":"once","title":"test"}));
        let a = h.notice.as_mut().unwrap();
        a.last = start;
        a.tick(start + Duration::from_secs(3), true);
        a.tick(start + Duration::from_secs(33), false);
        assert_eq!(a.left, Duration::from_secs(5));
        a.tick(start + Duration::from_secs(38), false);
        assert!(a.left.is_zero());
    }
    #[test]
    fn history_shortcut_leaves_text_fields_alone() {
        for typing in [false, true] {
            let c = Context::default();
            let mut text = String::new();
            let _ = c.run(RawInput::default(), |c| {
                CentralPanel::default().show(c, |u| {
                    let field = u.text_edit_singleline(&mut text);
                    if typing {
                        field.request_focus();
                    }
                });
            });
            let mut raw = RawInput::default();
            raw.events.push(Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL,
            });
            let _ = c.run(raw, |c| assert_eq!(shortcut(c), !typing));
        }
    }
}
