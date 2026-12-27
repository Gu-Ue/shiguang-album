use super::*;
pub struct Run {
    born: Instant,
    at: Instant,
    stage: u32,
    i: usize,
    values: Vec<u64>,
    pool: Vec<usize>,
    log: Value,
}
impl Run {
    pub fn new() -> Self {
        Self {
            born: Instant::now(),
            at: Instant::now(),
            stage: 0,
            i: 0,
            values: vec![],
            pool: vec![],
            log: json!({}),
        }
    }
    fn phase(&mut self, name: &str) {
        self.values.sort();
        self.log[name] = json!(self.values);
        self.values.clear();
        self.stage += 1;
        self.i = 0;
        self.at = Instant::now();
        let _ = fs::write(base().join("原生端/bench-state.json"), self.log.to_string());
    }
    pub fn layout_input(&self, raw: &mut RawInput) {
        if std::env::args().any(|s|s=="--keys-test") {
            let (key,ctrl)=match self.stage/2 {
                1=>(Key::A,true),2|4|6|9|11|13=>(Key::Escape,false),
                3|10=>(Key::F2,false),5=>(Key::Delete,false),7=>(Key::Enter,false),
                8=>(Key::I,true),12=>(Key::F,true),14=>(Key::N,true),
                _=>return,
            };
            raw.modifiers=if ctrl {Modifiers::CTRL|Modifiers::COMMAND}else{Modifiers::NONE};
            raw.events.push(Event::Key{key,physical_key:None,pressed:self.stage%2==0,repeat:false,modifiers:raw.modifiers});
            return;
        }
        if std::env::args().any(|s| s == "--select-test") {
            let k = self.stage;
            let pos = match k {
                2..=4 => pos2(80., 165.),
                5..=7 => pos2(350., 240.),
                8..=10 => pos2(870., 280.),
                11..=13 => pos2(350., 280.),
                14..=16 => pos2(80., 116.),
                17..=19 => pos2(335., 265.),
                _ => pos2(740., 270.),
            };
            raw.events.push(Event::PointerMoved(pos));
            raw.modifiers.ctrl = matches!(k,8..=10|20..=22);
            raw.modifiers.shift = raw.modifiers.ctrl;
            if k >= 3 && k % 3 != 2 {
                raw.events.push(Event::PointerButton {
                    pos,
                    button: if matches!(k, 6 | 7 | 12 | 13 | 18 | 19) {
                        PointerButton::Secondary
                    } else {
                        PointerButton::Primary
                    },
                    pressed: k % 3 == 0,
                    modifiers: raw.modifiers,
                });
            }
            return;
        }
        if std::env::args().any(|s| s == "--tools-test") {
            if self.i==0 && (16..20).contains(&self.stage) {
                let pos=pos2(92.,404.);
                raw.events.push(Event::PointerMoved(pos));
                raw.events.push(Event::PointerButton {
                    pos,button:PointerButton::Primary,
                    pressed:matches!(self.stage,16|18),modifiers:Modifiers::default(),
                });
            }
            if self.i==1 && (self.stage==14 || self.stage==15) && self.at.elapsed().as_millis()<100 {
                raw.events.push(Event::PointerMoved(pos2(85.,205.)));
                raw.events.push(Event::MouseWheel {
                    unit:MouseWheelUnit::Point,
                    delta:vec2(0.,if self.stage==14 {-420.} else {420.}),
                    modifiers:Modifiers::default(),
                });
            }
            return;
        }
        if std::env::args().any(|s| s == "--nav-test") {
            let pos = match self.stage {
                2..=4 => pos2(80., 165.),
                5..=7 => pos2(350., 210.),
                8..=10 => pos2(340., 270.),
                _ => pos2(110., 72.),
            };
            raw.events.push(Event::PointerMoved(pos));
            let button = match self.stage {
                3 | 4 | 6 | 7 | 9 | 10 => PointerButton::Primary,
                12..=15 => PointerButton::Extra1,
                16..=19 => PointerButton::Extra2,
                _ => return,
            };
            raw.events.push(Event::PointerButton {
                pos,
                button,
                pressed: matches!(self.stage, 3 | 6 | 9 | 12 | 14 | 16 | 18),
                modifiers: Modifiers::default(),
            });
            return;
        }
        if !std::env::args().any(|s| s == "--layout-test") {
            return;
        }
        let pos = pos2(18., 18.);
        let modifiers = Modifiers::default();
        if matches!(self.stage, 2 | 3 | 4 | 6 | 7 | 8) {
            raw.events.push(Event::PointerMoved(pos));
            if !matches!(self.stage, 2 | 6) {
                raw.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: matches!(self.stage, 3 | 7),
                    modifiers,
                });
            }
        }
        if self.stage == 10 {
            raw.modifiers.ctrl = true;
            raw.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., 80.),
                modifiers: raw.modifiers,
            });
        }
    }
    pub fn step(&mut self, a: &mut App, c: &Context) {
        if std::env::args().any(|s|s=="--keys-test") {
            c.request_repaint();
            if !a.ready || a.filtered.is_empty() {return;}
            let pass=match self.stage {
                3=>a.selection.len()==a.filtered.len(),
                5=>{let empty=!a.selecting && a.selection.is_empty();
                    a.selecting=true;a.selection.insert(a.photos[a.filtered[0]].id.clone());empty},
                7=>a.dialog.kind=="重命名" && !a.dialog.text.is_empty(),
                9|13=>a.dialog.kind.is_empty(),
                11=>a.dialog.kind=="移入回收站",
                15=>a.view.is_some(),
                17=>a.details,
                19=>!a.details,
                21=>a.dialog.kind=="重命名",
                23=>{let closed=a.dialog.kind.is_empty();a.close_view();a.finish_selection();closed},
                25=>a.searching && c.wants_keyboard_input(),
                27=>!a.searching,
                29=>a.dialog.kind=="新建相册",
                _=>true,
            };
            if !pass {self.log["failed"]=json!(self.stage);}
            self.stage+=1;
            if self.stage>=30 {
                self.phase("keys");
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }
        c.request_repaint();
        if self.born.elapsed().as_secs() > 80 {
            self.log["timeout"] = json!(self.stage);
            self.phase("aborted");
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if std::env::args().any(|s| s == "--tools-test") {
            if !a.ready || a.work.info.is_null() || a.photos.is_empty() || (self.stage==0 && Instant::now() < a.until){return;}
            if self.i==0 {
                a.dialog=Default::default();
                a.go(All);
                a.theme=if matches!(self.stage,0|1|9|14|15|20|21|24) {2}else{1};
                a.appearance(c);
                c.send_viewport_cmd(ViewportCommand::InnerSize(if matches!(self.stage,0|24) {vec2(1510.,825.)}else{vec2(890.,550.)}));
                match self.stage{
                    2=>{a.dialog("连接手机");a.dialog.phone_tab=1;a.phone=json!({"paired":true,"choices":[["192.168.1.1","WLAN"]]});a.host="192.168.1.1".into();a.phone_at=Instant::now();}
                    3=>a.go(Albums),
                    4=>{a.selecting=true;a.selection.insert(a.photos[0].id.clone());}
                    5=>a.work_open("资料库"),
                    6=>a.dialog("相册管理"),
                    7=>a.work_open("新建相册"),
                    8=>a.work_open("日期修复"),
                    9=>a.work_open("重复与连拍"),
                    10=>a.work_open("精选回忆"),
                    11=>a.work_open("人物修正"),
                    12=>{a.selection.insert(a.photos[0].id.clone());a.work_open("标签与备注");}
                    20..=23=>{
                        a.work_open(["资料库","重复与连拍","日期修复","精选回忆"][(self.stage-20) as usize]);
                        a.work.tip=1;
                    }
                    24=>a.work_open("精选回忆"),
                    13=>{a.selection.insert(a.photos[0].id.clone());a.work_open("导出");}
                    _=>{}
                }
                self.at=Instant::now();self.i=1;return;
            }
            if self.i==1 && self.at.elapsed().as_millis()>450 {
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));self.i=2;return;
            }
            if self.i==2{
                if let Some(im)=c.input(|i|i.events.iter().find_map(|v|if let Event::Screenshot{image,..}=v{Some(image.clone())}else{None})){
                    let r=c.data(|d|d.get_temp::<Rect>(Id::new("help-rect"))).unwrap_or(Rect::NOTHING);
                    let modal=c.data(|d|d.get_temp::<Rect>(Id::new("tool-rect")));
                    let fits=if matches!(self.stage,5|8..=10|20..=24){
                        a.dialog.kind.is_empty() && !a.work.scope.is_empty()
                    }else{a.dialog.kind.is_empty()||modal.is_some_and(|rect|c.screen_rect().contains_rect(rect))};
                    let scroll=c.data(|d|d.get_temp::<(f32,f32)>(Id::new("side-scroll")));
                    self.log[self.stage.to_string()]=json!([r.bottom(),c.screen_rect().bottom(),c.screen_rect().contains_rect(r),c.data(|d|d.get_temp::<bool>(Id::new("folder-visible"))),fits,scroll,a.layout.top]);
                    let bytes: Vec<u8>=im.pixels.iter().flat_map(|p|p.to_array()).collect();
                    let _=image::save_buffer(base().join(format!("原生端/tools-{}.png",self.stage)),&bytes,im.width() as u32,im.height() as u32,image::ColorType::Rgba8);
                    self.i=0;
                    self.stage+=1;
                    if self.stage==25{
                        let _=fs::write(base().join("原生端/tools-test.json"),self.log.to_string());
                        c.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            return;
        }
        if std::env::args().any(|s| s == "--day-test") {
            if !a.ready || a.layout.days.len() < 4 {
                return;
            }
            self.log[self.stage.to_string()] = json!(a.layout.pinned);
            if self.stage >= 8 {
                let _ = fs::write(base().join("原生端/day-test.json"), self.log.to_string());
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            } else {
                let (i, offset) = [
                    (0, 80.),
                    (1, -16.),
                    (1, 5.),
                    (3, 60.),
                    (1, 100.),
                    (1, -23.),
                    (0, 0.),
                    (0, 0.),
                ][self.stage as usize];
                a.layout.jump = Some(a.layout.rows[a.layout.days[i]].2 + offset);
            }
            self.stage += 1;
            return;
        }
        if std::env::args().any(|s| s == "--select-test") {
            if !a.ready {
                return;
            }
            self.log[self.stage.to_string()] = json!([
                a.mode == Albums,
                a.selecting,
                a.selection.len(),
                a.view.is_some()
            ]);
            if self.stage == 23 {
                let _ = fs::write(base().join("原生端/select-test.json"), self.log.to_string());
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            self.stage += 1;
            return;
        }
        if std::env::args().any(|s| s == "--nav-test") {
            if !a.ready {
                return;
            }
            self.log[self.stage.to_string()] =
                json!([a.mode == Albums, !a.album.is_empty(), a.view.is_some()]);
            if self.stage == 20 {
                let _ = fs::write(base().join("原生端/nav-test.json"), self.log.to_string());
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            self.stage += 1;
            return;
        }
        if std::env::args().any(|s| s == "--layout-test") {
            if !a.ready {
                return;
            }
            self.log[self.stage.to_string()] = json!([
                a.collapsed,
                a.layout.width,
                a.layout.cols,
                a.album_width,
                a.density
            ]);
            match self.stage {
                0 => a.go(Albums),
                12 => {
                    let _ = fs::write(base().join("原生端/layout-test.json"), self.log.to_string());
                    c.send_viewport_cmd(ViewportCommand::Close);
                }
                _ => {}
            }
            self.stage += 1;
            return;
        }
        if std::env::args().any(|s| s == "--tour-test") {
            if !a.ready {
                return;
            }
            if self.log.get("end").is_some() {
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            let output = base().join("原生端/tour-test.json");
            if self.stage == 0 {
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(890., 550.)));
                a.go(All);
                a.album = a
                    .albums
                    .iter()
                    .max_by_key(|(_, v)| v.len())
                    .unwrap()
                    .0
                    .clone();
                a.searching = true;
                a.search = "照片".into();
                a.sort = 1;
                a.rebuild();
                a.selecting = true;
                a.selection.insert(a.photos[a.filtered[0]].id.clone());
                a.layout.jump = Some(530.);
                self.stage = 1;
                self.at = Instant::now();
                return;
            }
            if self.at.elapsed().as_millis() < 370 {
                return;
            }
            if self.stage == 1 {
                self.log["start"] = json!([a.filtered.len(), a.layout.top]);
                a.begin_guide();
            } else if a.tour != 0 {
                let step = a.tour;
                self.log[step.to_string()] =
                    json!(a
                        .focus_rect
                        .map(|r| [r.left(), r.top(), r.width(), r.height()]));
                if step <= guide::NEWS || [3, 5, 10, 11, 14, 17, 21].contains(&(step - guide::NEWS)) {
                    if self.i == 0 {
                        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                        self.i = 1;
                        return;
                    }
                    if let Some(im) = c.input(|i| {
                        i.events.iter().find_map(|v| {
                            if let Event::Screenshot { image, .. } = v {
                                Some(image.clone())
                            } else {
                                None
                            }
                        })
                    }) {
                        let bytes: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
                        let _ = image::save_buffer(
                            base().join(format!("原生端/test-tour-{step}.png")),
                            &bytes,
                            im.width() as u32,
                            im.height() as u32,
                            image::ColorType::Rgba8,
                        );
                    } else {
                        return;
                    }
                    self.i = 0;
                }
                a.visit(step + 1);
            } else {
                self.log["end"] = json!([
                    a.filtered.len(),
                    a.layout.top,
                    a.search,
                    a.searching,
                    a.selection.len(),
                    a.selecting,
                    a.sort,
                    !a.album.is_empty()
                ]);
                for (m, label) in [
                    (People, "people"),
                    (Visual, "visual"),
                    (Trash, "trash"),
                    (Albums, "albums"),
                ] {
                    a.go(m);
                    if m == People {
                        a.person = st(&a.groups["groups"][0]["id"]);
                    }
                    if m == Visual {
                        a.visual = "猫".to_owned();
                        a.rank = Some(vec![a.photos[0].id.clone()].into());
                    }
                    a.rebuild();
                    let old = (
                        a.person.clone(),
                        a.visual.clone(),
                        a.rank.clone(),
                        a.filtered.clone(),
                    );
                    a.begin_guide();
                    a.visit(guide::NEWS + 11);
                    a.visit(0);
                    self.log[label] = json!(
                        a.mode == m
                            && old
                                == (
                                    a.person.clone(),
                                    a.visual.clone(),
                                    a.rank.clone(),
                                    a.filtered.clone()
                                )
                            && a.view.is_none()
                    );
                }
                let _ = fs::write(output, self.log.to_string());
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            self.stage += 1;
            self.at = Instant::now();
            return;
        }
        if std::env::args().any(|s| s == "--smoke") {
            if self.born.elapsed().as_secs() > 60 {
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if !a.ready || self.at.elapsed().as_millis() < 450 {
                return;
            }

            match self.stage {
                0 => {
                    a.go(Albums);
                    self.log["albums"] = json!(a.albums.len());
                }
                1 => a.go(People),
                2 => {
                    if a.groups.is_null() {
                        return;
                    }
                    self.log["groups"] = json!(arr(&a.groups["groups"]).len());
                    a.person = st(&a.groups["groups"][0]["id"]);
                    a.rebuild()
                }
                3 => {
                    self.log["person_items"] = json!(a.filtered.len());
                    a.go(Docs);
                    self.log["docs"] = json!(a.filtered.len())
                }
                4 => {
                    a.go(All);
                    a.sort = 2;
                    a.rebuild();
                }
                5 => {
                    self.log["letters"] = json!(a.layout.marks.len());
                    a.search = "Camera".into();
                    a.rebuild()
                }
                6 => {
                    self.log["search"] = json!(a.filtered.len());
                    a.dialog("连接手机");
                    a.phone_cmd("status")
                }
                7 => {
                    if !a.busy.is_empty() {
                        return;
                    }
                    self.log["phone_status"] = json!(a.phone.is_object());
                    a.dialog("相册管理");
                    a.client.get("backup-status")
                }
                8 => {
                    self.log["backup"] = json!(a.backup.is_object());
                    a.dialog = Default::default();
                    a.go(Visual);
                    a.post("visual", json!({"text":"海边"}))
                }
                9 => {
                    if !a.busy.is_empty() {
                        return;
                    }
                    self.log["visual"] = json!(a.rank.as_ref().map(|r| r.len()));
                    a.go(Trash)
                }
                10 => {
                    self.log["trash"] = json!(a.trash.is_array());
                    a.go(All);
                    a.sort = 0;
                    a.rebuild();
                    let j = a
                        .filtered
                        .iter()
                        .position(|&i| {
                            a.photos[i].size > 1800000 && a.photos[i].name.ends_with(".jpg")
                        })
                        .unwrap();
                    a.open(j, true)
                }
                11 => {
                    if !a.images.loaded() && self.at.elapsed().as_secs() < 6 {
                        return;
                    }
                    self.log["fit"] = json!(a.images.loaded());
                    a.zoom = 2.;
                }
                12 => {
                    if !a.images.loaded() && self.at.elapsed().as_secs() < 6 {
                        return;
                    }
                    self.log["zoom"] =
                        json!(a.images.loaded() && a.images.full.starts_with("/media/"));
                    a.close_view();
                    a.go(Videos);
                    self.log["videos"] = json!(a.filtered.len());

                    a.open(0, true)
                }
                13 | 14 => {
                    if self.at.elapsed().as_secs() < 5 {
                        return;
                    }
                    self.log[if self.stage == 13 { "video" } else { "compat" }] =
                        a.movie.as_ref().map(|m|json!({"duration":m.state.length,"position":m.state.position,"compatible":m.compatible()})).unwrap_or(Value::Null);
                    if self.stage == 13 {
                        a.stop_player();

                        a.play(true)
                    } else {
                        a.close_view();
                        a.go(All);
                        a.begin_guide()
                    }
                }
                15 => {
                    if self.at.elapsed().as_secs() < 3 {
                        return;
                    }
                    c.send_viewport_cmd(ViewportCommand::Close);
                }
                _ => {}
            }
            self.stage += 1;
            self.at = Instant::now();
            let _ = fs::write(base().join("原生端/smoke.json"), self.log.to_string());
            return;
        }
        if std::env::args().any(|s| s == "--design") {
            if self.stage == 0 && a.ready {
                if std::env::args().any(|s|s=="--reference-size") {
                    c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1280.,819.)));
                }
                a.theme = 2;
                a.appearance(c);
                self.stage = 1;
                self.at = Instant::now();
            }
            if self.stage > 0 && self.at.elapsed().as_millis() > 700 && Instant::now()>=a.until {
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                self.at = Instant::now();
            }
            if let Some(im) = c.input(|i| {
                i.events.iter().find_map(|v| {
                    if let Event::Screenshot { image, .. } = v {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let bytes: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
                let _ = image::save_buffer(
                    base().join(format!("原生端/ui-{}.png", self.stage)),
                    &bytes,
                    im.width() as u32,
                    im.height() as u32,
                    image::ColorType::Rgba8,
                );
                if std::env::args().any(|s| s == "--dialogs") {
                    self.stage += 1;
                    a.dialog = Default::default();
                    a.theme = 1;
                    a.appearance(c);
                    if self.stage == 2 {
                        c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(890., 550.)));
                    }
                    match self.stage {
                        2 => {}
                        3 => {
                            a.selection.insert(a.photos[0].id.clone());
                            a.dialog("移动到文件夹");
                        }
                        4 => a.dialog("相册管理"),
                        5 => a.dialog("连接手机"),
                        6 => a.dialog("添加到人物"),
                        7 => a.dialog("移入回收站"),
                        8 => {
                            a.go(All);
                            if let Some(j) = a.filtered.iter().position(|i| {
                                !a.photos[*i].video && a.photos[*i].name.starts_with("IMG")
                            }) {
                                a.open(j, true);
                            }
                        }
                        9 => {
                            a.sample = true;
                        }
                        _ => c.send_viewport_cmd(ViewportCommand::Close),
                    }
                } else if self.stage == 1 {
                    a.theme = 1;
                    a.appearance(c);
                    if !std::env::args().any(|s|s=="--reference-size"){c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(930., 620.)));}
                    self.stage = 2
                } else {
                    c.send_viewport_cmd(ViewportCommand::Close)
                }
            }
            if self.born.elapsed().as_secs() > 30 {
                c.send_viewport_cmd(ViewportCommand::Close)
            }
            return;
        }
        let elapsed = self.at.elapsed().as_millis() as u64;
        match self.stage {
            0 => {
                if a.ready && a.images.count() > 0 {
                    self.log["items"] = json!(a.photos.len());
                    self.log["size"] = json!([c.screen_rect().width(), c.screen_rect().height()]);
                    self.log["first"] = json!(elapsed);
                    self.pool = a
                        .filtered
                        .iter()
                        .enumerate()
                        .filter_map(|(j, &i)| {
                            let p = &a.photos[i];
                            (!p.video
                                && p.size > 1800000
                                && p.name.to_lowercase().ends_with(".jpg"))
                            .then_some(j)
                        })
                        .take(12)
                        .collect();
                    if self.pool.is_empty() {
                        c.send_viewport_cmd(ViewportCommand::Close);
                        return;
                    }
                    self.phase("ready");
                }
            }
            1 => {
                if elapsed > 2200 {
                    self.log["textures"] = json!(a.images.count());
                    self.phase("grid")
                }
            }
            2 => {
                if self.i > 0 {
                    self.values.push(elapsed)
                }
                self.i += 1;
                a.layout.jump = Some(self.i as f32 * 38.);
                self.at = Instant::now();
                if self.i > 90 {
                    self.phase("scroll")
                }
            }
            3 => {
                if elapsed >= 130 {
                    let t = Instant::now();
                    a.go(if self.i.is_multiple_of(2) {
                        Videos
                    } else {
                        All
                    });
                    a.arrange(a.layout.width.max(c.screen_rect().width() - 319.));
                    self.values.push(t.elapsed().as_micros() as u64);
                    self.at = Instant::now();
                    self.i += 1;
                    if self.i >= 12 {
                        self.phase("switch_us")
                    }
                }
            }
            4 => {
                if elapsed >= 550 {
                    a.open(self.pool[0], true);
                    self.phase("before_open")
                }
            }
            5 => {
                if a.images.loaded() || elapsed > 4000 {
                    self.values.push(elapsed);
                    self.i += 1;
                    if self.i == self.pool.len() {
                        a.close_view();
                        self.phase("photos")
                    } else {
                        a.open(self.pool[self.i], true);
                        self.at = Instant::now()
                    }
                }
            }
            6 if elapsed >= 2400 => {
                self.log["cached"] = json!(a.images.count());
                self.phase("idle");
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => {}
        }
    }
}
