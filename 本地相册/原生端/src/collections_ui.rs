use super::*;
use crate::ui::{accent, album_label, shortcut};

impl App {
    pub(super) fn album_alias<'a>(&'a self, key: &'a str) -> &'a str {
        self.album_aliases
            .get(key)
            .map(String::as_str)
            .unwrap_or_else(|| album_label(key))
    }
    pub(super) fn album_rename(&mut self, kind: &str, key: &str) {
        self.dialog("相册改名");
        self.dialog.ids.clear();
        self.dialog.choice = kind.into();
        self.dialog.extra = key.into();
        self.dialog.text = if kind == "folder" {
            self.album_alias(key).into()
        } else {
            key.into()
        };
    }
    pub(super) fn scope_album(&self) -> Option<&'static str> {
        if !self.album.is_empty() {
            return Some("folder");
        }
        let name = &self.work.scope;
        if name.is_empty() {
            return None;
        }
        if self.work.rule["album"] == *name && self.work.rule.as_object()?.len() == 1 {
            Some("book")
        } else if self.work.info["smart"].get(name) == Some(&self.work.rule) {
            Some("smart")
        } else {
            None
        }
    }
    pub(super) fn rename_scope(&mut self) {
        if let Some(kind) = self.scope_album() {
            let name = if kind == "folder" {
                self.album.clone()
            } else {
                self.work.scope.clone()
            };
            self.album_rename(kind, &name);
        }
    }
    pub(super) fn rename_group(&mut self, gid: &str) {
        let Some(g) = arr(&self.groups["groups"]).iter().find(|g| g["id"] == gid) else {
            return;
        };
        let name = st(&g["name"]);
        self.dialog("修改名字");
        self.dialog.choice = gid.into();
        self.dialog.extra = st(&self.groups["revision"]);
        self.dialog.text = name;
    }
    pub(super) fn visible_person(&self, g: &Value, q: &str) -> bool {
        let name = st(&g["name"]);
        (self.singles || arr(&g["ids"]).len() > 1 || flag(&g["edited"]) || !name.is_empty())
            && (if name.is_empty() { "未命名" } else { &name })
                .to_lowercase()
                .contains(q)
    }
    pub(super) fn collection_keys(&mut self, c: &Context) {
        let key = |k| shortcut(c, k, Modifiers::NONE);
        if self.mode == Albums && key(Key::F2) && !self.selection.is_empty() {
            let mut names = self
                .selection
                .iter()
                .filter_map(|id| self.index.get(id))
                .map(|&i| &self.photos[i].album);
            if let Some(first) = names.next() {
                if names.all(|n| n == first) {
                    motion::key_hint(c,"F2");self.album_rename("folder", &first.clone());
                } else {
                    self.say("请选择一本相册再改名");
                }
            }
        }
        if self.mode != People || !self.person.is_empty() {
            return;
        }
        if key(Key::Escape) && self.picking_people {
            c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            self.picking_people = false;
            self.picked_people.clear();
        } else if shortcut(c, Key::A, Modifiers::CTRL) {
            let q = self.search.to_lowercase();
            self.picking_people = true;
            self.picked_people = arr(&self.groups["groups"])
                .iter()
                .filter(|g| self.visible_person(g, &q))
                .map(|g| st(&g["id"]))
                .collect();
        } else if key(Key::F2) {
            if self.picked_people.len() == 1 {
                motion::key_hint(c,"F2");self.rename_group(&self.picked_people[0].clone())
            } else if !self.picked_people.is_empty() {
                self.say("请选择一个人物再改名");
            }
        } else if key(Key::Delete) && !self.picked_people.is_empty() {
            self.people_batch(false);
        }
    }
    pub(super) fn people_toolbar(&mut self, u: &mut Ui) {
        let n = self.picked_people.len();
        u.colored_label(accent(u), format!("已选 {n} 人"));
        if u.button("全选").clicked() {
            let q=self.search.to_lowercase();
            self.picked_people=arr(&self.groups["groups"]).iter()
                .filter(|g|self.visible_person(g,&q)).map(|g|st(&g["id"])).collect();
            return;
        }
        if u.button("清空").clicked() {self.picked_people.clear();return;}
        if u.add_enabled(n == 1, Button::new("改名"))
            .on_hover_text("F2")
            .clicked()
        {
            self.rename_group(&self.picked_people[0].clone());
        }
        if u.add_enabled(n > 1, Button::new("合并…")).clicked() {
            self.people_batch(true);
        }
        if u.add_enabled(n > 0, Button::new("删除分组…")).clicked() {
            self.people_batch(false);
        }
    }
    fn people_batch(&mut self, merge: bool) {
        self.dialog(if merge {
            "合并人物分组"
        } else {
            "删除所选分组"
        });
        self.dialog.targets = self.picked_people.iter().cloned().collect();
        self.dialog.choice = self.picked_people[0].clone();
        self.dialog.extra = st(&self.groups["revision"]);
        self.dialog.ids = arr(&self.groups["groups"])
            .iter()
            .filter(|g| self.dialog.targets.contains(&st(&g["id"])))
            .flat_map(|g| arr(&g["ids"]).iter().map(st))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
    }
}
