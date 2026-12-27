use super::*;
// Keep the spotlight visible without moving a card that already fits.
fn guide_position(screen: Rect, target: Option<Rect>, size: Vec2) -> Pos2 {
    let center = screen.center();
    let Some(target) = target else { return center };
    let safe = screen.shrink2(0.5 * size + Vec2::splat(10.));
    if !safe.is_positive() {
        return center;
    }
    let blocked = target.expand2(0.5 * size + Vec2::splat(12.));
    if !blocked.contains(center) {
        return center;
    }
    [
        pos2(center.x, blocked.bottom()),
        pos2(center.x, blocked.top()),
        pos2(blocked.left(), center.y),
        pos2(blocked.right(), center.y),
    ].into_iter().filter(|p| safe.contains(*p))
        .min_by(|a, b| a.distance_sq(center).total_cmp(&b.distance_sq(center)))
        .unwrap_or(center)
}

pub struct Saved {
    mode: Mode,
    album: String,
    folder: String,
    person: String,
    search: String,
    searching: bool,
    visual: String,
    rank: Option<std::sync::Arc<Vec<String>>>,
    work: (String,Value,String,usize),
    sort: usize,
    selecting: bool,
    selection: HashSet<String>,
    anchor: Option<String>,
    top: f32,
}
type Step = (&'static str, &'static str, &'static str);
pub(super) const NEWS: usize = 15;
const STEPS:&[Step]=&[
("个人收藏","给喜欢的照片点颗心","看大图时按 F 或点爱心，再点侧栏「个人收藏」就能找到。再按一次 F 可取消收藏。电脑和手机的收藏各自保存，原件不变。"),
("并排比较","从连拍里挑一张","点「选择」，勾选至少两张有预览的照片，按 C 或点「并排比较」。视频不参与。这里的勾选只作演示，退出教程会恢复原来的选择。"),
("并排比较","固定左图，换右图","滚轮缩放，拖动同步看细节，按 0 还原。选了三张或更多时，按左右键换右图。按 1 收藏左图，按 2 收藏右图。按 Esc 返回，仍保留勾选。"),
("查找相似照片","用一张照片找另一张","打开照片，在「详情」里点「查找相似照片」。结果按画面相似度排列。若没有结果，请等电脑完成画面分析。"),
("往年今日","重温往年的今天","点「搜索 → 筛选 → 往年今日」，或在搜索框输入这四个字，找出往年同月同日拍摄的照片。还可以加空格和文件夹名缩小范围。"),
("使用教程","在手机上接着学","在手机「管理 → 使用教程」里看手势。大图上双指往里捏，先还原，再捏小松手回网格。上滑看详情，按住底片条左右拖动可以快速翻片。"),
("组合筛选","把搜索条件叠起来","点「搜索」，输入地点，打开「筛选」，再点「仅照片」「已收藏」「近7天」。用「保存智能相册」保留条件。要搜截图中的字，先在「资料库」点「识别图片文字」。"),
("幻灯片","为一段回忆按下播放","点「幻灯片」或按 F5。有勾选时只播放所选照片，跳过视频和疑似证件。按日期排列时可点「选择 → 选这天」一次选好。点击画面或按空格暂停、继续，方向键切换，Esc 返回。"),
("资料库","找截图和文档","按来源和文件名自动分类。选「识别图片文字」后可搜图里的字。每个整理栏目都有「使用教程」，可边看边操作。"),
("重复与连拍","找出可以整理的照片","进入后自动比对文件和画面，推荐保留项。点缩略图改选，检查后再确认清理。连拍只比较，不自动删除。"),
("日期修复","补回正确的日期","自动列出缺少拍摄时间的照片。筛选微信或 QQ，选片后点「改日期」。原文件不变，操作可撤销。"),
("精选回忆","从一次活动里挑照片","按左右方向键换照片，上下方向键换组。点「精选成册」保存，或在回忆设置中排除时间段。"),
("AI 助手","先找，再筛，最后成册","在侧栏打开「AI 助手」，试试“找海边日落”，再说“只看去年，保留 12 张”。点「收起」可隐藏右侧候选。工具结果可仅在本机查看，打开「本次对话不再提醒」后沿用选择。铅笔重发会替换这条消息及后续回复。生成时可写下一条，切页也会继续。"),
("AI 助手","连接模型与复核人物","打开右上角连接设置，点「测试连接」只查询模型列表。发送文字或小图可能计费。发图时可打开「本次对话不再提醒」，在「模型连接」里可恢复提醒。用「本机选片」输入“人物列表”，再输入“复核人物 人物1”。人物改归须核对草稿。"),
("全部照片","让旧照更干净","照片大图点「画质增强」。截图可选 C 或 B，旧照选「旧照保真」。先看局部再预览整图，确认保存后可随时切回原图。增强版保存在电脑，尚未纳入备份。"),
("全部照片","从这里开始","这里汇总各个文件夹的照片和视频。教程会切换页面做演示，退出后回到刚才的位置。点左上图标收放侧栏，点「资料库」旁的漏斗，在「页面显示」中打开需要的入口，点「保存」。Ctrl+F 搜索，Ctrl+A 全选，Esc 退出选择，单选后 F2 改文件名。"),
("我的相册","从封面进入相册","按 Ctrl+N 或点「新建相册」创建虚拟相册，选照片后点「加入相册」。鼠标移到相册名或封面按 F2 改名。有「成册建议」时，点开看底片，点「去选片」再调整，关闭后保留建议。"),
("文件夹","只看一个来源","展开「文件夹」，选择手机、杭州或长隆等目录。这里会包含子目录。想换回整个图库，点「全部照片」。"),
("全部照片","按日期浏览","新照片排在前面，日期和地点停在上方，滚到下一天时自动替换。有可靠地点时，日期旁会显示地点。也可以在「视图」中改为从旧到新。"),
("索引","快速跳到某一年","鼠标靠近照片右侧时浮出月份和缩略图。拖动圆点跳转月份，移开后自动隐藏。"),
("视图","调节缩略图和外观","在「视图」切换大小拼贴、等高变宽、瀑布流或规则网格。时间线和相册内页分别记住选择。可显示完整照片、调整外观，或用 Ctrl 加滚轮改变缩略图大小。"),
("索引","按文件名找照片","在「视图」选择「按文件名」，右侧只列出实际出现的首字符。点击字母、数字或 # 跳转。切回时间顺序就能重新看到日期。"),
("筛选","组合搜索","点击右上角「搜索」。输入文件名、日期、文件夹或类型，例如「长隆 视频」。空格分开的条件需要同时满足，点「清除」重置。"),
("画面搜索","按画面内容查找","打开「画面搜索」，可以用自然语言描述想找的内容。也可以先进入一个相册，点「在这里搜画面」缩小范围。"),
("描述","试试描述一张照片","输入「海边日落」「猫」或「多人合照」，按回车。结果按相似程度排列。新导入照片要等本机分析完成才能搜到。"),
("预览","翻页、缩放和收藏","单击照片隐藏全部控件，再点恢复。双击缩放，左右键翻页，滚轮放大后可拖动。底片右下角有播放标记的是视频。点底部「旋转」或「镜像」仅改变查看方向，点百分比还原。按 F 或点爱心收藏。在视频播放时，F 用于切换全屏。"),
("打开并选中文件","定位电脑原件","点击「打开并选中文件」，在资源管理器里定位到原件。在「详情 → 信息」查看日期和大小。「文件」里能复制路径和永久 ID。"),
("框选人脸","补上漏识别的人","点击右上角「更多 → 框选人脸」，拖动框住整张脸，再点「创建人物」输入名字。同名时留意合并提示。分组不会移动原文件。"),
("添加到人物","一张合照，多个人物","点「添加到人物」，按名字搜索或选择头像，可同时勾选多人，最后确认归组。已有的人物分组也会保留。"),
("人物","修正人物分组","点名字或悬停按 F2 改名，回车保存。右上角点「选择」或右键多选，在底部改名、合并或删除。合并时选定要保留的人物。删除分组保留原照片。点「人物操作记录」展开侧栏，点较早记录可预览。撤销从最新一次开始。找不到头像时打开「包含单张分组」。"),
("选择","一次整理多张照片","右键或 Ctrl 点起点，Shift 点终点连选，Ctrl + Shift 追加一段。按 F 收藏或取消收藏，成功后退出选择。选好至少两张照片后，按 C 并排比较。方向键更换右图，1 和 2 分别收藏左右照片。"),
("批量","分组与移动的区别","勾选后在底部点「加入相册」可保留原位置。「更多」里可改日期、导出或移动文件。「移动到文件夹」会改变电脑原件的位置。"),
("视频","播放打不开的视频","视频默认静音，点「开启声音」可开声。在「视图」中选择独立窗口或相册内播放。遇到黑屏可点「兼容播放」，转换时可取消，退出会清理临时文件。"),
("疑似证件","检查重要资料","疑似证件默认用人像图标遮挡缩略图，点开大图可查看。点「视图 → 遮挡疑似证件缩略图」可切换。自动识别可能漏掉证件，遮挡也不等于加密。"),
("连接手机","无线查看原图","首次开启只读连接后，在手机输入电脑地址和配对码。异地时两端接入同一 Tailscale 网络，选择「Tailscale 异地连接」。换地址无需重新配对。在「手机唤起」开启待命后，已配对手机可按需启动后台。手机用流量时，两端连接 Tailscale 后可只读访问。"),
("连接手机","Wi-Fi 备份和数据线同步","点「Wi-Fi 备份」开启 30 分钟接收，再在手机「管理」点「Wi-Fi 增量备份」。在这里允许手机同步相册，或授权单台手机使用助手和画质增强。要连线导入原件和更新预览，选「数据线同步」。"),
("相册管理","扫描和恢复文件","「跨设备删除同步」单独核对手机和 U 盘，手机端长按可预览，U 盘确认后永久删除。打开「相册回收站」，点网格里的缩略图查看大图和原位置，左右键切换。视频显示封面。找回时点「恢复原位置」并确认。请在 30 天内恢复，过期会永久删除。"),
("相册管理","备份与恢复","在「备份与恢复」另存恢复密钥，接入已登记的 U 盘后备份原件与整理记录。密钥和盘分开保管。这里还可以制作加密异地副本。")
];
const CHAPTERS: [(&str, usize); 6] = [
    ("新版", 1),
    ("浏览", NEWS + 1),
    ("搜索", NEWS + 8),
    ("看图", NEWS + 11),
    ("整理", NEWS + 15),
    ("设备", NEWS + 20),
];
impl App {
    pub fn mark(&mut self, key: &str, rect: Rect) {
        if self.tour > 0 && STEPS[self.tour - 1].0 == key {
            self.focus_rect = Some(rect);
        }
    }
    fn guide_steps(&self)->Vec<usize>{
        STEPS.iter().enumerate().filter_map(|(i,(key,_,_))|{
            let label=match *key {"描述"=>"画面搜索",other=>other};
            self.page_visible(label).then_some(i+1)
        }).collect()
    }
    pub fn begin_guide(&mut self) {
        if !self.page_visible("使用教程"){return;}
        if !self.ready || !self.busy.is_empty() {
            self.say("请等当前操作完成后再打开教程");
            return;
        }
        self.saved = Some(Saved {
            mode: self.mode,
            album: self.album.clone(),
            folder: self.folder.clone(),
            person: self.person.clone(),
            search: self.search.clone(),
            searching: self.searching,
            visual: self.visual.clone(),
            rank: self.rank.take(),
            work: (std::mem::take(&mut self.work.scope),self.work.rule.take(),self.work.origin.clone(),self.work.tip),
            sort: self.sort,
            selecting: self.selecting,
            selection: std::mem::take(&mut self.selection),
            anchor: self.anchor_pick.take(),
            top: self.layout.top,
        });
        self.visit(1);
    }
    pub fn visit(&mut self, step: usize) {
        let order=self.guide_steps();
        let step=if step==0 {0} else if step<self.tour {
            order.iter().copied().rev().find(|&x|x<=step).unwrap_or(self.tour)
        }else{order.iter().copied().find(|&x|x>=step).unwrap_or(0)};
        let page = step.saturating_sub(NEWS);
        if self.view.is_some() && (11..=14).contains(&page) {
            self.details = false;
            self.tour = step;
            self.focus_rect = None;
            return;
        }
        if self.view.is_some() {
            self.close_view()
        }
        self.focus_rect = None;
        if step == 0 || step > STEPS.len() {
            self.tour = 0;
            if let Some(v) = self.saved.take() {
                self.mode = v.mode;
                self.album = v.album;
                self.folder = v.folder;
                self.person = v.person;
                self.search = v.search;
                self.searching = v.searching;
                self.visual = v.visual;
                self.rank = v.rank;
                (self.work.scope,self.work.rule,self.work.origin,self.work.tip)=v.work;
                if self.work.grouped(){self.request_groups(false);}
                self.sort = v.sort;
                self.rebuild();
                self.selecting = v.selecting;
                self.selection = v.selection;
                self.anchor_pick = v.anchor;
                self.selection.retain(|id| self.index.contains_key(id));
                self.layout.jump =
                    if self.mode == Albums || self.mode == People && self.person.is_empty() {
                        None
                    } else {
                        Some(v.top)
                    };
            }
            return;
        }
        self.tour = step;
        self.sort = if page == 7 { 2 } else { 0 };
        self.go(match page {
            0 if step == 1 && !self.favorites.is_empty() => Favorites,
            2 => Albums,

            9 | 10 => Visual,
            15 => People,
            18 => Videos,
            _ => All,
        });
        match (page, step) {
            (0, 2 | 3) => {
                self.selecting = true;
                self.selection = self.filtered.iter().map(|i| &self.photos[*i])
                    .filter(|p| !p.video && !p.version.is_empty() && !self.docs.contains(&p.id))
                    .take(3).map(|p| p.id.clone()).collect();
            }
            (0, 5) | (0, 7) | (8, _) => self.searching = true,
            (0, 4) | (11..=14, _) => {
                if let Some(j) = self.filtered.iter().position(|i| {
                    !self.photos[*i].video && !self.docs.contains(&self.photos[*i].id)
                }) {
                    self.open(j, true);
                    self.details = step == 4;
                }
            }
            (17, _) => {
                self.selecting = true;
                if let Some(i) = self.filtered.iter().find(|i| !self.photos[**i].video) {
                    self.selection.insert(self.photos[*i].id.clone());
                }
            }
            _ => {}
        }
    }
    pub fn guide(&mut self, c: &Context) {
        let i = self.tour;
        let (key, title, body) = STEPS[i - 1];
        let body=if !self.page_visible("资料库")&&key=="组合筛选" {
            "点「搜索」组合地点、照片类型与收藏状态。可将条件保存为智能相册。"
        }else{body};
        let order=self.guide_steps();
        let pos=order.partition_point(|&k|k<=i);
        let screen = c.screen_rect();
        let target = self
            .focus_rect
            .map(|r| r.expand(3.).intersect(screen))
            .filter(|r| r.is_positive());
        let painter = c.layer_painter(LayerId::new(Order::Middle, Id::new("guide-shade")));
        // Shared edges in one mesh avoid hairline seams at fractional scaling.
        let mut veil = Mesh::default();
        let mut shade = |r: Rect| {
            if r.is_positive() {
                veil.add_colored_rect(r, Color32::from_black_alpha(150));
            }
        };
        if let Some(r) = target {
            shade(Rect::from_min_max(
                screen.min,
                pos2(screen.right(), r.top()),
            ));
            shade(Rect::from_min_max(
                pos2(screen.left(), r.bottom()),
                screen.max,
            ));
            shade(Rect::from_min_max(
                pos2(screen.left(), r.top()),
                r.left_bottom(),
            ));
            shade(Rect::from_min_max(
                r.right_top(),
                pos2(screen.right(), r.bottom()),
            ));
        } else {
            shade(screen);
        }
        painter.add(veil);
        if let Some(r) = target {
            painter.rect_stroke(
                r,
                8,
                Stroke::new(2_f32, if self.frost {Color32::WHITE} else if self.aurora {Color32::from_rgb(153,162,255)} else {Color32::from_rgb(100, 204, 166)}),
                StrokeKind::Outside,
            );
        }
        let id = Id::new("guide");
        let size = c.memory(|m| m.area_rect(id)).map_or(vec2(468., 300.), |r| r.size());
        let offset = guide_position(screen, target, size) - screen.center();
        let mut go = i;
        let alpha=motion::enter(c,id.with("entry"));
        let result = Modal::new(id)
            .area(Modal::default_area(id).anchor(Align2::CENTER_CENTER, offset))
            .frame(Frame::window(&c.style()).inner_margin(22).multiply_with_opacity(alpha))
            .backdrop_color(Color32::TRANSPARENT)
            .show(c, |u| {
                u.multiply_opacity(alpha);
                u.set_width(422.);
                u.spacing_mut().item_spacing = vec2(7., 12.);
                crate::ui::toolbar(u, |u| {
                    u.weak(format!("使用教程    {pos} / {}", order.len()));
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        if u.button("退出教程").clicked() {
                            go = 0
                        }
                        if self.guide_video && u.button("播放演示").clicked() {
                            self.post("guide-video", json!({}));
                            go = 0
                        }
                    });
                });
                u.add(ProgressBar::new(pos as f32 / order.len() as f32).desired_height(4.));
                u.horizontal(|u| {
                    u.spacing_mut().button_padding = vec2(8., 5.);
                    let active = CHAPTERS.iter().rposition(|(_, n)| *n <= i).unwrap();
                    for (j, (name, step)) in CHAPTERS.iter().enumerate() {
                        let end=CHAPTERS.get(j+1).map_or(STEPS.len()+1,|x|x.1);
                        let Some(&first)=order.iter().find(|&&x|x>=*step&&x<end) else {continue};
                        if u.selectable_label(j == active, *name).clicked() {
                            go = first
                        }
                    }
                });
                crate::ui::title(u, title);
                u.allocate_ui(vec2(422., 72.), |u| {
                    u.label(body);
                    if target.is_none()
                        && matches!(
                            key,
                            "并排比较" | "查找相似照片" | "索引" | "预览" | "打开并选中文件" | "添加到人物" | "框选人脸"
                        )
                    {
                        u.weak("暂无可演示的照片，可继续下一步。");
                    }
                });
                crate::ui::toolbar(u, |u| {
                    if u.add_enabled(pos > 1, Button::new("上一步")).clicked() {
                        go = i - 1
                    }
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        if super::panels::action(
                            u,
                            if pos == order.len() {
                                "完成"
                            } else {
                                "下一步"
                            },
                        ) {
                            go = i + 1
                        }
                    });
                });
            });
        if self.bench.is_some() && std::env::args().any(|s| s == "--tour-test") {
            if let Some(r) = target {
                if r.intersects(result.response.rect) {
                    self.focus_rect = None
                }
            }
        }
        if result.should_close() {
            go = 0
        } else if c.input(|x| x.key_pressed(Key::ArrowRight)) {
            go = i + 1
        } else if i > 1 && c.input(|x| x.key_pressed(Key::ArrowLeft)) {
            go = i - 1
        }
        if go != i {
            self.visit(go);
            c.request_repaint()
        }
    }
}

#[cfg(test)]
mod positioning_tests {
    use super::*;

    #[test]
    fn guide_avoids_filters_above_and_actions_below() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(890., 550.));
        let size = vec2(468., 300.);
        for y in [105., 150., 384., 460.] {
            let target = Rect::from_min_size(pos2(202., y), vec2(645., 38.));
            let card = Rect::from_center_size(guide_position(window, Some(target), size), size);
            assert!(window.contains_rect(card));
            assert!(!target.intersects(card));
        }
        let side = Rect::from_min_size(pos2(12., 92.), vec2(158., 420.));
        assert_eq!(guide_position(window, Some(side), size), window.center());
        assert_eq!(guide_position(window, None, size), window.center());
    }
}
