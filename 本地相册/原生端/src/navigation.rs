use super::*;

#[derive(PartialEq)]
struct Route {
    mode: Mode,
    scope: String,
    album: String,
    folder: String,
    person: String,
    media: Option<String>,
    similar_source: Option<String>,
}
pub struct Page {
    route: Route,
    search: String,
    searching: bool,
    visual: String,
    rank: Option<std::sync::Arc<Vec<String>>>,
    sort: usize,
    top: f32,
    anchor: Option<(String,f32)>,
    singles: bool,
    rule: Value,
    origin: String,
    members: Option<HashSet<String>>,
    kind: usize,
    // Only an explicit detour to similarity results owns the interrupted selection.
    source_selection: Option<(HashSet<String>,Option<String>)>,
}
#[derive(Default)]
pub struct Navigation {
    back: Vec<Page>,
    forward: Vec<Page>,
    pub(super) return_source: bool,
}

// Preferences use stable ids. Labels and positions may change independently.
pub(super) const OPTIONAL: [(&str,&str);14] = [
    ("favorites","个人收藏"),("video","视频"),("documents","疑似证件"),("people","人物"),
    ("visual","画面搜索"),("assistant","AI 助手"),("trash","回收站"),("reference","资料库"),("duplicates","重复与连拍"),
    ("dates","日期修复"),("memories","精选回忆"),("folders","文件夹"),
    ("phone","连接手机"),("help","使用教程"),
];
pub(super) fn read_hidden(v:&Value)->HashSet<String>{
    let Some(list)=v.as_array() else {return HashSet::from(["trash".to_owned()])};
    OPTIONAL.iter().filter(|(id,_)|list.iter().any(|k|k.as_str()==Some(id)))
        .map(|(id,_)|id.to_string()).collect()
}
fn visible(hidden:&HashSet<String>,label:&str)->bool{
    !OPTIONAL.iter().any(|(id,name)|*name==label && hidden.contains(*id))
}
fn allowed(hidden:&HashSet<String>,r:&Route)->bool{
    (r.folder.is_empty()||visible(hidden,"文件夹"))
        && visible(hidden,&r.scope)
        && NAV.iter().all(|(mode,label)|r.mode!=*mode||visible(hidden,label))
}

#[test]
fn optional_routes_preserve_fixed_pages_and_ignore_unknown_ids(){
    assert_eq!(read_hidden(&Value::Null),HashSet::from(["trash".to_owned()]));
    for mask in 0..(1<<OPTIONAL.len()){
        let mut ids=vec!["unknown","all","albums","settings"];
        for (i,(id,_)) in OPTIONAL.iter().enumerate(){if mask&(1<<i)!=0{ids.push(id);}}
        let hidden=read_hidden(&json!(ids));
        for name in ["全部照片","我的相册","相册管理"]{assert!(visible(&hidden,name));}
        for (i,(_,label)) in OPTIONAL.iter().enumerate(){assert_eq!(visible(&hidden,label),mask&(1<<i)==0);}
    }
}

impl App {
    pub(super) fn page_visible(&self,label:&str)->bool{visible(&self.hidden,label)}
    pub(super) fn apply_pages(&mut self,hidden:HashSet<String>){
        if self.hidden==hidden{return;}
        self.previous_pages=Some(std::mem::replace(&mut self.hidden,hidden));
        self.nav.back.retain(|p|allowed(&self.hidden,&p.route));
        self.nav.forward.retain(|p|allowed(&self.hidden,&p.route));
        if !allowed(&self.hidden,&self.route()) { self.go(All); }
        self.save_settings();
        self.say("页面显示已更新，可在相册管理中撤销");
    }

