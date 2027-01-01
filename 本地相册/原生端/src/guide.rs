use super::*;
// Choose the nearest edge that fits. The same geometry drives placement and the tip.
const GAP: f32 = 20.;
fn guide_position(screen: Rect, focus: Option<Rect>, size: Vec2) -> Option<Rect> {
    let safe = screen.shrink(12.);
    let r = focus?;
    if size.x > safe.width() || size.y > safe.height() {
        return None;
    }
    let x = (r.center().x - size.x / 2.).clamp(safe.left(), safe.right() - size.x);
    let y = (r.center().y - size.y / 2.).clamp(safe.top(), safe.bottom() - size.y);
    let vertical = [pos2(x, r.bottom() + GAP), pos2(x, r.top() - GAP - size.y)];
    let side = [pos2(r.right() + GAP, y), pos2(r.left() - GAP - size.x, y)];
    let (first, second) =
        if r.height() > r.width() || r.left() < screen.left() + 35. && r.width() < 220. {
            (side, vertical)
        } else {
            (vertical, side)
        };
    first
        .into_iter()
        .chain(second)
        .map(|p| Rect::from_min_size(p, size))
        .find(|c| safe.contains_rect(*c))
}
fn pointer(card: Rect, r: Rect) -> Vec<Pos2> {
    let center = r.center();
    if card.top() >= r.bottom() || card.bottom() <= r.top() {
        let below = card.top() >= r.bottom();
        let x = center.x.clamp(card.left() + 28., card.right() - 28.);
        let y = if below {
            card.top() + 1.
        } else {
            card.bottom() - 1.
        };
        vec![
            pos2(x - 10., y),
            pos2(center.x, if below { r.bottom() + 5. } else { r.top() - 5. }),
            pos2(x + 10., y),
        ]
    } else {
        let right = card.left() >= r.right();
        let y = center.y.clamp(card.top() + 28., card.bottom() - 28.);
        let x = if right {
            card.left() + 1.
        } else {
            card.right() - 1.
        };
        vec![
            pos2(x, y - 10.),
            pos2(if right { r.right() + 5. } else { r.left() - 5. }, center.y),
            pos2(x, y + 10.),
        ]
    }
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
    similar_source: Option<String>,
    work: (String, Value, String, usize),
    sort: usize,
    selecting: bool,
    selection: HashSet<String>,
    anchor: Option<String>,
    top: f32,
}
type Step = (&'static str, &'static str, &'static str);
pub(super) const NEWS: usize = 15;
const STEPS:&[Step]=&[
("个人收藏","收藏喜欢的照片","看大图时按 F 或点右上角爱心。到「个人收藏」找回照片。再次按 F 取消收藏，电脑和手机各自保存收藏。"),
("并排比较","选两张照片比较","右键第一张，再点第二张。按 C 或点底部的比较图标。需要两张有预览的照片，视频不参与。"),
("并排比较","放大看细节","在比较页滚轮缩放，拖动画面，按 0 还原。选了三张以上时，用左右键换右图。按 1 或 2 分别收藏左图或右图，Esc 返回。"),
("查找相似照片","用照片找照片","打开大图，按 Ctrl+I，切到「操作」，点「查找相似照片」。没有结果时，先到「画面搜索」查看分析进度。"),
("往年今日","看往年的今天","点搜索框旁的漏斗图标「筛选」，再选「往年今日」。它会找出往年同月同日的照片，空白表示当天没有匹配项。"),
("使用教程","在手机上接着学","大图上滑看详情，按住底片左右拖动换片。放大后双指向内捏合还原，再收拢松手回网格。更多手势见手机「管理 → 使用教程」。"),
("组合筛选","把筛选存成相册","输入地点，在「筛选」里选「仅照片」「已收藏」。点「保存智能相册」，起名并保存。以后符合条件的照片会自动出现。"),
("幻灯片","播放幻灯片","先打开想看的照片集合，按 F5 开始。单击照片或按空格暂停，再次操作继续，按 Esc 退出。"),
("资料库","找截图里的字","进入「资料库」，点「识别图片文字」。处理完成后点「搜索文字」，输入截图里的词。识别在本机完成，受保护的证件会跳过。"),
("重复与连拍","挑出重复照片","在「重复与连拍」区分完全相同、画面相近和连续拍摄。比较后点选要保留的照片。清理前再次核对，连拍组只供挑选。"),
("日期修复","补上拍摄日期","在「日期修复」选中同一天的照片，点「更多 → 改日期」。保存后到详情核对日期来源，原文件不变。"),
("精选回忆","翻看精选回忆","滚轮上下换组，左右键在组内翻片。点「精选成册」保存推荐照片。需要排除某几天时，在「回忆设置」填起止日期，包含首尾两天。"),
("AI 助手","让助手帮忙挑片","在「AI 助手」试试输入「找海边日落」，再说「只看去年」。点开候选看大图，核对名单和标题后再确认成册。"),
("AI 助手","决定是否发图","使用外部模型时，文字会发给提供商。让模型看图前，核对接收方和小图。未设金额预算时可勾选「本次对话不再提醒」，只对当前对话的同一模型生效。"),
("画质增强","对比增强效果","打开照片，点「画质增强」，选模式并预览。放大检查细节再保存。用「原图」和「增强版」切换，移除增强版请进「增强管理」。"),
("全部照片","开始浏览","进入「全部照片」。点一张缩略图看大图，按 Esc 返回照片墙。教程中只需点「下一步」，退出后再亲手操作。"),
("新建相册","建一本空相册","点文件夹加号，输入相册名并确认。新相册刚建好是空的，下一步去「全部照片」挑选要放进去的照片。"),
("文件夹","从文件夹开始找","展开侧栏「文件夹」，点目录看里面的照片。要跳出当前目录，点「全部照片」。"),
("视图","先看最早的照片","日期旁会显示可用的地点。在「视图 → 排列顺序」选择「从旧到新」，就能从最早的照片看起。"),
("索引","快速跳到某个月","照片跨月时，把鼠标移到网格右边缘，按住浮签的圆点上下拖。看到想去的月份和预览后松开，移开鼠标即可收起。"),
("视图","调节大小和外观","按住 Ctrl 滚动滚轮改变缩略图大小，回收站也适用。鼠标停在「视图」的大小滑块上可直接滚动。这里还可切换布局、主题和明暗。"),
("索引","按文件名跳转","将排列顺序改成「按文件名」。在右侧点字母、数字或 # 跳转。要恢复日期分组，切回时间顺序。"),
("搜索","用日期和地点找照片","点放大镜或按 Ctrl+F。试着输入「杭州 2024年4月」，只看这个月在杭州拍的照片。找不到时先去掉地点。"),
("画面搜索","按画面内容搜索","记不清文件名时，打开「画面搜索」，描述画面中的主体和场景。先看已分析的数量，未分析的照片可能暂时找不到。"),
("描述","调整画面描述","试试「海边的日落」。结果太少时，改成「海边」。要查招牌上的具体文字，切换到「图片文字」。"),
("预览","专心看大图","单击照片隐藏工具，再点一次恢复。左右键换片，滚轮缩放，拖动查看细节。左上角返回列表，右上角窗口的 × 会退出程序。"),
("打开并选中文件","查文件和原件","按 Ctrl+I，在「信息」看日期与尺寸，在「文件」复制路径或永久 ID。点右上角「… → 打开并选中文件」可定位到原件。"),
("框选人脸","补上漏掉的人脸","在大图右上角点「… → 框选人脸」。拖动框住人脸，点「创建人物」并输入名字。遇到同名提示时先核对头像。"),
("添加到人物","给合照添加人物","在大图点「… → 添加到人物」，搜索名字或选头像。可以同时选多人，确认后会保留原有的人物归组。"),
("人物","整理人物分组","点人物名或悬停按 F2 改名。右键选中多人后可在底部合并。误分可进「人物修正与合并建议」核对，撤销请看「人物操作记录」。"),
("选择","选择和取消选择","点右上角的四角勾，或直接右键选片。照片左上角的勾代表已选，爱心代表收藏。单击空白处或点右上角的勾退出。"),
("批量","把选好的照片放进去","在底部工具栏点「加入相册」，点已有相册名再确认。重复操作可放入多本相册，磁盘里的原件不会被搬走。"),
("视频","播放视频","底片上带播放角标的是视频。在「视图」选择独立窗口或相册内播放。遇到无法播放的视频，试试右上角「… → 兼容播放」。"),
("疑似证件","保护证件缩略图","误判时选中照片，点「移出证件」。可按 Ctrl+Z 撤销，或在大图「详情 → 操作」中点「恢复证件」。「视图」中的遮挡只改变缩略图显示，不加密原件。"),
("连接手机","无线查看原图","在左侧点「连接手机」，选「无线看原图」并点「开启连接」。在手机「管理 → 连接电脑」填电脑地址和配对码。配对码过期时点「管理配对」更新。"),
("连接手机","让手机唤起电脑端","配对后，选好电脑地址，点「开启手机唤起」。电脑需要登录且保持唤醒。外出时，两端连同一 Tailscale 网络，用异地只读地址。"),
("连接手机","用 Wi-Fi 备份","点「开启 Wi-Fi 接收」，手机点「管理 → Wi-Fi 增量备份」。接收窗口为 30 分钟。需要指定手机发起备份时，先核对设备编号。"),
("连接手机","用数据线同步","连接手机，在「数据线同步」登记或选择来源。确认当前手机，再点「开始一键同步」。仅浏览可选「用数据线看原图」。"),
("相册管理","管理本机图库","打开「相册管理 → 图库管理」，点「扫描新增」查找新文件。「页面显示」调整侧栏入口。下方可直达最近操作、日期修复和回收站。"),
("相册管理","检查索引和组件","点「索引与组件」核对登记与校验数量。若画面搜索或人物分析缺少结果，先查看组件状态和分析进度。"),
("相册管理","备份到 U 盘","连接已登记的 U 盘，切到「U 盘备份」，展开「备份内容」核对范围，再开始备份。完成后查看待备份数量。"),
("相册管理","恢复一份备份","在「备份与恢复」选择「恢复至新目录」。核对恢复后的照片与整理记录，再决定后续处理。恢复密钥请与备份盘分开保管。"),
("相册管理","核对跨设备删除","在「跨设备删除同步」分别核对手机和 U 盘。手机端可长按预览。U 盘上选中的备份一经确认会永久删除，请先检查其他副本。"),
("回收站","从回收站找回照片","右上角显示剩余天数。点缩略图看详情，右键多选，Ctrl+A 全选。可批量恢复原位置或永久删除。永久删除无法撤销，满 30 天后自动清理。"),
("我的相册","先预览成册建议","有推荐时，点「我的相册」上方的「成册建议」，点击底片检查照片，确认后再成册。关掉预览会保留建议。想按固定条件收集照片，用智能相册。"),
("连接手机","发送手机应用更新","在「无线看原图」点「发送更新」。已配对的手机打开「管理」，下载后确认安装。旧版没有此入口时，先安装一次新版。"),
("选择","打开多选","点右上角的四角勾。接下来的选择只在教程中有效。"),
("挑照片","挑一张照片","点亮起的照片，左上角会出现勾。也可以点「下一步」自动选好。"),
("加入入口","打开相册列表","点底部的文件夹加号，查看已有相册。"),
("已有相册","选一本相册","点封面选择普通相册或文件夹相册。也可以输入新名称。智能相册按条件自动收录。"),
("确认加入","确认加入","核对名称，再点「加入相册」。这里只演示，不会保存或移动原件。"),
("我的相册","在哪里查看","正式加入后，在「我的相册」打开对应相册即可查看。教程没有修改相册。"),
];
// IDs stay stable for viewer demonstrations and the tour regression runner.
const CHAPTERS: &[(&str, &str, &[usize])] = &[
    ("加入相册", "新建相册", &[47, 48, 49, 50, 51, 52]),
    ("浏览与布局", "全部照片", &[16, 21, 19, 20, 22, 18, 8]),
    ("搜索与筛选", "搜索", &[23, 5, 7, 24, 25, 9]),
    ("看大图与视频", "视频", &[26, 27, 1, 4, 15, 33]),
    ("建相册与选片", "我的相册", &[17, 31, 32, 2, 3, 45]),
    ("人物分组", "人物", &[30, 28, 29]),
    ("整理与找回", "回收站", &[10, 11, 12, 34, 44]),
    ("用助手挑照片", "AI 助手", &[13, 14]),
    ("连接手机", "连接手机", &[35, 36, 37, 38, 46, 6]),
    ("图库与备份", "相册管理", &[39, 40, 41, 42, 43]),
];
fn lesson(i: usize, visible: &[usize]) -> (&'static str, Vec<usize>) {
    let (name, _, ids) = CHAPTERS.iter().find(|c| c.2.contains(&i)).unwrap();
    (
        name,
        ids.iter()
            .copied()
            .filter(|id| visible.contains(id))
            .collect(),
    )
}
fn available(step: usize, photos: usize, total: usize) -> bool {
    match step {
        2 | 3 => photos >= 2,
        1 | 4 | 15 | 26..=29 | 31 | 32 | 45 | 48..=51 => photos > 0,
        8 | 20 | 22 => total > 0,
        _ => true,
    }
}
impl App {
    pub fn mark(&mut self, key: &str, rect: Rect) {
        if !self.guide_menu
            && self.tour > 0
            && (if self.guide_count == 0 && self.tour == 47 {
                "新建相册"
            } else {
                STEPS[self.tour - 1].0
            }) == key
        {
            self.focus_rect = Some(rect);
        }
    }
    fn guide_steps(&self) -> Vec<usize> {
        STEPS
            .iter()
            .enumerate()
            .filter_map(|(i, (key, _, _))| {
                if !available(i + 1, self.guide_count, self.photos.len()) {
                    return None;
                }
                let label = match *key {
                    "挑照片" | "加入入口" | "已有相册" | "确认加入" => "我的相册",
                    "描述" => "画面搜索",
                    "新建相册" => "我的相册",
                    "框选人脸" | "添加到人物" => "人物",
                    other => other,
                };
                let extra = match i + 1 {
                    47..=52 => "我的相册",
                    40 => "索引与组件",
                    42 => "备份与恢复",
                    _ => label,
                };
                (self.page_visible(label) && self.page_visible(extra)).then_some(i + 1)
            })
            .collect()
    }
    pub fn begin_guide(&mut self) {
        if !self.page_visible("使用教程") {
            return;
        }
        if !self.ready || !self.busy.is_empty() {
            self.say("请等当前操作完成后再打开教程");
            return;
        }
        self.guide_count = self
            .photos
            .iter()
            .filter(|p| !p.video && !self.docs.contains(&p.id))
            .take(2)
            .count();
        self.saved = Some(Saved {
            mode: self.mode,
            album: self.album.clone(),
            folder: self.folder.clone(),
            person: self.person.clone(),
            search: self.search.clone(),
            searching: self.searching,
            visual: self.visual.clone(),
            rank: self.rank.take(),
            similar_source: self.similar_source.take(),
            work: (
                std::mem::take(&mut self.work.scope),
                self.work.rule.take(),
                self.work.origin.clone(),
                self.work.tip,
            ),
            sort: self.sort,
            selecting: self.selecting,
            selection: std::mem::take(&mut self.selection),
            anchor: self.anchor_pick.take(),
            top: self.layout.top,
        });
        if self.bench.is_some() {
            self.visit(1);
        } else {
            self.tour = 1;
            self.guide_menu = true;
            self.focus_rect = None;
        }
    }
    pub fn turn_guide(&mut self, forward: bool) {
        if self.guide_menu || self.tour == 0 {
            return;
        }
        let (_, ids) = lesson(self.tour, &self.guide_steps());
        let Some(n) = ids.iter().position(|&x| x == self.tour) else {
            self.guide_menu = true;
            return;
        };
        if forward && n + 1 == ids.len() {
            self.guide_menu = true;
        } else if forward {
            self.visit(ids[n + 1]);
        } else if n > 0 {
            self.visit(ids[n - 1]);
        }
    }
    pub fn visit(&mut self, step: usize) {
        self.guide_menu = false;
        if step != 51 {
            self.guide_book = None;
        }
        let order = self.guide_steps();
        let step = if step == 0 {
            0
        } else if step < self.tour {
            order
                .iter()
                .copied()
                .rev()
                .find(|&x| x <= step)
                .unwrap_or(self.tour)
        } else {
            order.iter().copied().find(|&x| x >= step).unwrap_or(0)
        };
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
            self.dialog=Default::default();
            self.guide_item = None;
            self.return_id = None;
            self.return_mark = None;
            if let Some(v) = self.saved.take() {
                self.mode = v.mode;
                self.album = v.album;
                self.folder = v.folder;
                self.person = v.person;
                self.search = v.search;
                self.searching = v.searching;
                self.visual = v.visual;
                self.rank = v.rank;
                self.similar_source=v.similar_source;
                (
                    self.work.scope,
                    self.work.rule,
                    self.work.origin,
                    self.work.tip,
                ) = v.work;
                if self.work.grouped() {
                    self.request_groups(false);
                }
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
        let keep_pick = step == 48 && self.tour == 49;
        self.tour = step;
        if (47..=52).contains(&step) {
            if step == 52 || step == 47 && self.guide_count == 0 {
                self.go(Albums);
                return;
            }
            if step == 47 || self.mode != All || self.guide_item.is_none() {
                self.go(All);
                self.guide_item = self
                    .filtered
                    .iter()
                    .map(|&i| &self.photos[i])
                    .find(|p| !p.video && !self.docs.contains(&p.id))
                    .map(|p| p.id.clone());
            }
            if step == 48 {
                self.return_id = self.guide_item.clone();
            }
            self.selection.clear();
            self.selecting = step > 47;
            if step > 48 || keep_pick {
                self.selection.extend(self.guide_item.clone());
            }
            return;
        }
        self.guide_item = None;
        self.sort = if page == 7 { 2 } else { 0 };
        self.go(match page {
            2 | 30 => Albums,

            9 | 10 => Visual,
            15 => People,
            18 => Videos,
            29 => Trash,
            _ => All,
        });
        match (page, step) {
            (0, 2 | 3) => {
                self.selecting = true;
                self.selection = self
                    .filtered
                    .iter()
                    .map(|i| &self.photos[*i])
                    .filter(|p| !p.video && !p.version.is_empty() && !self.docs.contains(&p.id))
                    .take(3)
                    .map(|p| p.id.clone())
                    .collect();
            }
            (0, 5) | (0, 7) | (8, _) => self.searching = true,
            (0, 1 | 4 | 15) | (11..=14, _) => {
                if let Some(j) = self.filtered.iter().position(|i| {
                    !self.photos[*i].video && !self.docs.contains(&self.photos[*i].id)
                }) {
                    self.open(j, true);
                    self.details = step == 4;
                }
            }
            (17, _) => {
                self.selecting = true;
                if let Some(i) = self
                    .filtered
                    .iter()
                    .find(|i| !self.photos[**i].video && !self.docs.contains(&self.photos[**i].id))
                {
                    self.selection.insert(self.photos[*i].id.clone());
                }
            }
            _ => {}
        }
    }
    pub fn guide(&mut self, c: &Context,panel:Option<Rect>) {
        let i = self.tour;
        let (_, mut title, mut body) = STEPS[i - 1];
        if self.guide_count == 0 && i == 47 {
            title = "可以先建空相册";
            body = "当前没有可演示的普通照片。点「新建相册」可以先建一本空相册。";
        } else if self.guide_count == 0 && i == 52 {
            title = "准备好照片再加入";
            body = "退出教程后，在「相册管理」扫描新增，选中照片再点文件夹加号。这里不会新建相册。";
        } else if self.photos.is_empty() && matches!(i, 16 | 33) {
            title = "先添加照片或视频";
            body="把文件放进图库目录，在「相册管理」点「扫描新增」。有照片后再来学看图、选片和比较。";
        } else if (48..=51).contains(&i) && self.guide_item.is_none() {
            title = "暂时没有可选照片";
            body = "请先导入普通照片，再来体验加入相册。不会打开受保护的证件。";
        } else if i == 50 && self.picker_empty() {
            title = "还没有普通相册";
            body = "在这里输入新名称即可新建并加入。智能相册按条件自动收录。";
        } else if i == 51 && self.picker_empty() {
            body = "正式使用时输入名称再点「加入相册」。这里不创建相册。";
        } else if i == 48 && !self.selection.is_empty() {
            body = "已选中 1 张。再点可取消，点「下一步」继续。";
        }
        if matches!(i,35|46) && flag(&self.phone["usb"]) {
            title="正在使用数据线";
            body="当前是数据线连接。需要无线浏览或发送应用更新时，先结束数据线浏览，再开启无线连接。";
        } else if i==46 && !flag(&self.phone["paired"]) {
            title="先配对手机";
            body="配对后，这里才会出现「发送更新」。请先在手机的「管理 → 连接电脑」完成配对。";
        } else if i==35 && flag(&self.phone["active"]) {
            title="无线连接已开启";
            body="手机打开「管理 → 连接电脑」。已配对的手机可直接浏览，首次连接请在「管理配对」查看配对方式。";
        }
        if i==51 && !self.picker_empty() && self.dialog.album_key.is_some() {
            body="核对文件夹路径。已经在相册中的照片会跳过。加入只改变电脑相册中的显示，不移动文件。";
        }
        let no_month_rail=i==20 && self.focus_rect.is_none();
        if no_month_rail {
            body="当前没有跨月时间线。照片跨月时，把鼠标移到网格右侧，拖动圆点选择月份。";
        }
        let visible = self.guide_steps();
        let (name, ids) = lesson(i, &visible);
        let pos = ids.iter().position(|&n| n == i).unwrap_or(0);
        let screen = c.screen_rect();
        let menu = self.guide_menu;
        let size = vec2(
            if menu { 480. } else { 364. },
            if menu {
                400.
            } else if i >= 47 {
                184.
            } else {
                208.
            },
        )
        .min(screen.size() - vec2(26., 26.));
        let id = Id::new(("guide", menu));
        let painter = c.layer_painter(Modal::default_area(id).layer());

        if let Some(rect) = panel {
            self.focus_rect = Some(rect);
        }
        let focus = self
            .focus_rect
            .map(|r| {
                r.expand(if panel.is_some() || matches!(i, 5 | 7 | 19 | 21 | 48) {
                    0.
                } else {
                    4.
                })
                .intersect(screen)
            })
            .filter(|r| r.is_positive() && !menu);
        let placed = focus
            .filter(|_| panel.is_some())
            .and_then(|r| {
                let safe = screen.shrink(12.);
                let y = (r.center().y - size.y / 2.).clamp(safe.top(), safe.bottom() - size.y);
                let side = Rect::from_min_size(pos2(r.right() + GAP, y), size);
                safe.contains_rect(side).then_some(side)
            })
            .or_else(|| guide_position(screen, focus, size));
        let target = focus.filter(|_| placed.is_some());
        let card = placed.unwrap_or_else(|| Rect::from_center_size(screen.center(), size));
        let area = Modal::default_area(id)
            .anchor(Align2::LEFT_TOP, card.min - screen.min)
            .constrain(false);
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
            let radius = if panel.is_some() {
                // Include the outer stroke and its antialiasing fringe in the corner mask.
                26.
            } else if matches!(i, 5 | 7 | 19 | 21) {
                15.
            } else if r.width() <= 54. && r.height() <= 54. {
                r.width().min(r.height()) * 0.5
            } else {
                10.
            };
            // Shade the four corners outside the rounded hole as well.
            for (corner, sx, sy) in [
                (r.min, 1., 1.),
                (r.right_top(), -1., 1.),
                (r.max, -1., -1.),
                (r.left_bottom(), 1., -1.),
            ] {
                let mut mesh = Mesh::default();
                let shade = Color32::from_black_alpha(150);
                mesh.colored_vertex(corner, shade);
                for j in 0..=12 {
                    let a = j as f32 * std::f32::consts::FRAC_PI_2 / 12.;
                    mesh.colored_vertex(
                        corner + radius * vec2(sx * (1. - a.cos()), sy * (1. - a.sin())),
                        shade,
                    );
                    if j > 0 {
                        mesh.add_triangle(0, j, j + 1);
                    }
                }
                painter.add(mesh);
            }
            if panel.is_none() {
                painter.rect_stroke(
                    r,
                    radius,
                    Stroke::new(
                        2_f32,
                        if self.frost {
                            Color32::WHITE
                        } else if self.aurora {
                            Color32::from_rgb(153, 162, 255)
                        } else {
                            Color32::from_rgb(100, 204, 166)
                        },
                    ),
                    StrokeKind::Inside,
                );
            }
        }
        let mut exit = c.input(|x| x.key_pressed(Key::Escape));
        let mut back = false;
        let mut start = None;
        let mut turn = None;
        let fill = c.style().visuals.window_fill.to_opaque();
        let frame = Frame::window(&c.style())
            .inner_margin(18)
            .corner_radius(18)
            .fill(fill)
            .stroke(Stroke::NONE);
        let result = Modal::new(id)
            .area(area)
            .frame(frame)
            .backdrop_color(Color32::TRANSPARENT)
            .show(c, |u| {
                let inner = size - vec2(36., 36.);
                u.set_min_size(inner);
                u.set_width(inner.x);
                u.spacing_mut().item_spacing = vec2(6., 7.);
                u.spacing_mut().button_padding = vec2(10., 5.);
                u.horizontal(|u| {
                    if menu {
                        u.label(RichText::new("使用教程").strong().size(20.));
                    } else {
                        let chapters = u
                            .add(Button::new(format!("{name}      ")).frame(false))
                            .on_hover_text("切换章节");
                        crate::icons::draw(
                            u.painter(),
                            chapters.rect.right_center() - vec2(11., 0.),
                            14.,
                            u.visuals().text_color(),
                            "向下",
                        );
                        if chapters.clicked() {
                            back = true;
                        }
                        u.weak(format!("{} / {}", pos + 1, ids.len()));
                    }
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        if crate::icons::close(u, "退出教程", 29.).clicked() {
                            exit = true;
                        }
                        if menu && self.guide_video && u.button("播放演示").clicked() {
                            self.post("guide-video", json!({}));
                            exit = true;
                        }
                    });
                });
                if menu {
                    u.weak("点亮起的地方试一试，或点「下一步」看演示。不会改动照片。");
                    u.add_space(4.);
                    ScrollArea::vertical()
                        .max_height(inner.y - 72.)
                        .show(u, |u| {
                            let w = (u.available_width() - 8.) * 0.5;
                            for pair in CHAPTERS
                                .iter()
                                .filter(|x| x.2.iter().any(|n| visible.contains(n)))
                                .collect::<Vec<_>>()
                                .chunks(2)
                            {
                                u.horizontal(|u| {
                                    for &&(label, icon, steps) in pair {
                                        let mut list = steps.iter().filter(|n| visible.contains(n));
                                        let Some(&first) = list.next() else { continue };
                                        let (r, res) =
                                            u.allocate_exact_size(vec2(w, 49.), Sense::click());
                                        let ink = u.visuals().text_color();
                                        let tint = u.visuals().weak_text_color();
                                        u.painter().rect_filled(
                                            r,
                                            12,
                                            ink.gamma_multiply(if res.hovered() {
                                                0.13
                                            } else {
                                                0.055
                                            }),
                                        );
                                        crate::icons::draw(
                                            u.painter(),
                                            r.left_center() + vec2(22., 0.),
                                            19.,
                                            ink,
                                            icon,
                                        );
                                        u.painter().text(
                                            r.left_center() + vec2(42., 0.),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::proportional(15.),
                                            ink,
                                        );
                                        u.painter().text(
                                            r.right_center() - vec2(13., 0.),
                                            Align2::RIGHT_CENTER,
                                            format!("{} 步", list.count() + 1),
                                            FontId::proportional(13.),
                                            tint,
                                        );
                                        if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                            start = Some(first);
                                        }
                                    }
                                });
                            }
                        });
                    return;
                }
                let h = (inner.y - 78.).max(30.);
                u.allocate_ui(vec2(inner.x, h), |u| {
                    u.set_min_height(h);
                    ScrollArea::vertical()
                        .id_salt(i)
                        .max_height(h)
                        .show(u, |u| {
                            u.label(RichText::new(title).strong().size(18.));
                            u.label(body);
                            if target.is_none() && !no_month_rail {
                                u.weak("当前没有可演示的目标，可继续翻步。");
                            }
                        });
                });
                u.horizontal(|u| {
                    if u.add_enabled(pos > 0, Button::new("上一步").frame(false))
                        .clicked()
                    {
                        turn = Some(false);
                    }
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        if super::panels::action(
                            u,
                            if pos + 1 == ids.len() {
                                "完成本章"
                            } else {
                                "下一步"
                            },
                        ) {
                            turn = Some(true);
                        }
                    });
                });
            });
        if let Some(r) = target {
            if r.intersects(result.response.rect) {
                self.focus_rect = None;
            } else {
                painter.add(Shape::convex_polygon(
                    pointer(result.response.rect, r),
                    fill,
                    Stroke::NONE,
                ));
            }
        }
        // Only handle the modal backdrop. A spotlight never executes its underlying action.
        if let Some(r) = target {
            let hit = &result.backdrop_response;
            if hit.hover_pos().is_some_and(|p| r.contains(p)) {
                c.set_cursor_icon(CursorIcon::PointingHand);
            }
            if hit.clicked() && hit.interact_pointer_pos().is_some_and(|p| r.contains(p)) {
                if i == 48 {
                    if self.selection.is_empty() {
                        self.selection.extend(self.guide_item.clone());
                    } else {
                        self.selection.clear();
                    }
                    c.request_repaint();
                } else {
                    turn = Some(true);
                }
            }
        }
        if !menu && c.input(|x| x.key_pressed(Key::ArrowRight)) {
            turn = Some(true);
        }
        if !menu && c.input(|x| x.key_pressed(Key::ArrowLeft)) {
            turn = Some(false);
        }
        let outside = result.backdrop_response.clicked()
            && !result
                .backdrop_response
                .interact_pointer_pos()
                .is_some_and(|p| target.is_some_and(|r| r.contains(p)));
        if exit || outside {
            self.visit(0);
        } else if back {
            self.guide_menu = true;
        } else if let Some(step) = start {
            self.visit(step);
        } else if let Some(forward) = turn {
            self.turn_guide(forward);
        } else {
            return;
        }
        c.request_repaint();
    }
}
#[cfg(test)]
mod positioning_tests {
    use super::*;
    #[test]
    fn empty_gallery_keeps_entry_points_without_fake_media() {
        for n in [
            1, 2, 3, 4, 8, 15, 20, 22, 26, 27, 28, 29, 31, 32, 45, 48, 49, 50, 51,
        ] {
            assert!(!available(n, 0, 0));
        }
        for n in [16, 17, 33, 35, 39, 47, 52] {
            assert!(available(n, 0, 0));
        }
        assert!(!available(2, 1, 1));
        assert!(available(48, 1, 1));
    }
    #[test]
    fn album_targets_are_live_controls() {
        assert_eq!(
            &STEPS[46..52].iter().map(|s| s.0).collect::<Vec<_>>(),
            &[
                "选择",
                "挑照片",
                "加入入口",
                "已有相册",
                "确认加入",
                "我的相册"
            ]
        );
    }
    #[test]
    fn each_step_belongs_to_one_lesson() {
        let mut all = CHAPTERS
            .iter()
            .flat_map(|x| x.2.iter().copied())
            .collect::<Vec<_>>();
        all.sort_unstable();
        assert_eq!(all, (1..=STEPS.len()).collect::<Vec<_>>());
        assert_eq!(lesson(16, &[16, 21, 8]).1, [16, 21, 8]);
    }
    #[test]
    fn card_follows_the_control_without_covering_it() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(890., 550.));
        let size = vec2(364., 208.);
        for y in [18., 102., 250., 475.] {
            for x in [8., 220., 430., 826.] {
                let r = Rect::from_min_size(pos2(x, y), vec2(48., 38.));
                let card = guide_position(screen, Some(r), size).unwrap();
                assert!(screen.contains_rect(card) && !r.intersects(card));
                assert_eq!(r.distance_to_pos(pointer(card, r)[1]), 5.);
            }
        }
        assert!(guide_position(screen, Some(screen), size).is_none());
    }
}