    pub(super) fn show_similar(&mut self, data: &Value) {
        let Some(p) = self.view
            .and_then(|j| self.filtered.get(j))
            .and_then(|&i| self.photos.get(i))
        else { return };
        if self.sample || !self.dialog.kind.is_empty() || data["source"] != p.id
            || data["version"] != p.version {
            return;
        }
        let ids: Vec<_> = arr(&data["matches"]).iter().filter_map(|row| {
            let id = row["id"].as_str()?;
            let version = self.images.versions.get(id)?;
            (row["version"] == *version && !version.is_empty() && id != p.id)
                .then(|| id.to_owned())
        }).collect();
        if ids.is_empty() {
            self.say("没有可用的相似照片，请检查画面索引");
            return;
        }
        if self.nav.back.len() >= 64 {
            self.nav.back.remove(0);
        }
        let source=p.id.clone();
        let mut origin=self.page();
        if self.selecting {
            origin.source_selection=Some((std::mem::take(&mut self.selection),self.anchor_pick.take()));
        }
        self.nav.back.push(origin);
        self.nav.forward.clear();
        self.close_view();
        self.go(Visual);
        self.similar_source=Some(source);
        self.rank = Some(ids.into());
        self.rebuild();
    }
    fn route(&self) -> Route {
        Route {
            mode: self.mode,
            scope: self.work.scope.clone(),
            album: self.album.clone(),
            folder: self.folder.clone(),
            person: self.person.clone(),
            similar_source:self.similar_source.clone(),
            media: self
                .view
                .and_then(|j| self.filtered.get(j))
                .map(|i| self.photos[*i].id.clone()),
        }
    }
    fn page(&self) -> Page {
        Page {
            route: self.route(),
            search: self.search.clone(),
            searching: self.searching,
            visual: self.visual.clone(),
            rank: self.rank.clone(),
            sort: self.sort,
            top: self.layout.top,
            anchor: self.browse_anchor(),
            singles: self.singles,
            rule:self.work.rule.clone(),
            origin:self.work.origin.clone(),
            members:(self.work.rule["mode"]=="查看分组").then(||self.work.members.clone()),
            kind:self.work.filter,
            source_selection:None,
        }
    }
    fn restore_page(&mut self, v: Page) {
        if !allowed(&self.hidden,&v.route){self.go(All);return;}
        self.close_view();
        self.work.clear_scope();
        if matches!(v.rule["mode"].as_str(),Some("重复与连拍"|"精选回忆")) {
            self.work_open(&v.route.scope);
            self.work.filter=v.kind;
        } else {
            self.work.scope=v.route.scope;
            self.work.rule=v.rule;
            self.work.origin=v.origin;
            self.work.members=v.members.unwrap_or_default();
            self.work.reveal=!self.work.scope.is_empty();
        }
        self.mode = v.route.mode;
        self.folder = v.route.folder;
        self.album = v.route.album;
        self.person = v.route.person;
        if !self.person.is_empty() && self.group().is_none() {
            self.person.clear()
        }
        self.search = v.search;
        self.searching = v.searching;
        self.visual = v.visual;
        self.rank = v.rank;
        self.similar_source=v.route.similar_source;
        self.reference=None;
        self.singles = v.singles;
        self.sort = v.sort;
        self.rebuild();
        if let Some((mut selected,anchor))=v.source_selection {
            // Results can remain open across a library refresh. Don't restore stale ids.
            let mut anchor_valid=false;
            for &i in &self.filtered {
                let id=&self.photos[i].id;
                if selected.remove(id){self.selection.insert(id.clone());}
                anchor_valid |= anchor.as_ref()==Some(id);
            }
            self.anchor_pick=anchor.filter(|_|anchor_valid);
            self.selecting=true;
        }
        self.layout.jump = Some(v.top);
        self.layout.top = v.top;
        self.layout.restore = v.anchor;
        if self.mode == Trash {
            self.client.get("trash")
        }
        if let Some(id) = v.route.media {
            if let Some(j) = self.filtered.iter().position(|i| self.photos[*i].id == id) {
                self.open(j, true)
            } else {
                self.say("文件已不在当前相册中")
            }
        }
    }
    fn travel(&mut self, forward: bool, c: &Context) {
        if self.tour > 0 {
            self.turn_guide(forward);
            return;
        }
        if !self.busy.is_empty() {
            return;
        }
        if c.memory(|m| m.any_popup_open()) {
            c.memory_mut(|m| m.close_popup());
            return;
        }
        if !self.dialog.kind.is_empty() {
            if !forward {
                self.dismiss_dialog();
            }
            return;
        }
        if self.sample {
            if !forward {
                self.sample = false;
                self.face = None;
                self.start = None
            }
            return;
        }
        if self.selecting {
            if !forward {
                self.anchor_pick = None;
                self.selecting = false;
                self.selection.clear()
            }
            return;
        }
        if !forward && self.view.is_some() {
            let mut underlying = self.route();
            underlying.media = None;
            if self.nav.back.last().is_some_and(|page| page.route == underlying) {
                self.nav.back.pop();
                self.nav.forward.push(self.page());
                self.leave_viewer();
                return;
            }
        }
        let dest = if forward {
            self.nav.forward.pop()
        } else {
            self.nav.back.pop()
        };
        if let Some(v) = dest {
            let current = self.page();
            if forward {
                self.nav.back.push(current)
            } else {
                self.nav.forward.push(current)
            }
            self.restore_page(v)
        } else if !forward && self.view.is_some() {
            self.leave_viewer()
        }
    }
    pub fn draw_navigable(&mut self, c: &Context) {
        let keyboard=!crate::ui::keyboard_owned(c) && !c.memory(|m|m.any_popup_open())
            && self.dialog.kind.is_empty() && self.tour==0 && self.busy.is_empty();
        let side = if keyboard && crate::ui::shortcut(c,Key::ArrowLeft,Modifiers::ALT) {Some(false)}
        else if keyboard && crate::ui::shortcut(c,Key::ArrowRight,Modifiers::ALT) {Some(true)}
        else { c.input(|i| {
            if i.pointer.button_pressed(PointerButton::Extra1) {
                Some(false)
            } else if i.pointer.button_pressed(PointerButton::Extra2) {
                Some(true)
            } else {
                None
            }
        }) };
        if let Some(fwd) = side.filter(|_| self.compare.is_none() && self.slides.is_none()) {
            if self.enhance.is_some() && self.view.is_some() {
                if !fwd && self.busy.is_empty() { self.enhance=None; }
            } else {
                self.travel(fwd, c);
            }
            c.request_repaint()
        }
        let before = (self.ready
            && self.tour == 0
            && self.dialog.kind.is_empty()
            && c.input(|i| {
                i.pointer.primary_released()
                    || i.key_pressed(Key::Escape)
                    || i.key_pressed(Key::Enter)
            }))
        .then(|| self.page());
        let surface=(self.mode,self.view.is_some(),self.dialog.kind.is_empty());
        self.draw(c);
        // Consume after drawing so Esc cannot also close the restored viewer, and
        // changing routes here cannot push the search twice onto the history stack.
        if std::mem::take(&mut self.nav.return_source) && self.tour==0 && self.busy.is_empty() {
            if let Some(id)=self.similar_source.clone() {
                // Opening a match from the keyboard can leave a preview in front
                // of the source. Skip only entries belonging to this result set.
                let origin=self.nav.back.iter().rposition(|p|p.route.similar_source!=self.similar_source)
                    .filter(|&i|self.nav.back[i].route.media.as_ref()==Some(&id));
                if let Some(i)=origin {
                    self.nav.back.truncate(i+1);
                    self.travel(false,c);
                } else if self.index.contains_key(&id) {
                    self.go(All);
                    if let Some(j)=self.filtered.iter().position(|&i|self.photos[i].id==id) {
                        self.open(j,true);
                    }
                } else {
                    self.say("原图已不在图库中");
                }
                c.request_repaint();
                return;
            }
        }
        // Menus belong to their originating surface. A hidden menu must never
        // keep swallowing arrows or Esc after its owner has disappeared.
        let shelf_gone=(!self.selecting || self.selection.is_empty() || self.tour!=0 || self.mode==Trash)
            && c.memory(|m|m.is_popup_open(crate::ui::selection_menu_id()));
        if shelf_gone || surface!=(self.mode,self.view.is_some(),self.dialog.kind.is_empty()) {
            c.memory_mut(|m|{
                m.close_popup();
                if let Some(id)=m.focused(){m.surrender_focus(id);}
            });
            c.request_repaint();
        } else if c.memory(|m|m.any_popup_open()) && c.input(|i|i.key_pressed(Key::Escape)) {
            c.memory_mut(|m|m.close_popup());
        }
        crate::ui::keyboard_outline(c);
        if let Some(old) = before {
            if self.tour != 0 {
                return;
            }
            let now = self.route();
            if old.route == now || old.route.media.is_some() && now.media.is_some() {
                return;
            }
            if self.nav.back.last().is_some_and(|p| p.route == now)
                && (old.route.media.is_some()
                    || !old.route.album.is_empty() && now.mode == Albums
                    || !old.route.person.is_empty() && now.mode == People)
            {
                self.nav.back.pop();
                self.nav.forward.push(old);
            } else {
                if self.nav.back.len() >= 64 {
                    self.nav.back.remove(0);
                }
                self.nav.back.push(old);
                self.nav.forward.clear();
            }
        }
    }
}
