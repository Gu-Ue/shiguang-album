#![windows_subsystem = "windows"]
use eframe::egui::{self, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
mod io;
use io::*;
mod bench;
mod guide;
mod placement;
mod opening;
mod navigation;
mod compare;
mod slides;
mod panels;
mod ui;
mod icons;
mod work;
mod history;
mod aurora;
mod frost;
mod motion;
mod flights;
mod mosaic;
mod viewer;
mod collections_ui;
mod enhance;
mod assistant;
mod video_host;
mod media_foundation;
mod native_video;
mod transcode;
mod player_window;
fn st(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn n(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}
fn row_versions(rows: &Value, id: &str, version: &str) -> Value {
    let mut out = json!({});
    for row in arr(rows) {
        out[st(&row[id])] = row[version].clone();
    }
    out
}
fn selected_versions(snapshot: &HashMap<String, String>, body: &Value) -> Value {
    let mut out = json!({});
    for id in arr(&body["ids"]).iter().chain(body.get("id")).filter_map(Value::as_str) {
        if let Some(stamp) = snapshot.get(id) {
            out[id] = json!(stamp);
        }
    }
    out
}
fn fmt_size(v: usize) -> String {
    if v < 1024 {
        format!("{v} B")
    } else if v < 1048576 {
        format!("{:.1} KB", v as f64 / 1024.)
    } else if v >= 1073741824 {
        format!("{:.2} GB", v as f64 / 1073741824.)
    } else {
        format!("{:.1} MB", v as f64 / 1048576.)
    }
}
fn initial(s: &str) -> char {
    match s.chars().next().unwrap_or('#').to_ascii_uppercase() {
        c @ ('A'..='Z' | '0'..='9') => c,
        '\u{3400}'..='\u{9fff}' => '汉',
        _ => '#',
    }
}
#[link(name = "shlwapi")]
extern "system" {
    fn StrCmpLogicalW(a: *const u16, b: *const u16) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(t: *mut u16);
}
fn day() -> String {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(t.as_mut_ptr()) };
    format!("{:04}-{:02}-{:02}", t[0], t[1], t[3])
}
fn yesterday(today: &str) -> String {
    if let [Some(mut y), Some(mut m), Some(mut v)] = [
        today[..4].parse::<i32>().ok(),
        today[5..7].parse().ok(),
        today[8..].parse().ok(),
    ] {
        v -= 1;
        if v == 0 {
            m -= 1;
            if m == 0 {
                m = 12;
                y -= 1
            }
            v = match m {
                4 | 6 | 9 | 11 => 30,
                2 => 28 + i32::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)),
                _ => 31,
            }
        }
        format!("{y:04}-{m:02}-{v:02}")
    } else {
        String::new()
    }
}
fn date_label(d: &str) -> String {
    let today = day();
    if d == today {
        return "今天".into();
    }
    if d == yesterday(&today) {
        return "昨天".into();
    }
    if d.get(..5)==today.get(..5) {
        if let Some((m,day))=d.get(5..).and_then(|x|x.split_once('-')) {
            if let (Ok(m),Ok(day))=(m.parse::<u8>(),day.parse::<u8>()){
                return format!("{m} 月 {day} 日");
            }
        }
    }
    format!("{}日", d.replacen('-', "年", 1).replace('-', "月"))
}
struct Photo {
    id: String,
    version: String,
    name: String,
    path: String,
    album: String,
    date: String,
    place: String,
    source: String,
    size: usize,
    video: bool,
    secs: usize,
    aspect: f32,
    dimensions: [usize; 2],
    key: Vec<u16>,
    letter: char,
    search: String,
    screen: bool,
    no_memory: bool,
    notes: Value,
    category: String,
}
fn is_screenshot(name: &str, album: &str) -> bool {
    let leaf = album.rsplit('/').next().unwrap_or("").to_lowercase();
    if matches!(leaf.as_str(), "screenshots" | "screen shots" | "截屏" | "屏幕截图") {
        return true;
    }
    let name = name.to_lowercase();
    ["screenshot_", "screenshot-", "screenshot ", "screen shot ", "屏幕截图", "截屏"]
        .iter().any(|prefix| name.starts_with(prefix))
}
impl Photo {
    fn linked_albums(&self) -> impl Iterator<Item=&str> {
        arr(&self.notes["folderAlbums"]).iter().filter_map(Value::as_str)
            .filter(|&key| !key.is_empty() && key != self.album)
    }
    fn in_album(&self, key:&str)->bool {
        self.album == key || self.linked_albums().any(|v| v==key)
    }
    fn new(v: &Value) -> Self {
        let name = st(&v["name"]);
        let path = st(&v["path"]);
        let date = st(&v["date"]);
        let video = flag(&v["video"]);
        let place = st(&v["place"]);
        let search = format!(
            "{} {} {} {} {} {}",
            format!("{} {} {}",path,st(&v["category"]),v["notes"]),
            place,
            date,
            if video { "视频" } else { "图片 照片" },
            crate::ui::album_label(&st(&v["album"])),
            if path.contains("Camera") {
                "相机"
            } else {
                ""
            }
        )
        .to_lowercase();
        Self {
            dimensions: [n(&v["width"]), n(&v["height"])],
            aspect: match (n(&v["width"]),n(&v["height"])) {
                (0,_) | (_,0) => 1.,
                (w,h) => w as f32 / h as f32,
            },
            notes: v["notes"].clone(),
            category: st(&v["category"]),
            no_memory: flag(&v["noMemory"]),
            screen: !video && is_screenshot(&name, v["album"].as_str().unwrap_or_default()),
            key: name.encode_utf16().chain([0]).collect(),
            letter: initial(&name),
            name,
            path,
            date,
            video,
            search,
            id: st(&v["id"]),
            version: st(&v["version"]),
            album: st(&v["album"]),
            size: n(&v["size"]),
            secs: n(&v["seconds"]),
            place,
            source: st(&v["dateSource"]),
        }
    }
}
fn document_action(protected:bool,notes:&Value)->Option<&'static str>{
    if protected {Some("移出证件")}
    else if flag(&notes["notDocument"]) {Some("恢复证件")}
    else {None}
}
#[test]
fn document_correction_only_offered_for_affected_photos(){
    assert_eq!(document_action(false,&Value::Null),None);
    assert_eq!(document_action(true,&Value::Null),Some("移出证件"));
    assert_eq!(document_action(false,&json!({"notDocument":true})),Some("恢复证件"));
    assert_eq!(document_action(false,&json!({"notDocument":false})),None);
}
fn same_selection<'a>(selected:&HashSet<String>,ids:impl Iterator<Item=&'a str>)->bool {
    if selected.is_empty() {return false;}
    let done=ids.collect::<HashSet<_>>();
    done.len()==selected.len() && selected.iter().all(|id|done.contains(id.as_str()))
}
#[test]
fn only_the_completed_batch_can_end_selection(){
    let ids=HashSet::from(["a".to_string(),"b".to_string()]);
    assert!(same_selection(&ids,["b","a"].into_iter()));
    assert!(!same_selection(&ids,["a","a"].into_iter()));
    assert!(!same_selection(&ids,["a"].into_iter()));
    assert!(!same_selection(&ids,["a","c"].into_iter()));
}
fn filter_group(word: &str) -> usize {
    match word {
        "仅照片" | "仅视频" | "仅截屏" => 1,
        "已收藏" | "未收藏" => 2,
        "往年今日" | "那年今日" | "今天" | "昨天" | "近7天" | "近30天" => 3,
        _ => 0,
    }
}
fn toggle_filter(query: &str, word: &str) -> String {
    let group = filter_group(word);
    let mut terms: Vec<_> = query.split_whitespace()
        .filter(|s| *s != word && (group == 0 || filter_group(s) != group)).collect();
    if !query.split_whitespace().any(|s| s == word) { terms.push(word); }
    terms.join(" ")
}
enum SearchTerm<'a> {
    Text(&'a str),
    Date(String),
    Range(String, String),
    Anniversary(&'a str),
    Video(bool),
    Favorite(bool),
    Screenshot,
    Location,
    Large,
    Extension(&'a str),
}
impl SearchTerm<'_> {
    fn matches(&self, p: &Photo, favorites: &HashSet<String>) -> bool {
        match self {
            Self::Text(word) => p.search.contains(word),
            Self::Video(video) => p.video == *video,
            Self::Favorite(yes) => favorites.contains(&p.id) == *yes,
            Self::Screenshot => p.screen,
            Self::Location => !p.place.trim().is_empty(),
            Self::Large => p.size >= 10_000_000,
            Self::Extension(ext) => p.name.rsplit_once('.').is_some_and(|(_, s)| s.eq_ignore_ascii_case(ext)),
            Self::Date(date) if date.starts_with('-') => p.date.get(4..).is_some_and(|s|s.starts_with(date)),
            Self::Date(date) => p.date.starts_with(date),
            Self::Range(start, end) => p.date.get(..10).is_some_and(|d| d >= start.as_str() && d <= end.as_str()),
            Self::Anniversary(today) => !p.no_memory && p.date.get(..10).is_some_and(|d| d < *today && d.get(4..) == today.get(4..)),
        }
    }
}
// Parse whole search tokens once, before traversing the photo index.
// A leading '-' denotes an annual month/day independent of the year.
fn calendar_key(word: &str) -> Option<String> {
    fn digits(s: &str) -> bool { !s.is_empty() && s.bytes().all(|c|c.is_ascii_digit()) }
    if !word.starts_with(|c:char| c.is_ascii_digit()) {return None;}
    if word.ends_with(['日','号']) && !word.contains('月') {return None;}
    let s=word.strip_suffix(['日','号']).unwrap_or(word);
    let mut parts:Vec<_>=s.trim_end_matches(['年','月']).split(['年','月','-','/','.']).collect();
    if parts.len()==1 && digits(s) && matches!(s.len(),6|8) {
        parts=vec![&s[..4],&s[4..6]];
        if s.len()==8 {parts.push(&s[6..]);}
    }
    if !parts.iter().all(|x|digits(x)) {return None;}
    let full=parts[0].len()==4;
    let year=if full {parts.remove(0)} else {"2000"};
    if !full && (s.contains('年') || (s.contains('.')&&!s.contains('月'))) {return None;}
    if year=="0000" || parts.len()>2 || parts.iter().any(|x|x.len()>2) {return None;}
    if parts.is_empty() {return (full && !s.ends_with('月')).then(||year.to_owned());}
    if !full && parts.len()==1 && !s.ends_with('月') {return None;}
    let month=parts[0].parse::<u8>().ok()?;
    let day=if parts.len()==2 {parts[1].parse::<u8>().ok()?} else {1};
    let key=format!("{year}-{month:02}-{day:02}");
    if !valid_iso_day(&key) {return None;}
    Some(key[if full{0}else{4}..if parts.len()==2{10}else{7}].to_owned())
}
fn date_term(word:&str)->Option<SearchTerm<'static>>{
    if let Some((a,b))=word.split_once("..").or_else(||word.split_once(['至','到','~','～'])){
        let (a,b)=(calendar_key(a)?,calendar_key(b)?);
        return (a.len()==10 && b.len()==10 && a<=b).then_some(SearchTerm::Range(a,b));
    }
    calendar_key(word).map(SearchTerm::Date)
}
fn joined_date(words:&[&str])->Option<(SearchTerm<'static>,usize)>{
    let first=words[0];
    if !first.starts_with(|c:char| c.is_ascii_digit()) {return None;}
    let mut date=first.to_owned();
    let mut used=1;
    for next in words.iter().skip(1).take(11){
        let separators=['年','月','日','号','-','.','/','至','到','~','～'];
        if !(date.ends_with(separators)||next.starts_with(separators)) ||
            !next.chars().all(|c|c.is_ascii_digit()||separators.contains(&c)){break;}
        date.push_str(next);used+=1;
    }
    date_term(&date).map(|term|(term,used))
}
fn valid_iso_day(s: &str) -> bool {
    if s.len() != 10 || !s.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }
    }) { return false; }
    let y = s[..4].parse::<u16>().unwrap();
    let m = s[5..7].parse::<u8>().unwrap();
    let d = s[8..].parse::<u8>().unwrap();
    let days = match m {
        2 => 28 + u8::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    y > 0 && d > 0 && d <= days
}
fn search_terms<'a>(query: &'a str, today: &'a str) -> Vec<SearchTerm<'a>> {
    let words:Vec<_>=query.split_whitespace().collect();
    let mut i=0;
    let mut terms=Vec::with_capacity(words.len());
    while i<words.len() {
        if let Some((term,n))=joined_date(&words[i..]){
            terms.push(term);i+=n;continue;
        }
        let word=words[i];i+=1;
        terms.push(match word {
        "仅照片" => SearchTerm::Video(false),
        "仅视频" => SearchTerm::Video(true),
        "仅截屏" => SearchTerm::Screenshot,
        "已收藏" => SearchTerm::Favorite(true),
        "未收藏" => SearchTerm::Favorite(false),
        "有地点" => SearchTerm::Location,
        "大文件" => SearchTerm::Large,
        "近7天" | "近30天" => {
            let n = if word == "近7天" { 7 } else { 30 };
            let start = (1..n).fold(today.to_owned(), |date, _| yesterday(&date));
            SearchTerm::Range(start, today.to_owned())
        }
        _ if word.starts_with("格式:") || word.starts_with("格式：") => {
            let ext = word.split_once([':', '：']).unwrap().1.trim_start_matches('.');
            if ext.is_empty() { SearchTerm::Text(word) } else { SearchTerm::Extension(ext) }
        }
        "今天" => SearchTerm::Date(today.to_owned()),
        "昨天" => SearchTerm::Date(yesterday(today)),
        "往年今日" | "那年今日" => SearchTerm::Anniversary(today),
        _ => SearchTerm::Text(word),
        });
    }
    terms
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    All,
    Albums,
    Videos,
    Favorites,
    Docs,
    People,
    Visual,
    Assistant,
    Trash,
}
use Mode::*;
const NAV: [(Mode, &str); 9] = [
    (All, "全部照片"),
    (Albums, "我的相册"),
    (Favorites, "个人收藏"),
    (Videos, "视频"),
    (Docs, "疑似证件"),
    (People, "人物"),
    (Visual, "画面搜索"),
    (Assistant, "AI 助手"),
    (Trash, "回收站"),
];
#[derive(Default)]
struct LayoutData {
    pace: flights::ScrollPace,
    tiles: Vec<Rect>,
    viewport: f32,
    style: mosaic::Style,
    restore: Option<(String,f32)>,
    rows: Vec<(usize, usize, f32, String)>,
    days: Vec<usize>,
    pinned: Option<(usize, f32)>,
    marks: Vec<(String, f32)>,
    height: f32,
    width: f32,
    cell: f32,
    grid: mosaic::GridRows,
    cols: usize,
    top: f32,
    jump: Option<f32>,
}
#[derive(Default)]
struct Dialog {
    parent_settings: Option<(usize,bool)>,
    album_key: Option<String>,
    cover_picks:Vec<String>,
    cover_slot:Option<usize>,
    field_focused: bool,
    editor: work::Editor,
    cross: Value,
    reviewing_phone: bool,
    phone_tab: usize,
    phone_help: bool,
    phone_more: bool,
    option: usize,
    choice: String,
    extra: String,
    kind: String,
    text: String,
    filter: String,
    targets: HashSet<String>,
    ids: Vec<String>,
    confirm: bool,
}
// The index uses slash-separated relative paths. Keep the parent path in the
// key so equally named branches never share counts or expansion state.
type FolderTree = BTreeMap<String, BTreeMap<String, usize>>;

fn count_folders(tree: &mut FolderTree, path: &str) {
    let mut parent = "";
    for (end, _) in path.match_indices('/') {
        let folder = &path[..end];
        let children = match tree.get_mut(parent) {
            Some(rows) => rows,
            None => tree.entry(parent.to_owned()).or_default(),
        };
        match children.get_mut(folder) {
            Some(count) => *count += 1,
            None => { children.insert(folder.to_owned(), 1); }
        }
        parent = folder;
    }
}

fn in_folder(path: &str, folder: &str) -> bool {
    folder.is_empty() || path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

#[test]
fn folders_keep_ancestors_and_distinguish_duplicate_leaf_names() {
    let mut tree = FolderTree::new();
    for file in ["a/1.jpg", "a/同名/2.jpg", "a/同名/子/3.jpg", "ab/同名/4.jpg", "5.jpg"] {
        count_folders(&mut tree, file);
    }
    assert_eq!(tree[""].len(), 2);
    assert_eq!(tree[""]["a"], 3);
    assert_eq!(tree["a"]["a/同名"], 2);
    assert_eq!(tree["ab"]["ab/同名"], 1);
    assert!(in_folder("a/同名/子/3.jpg", "a/同名"));
    assert!(!in_folder("ab/同名/4.jpg", "a"));
    assert!(!in_folder("a/同名副本/1.jpg", "a/同名"));
    assert!(in_folder("5.jpg", ""));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoticeScope { General, Playback, Visual }

struct App {
    client: Client,
    images: Images,
    photos: Vec<Photo>,
    index: HashMap<String, usize>,
    docs: HashSet<String>,
    favorites: HashSet<String>,
    compare: Option<compare::Pair>,
    slides: Option<slides::Slides>,
    orders: [Vec<usize>; 3],
    folders: FolderTree,
    albums: BTreeMap<String, Vec<usize>>,
    album_cards: Vec<panels::Card>,
    filtered: Vec<usize>,
    root: String,
    revision: Value,
    ready: bool,
    connecting_since: Instant,
    opening: Option<opening::Opening>,
    startup_transition: Option<placement::StartupTransition>,
    awaiting_library: bool,
    connection_failed: bool,
    guide_video: bool,
    brand: TextureHandle,
    light_field: TextureHandle,
    hidden: HashSet<String>,
    previous_pages: Option<HashSet<String>>,
    aurora: bool,
    frost: bool,
    searching: bool,
    mode: Mode,
    album: String,
    folder: String,
    search: String,
    visual: String,
    reference: Option<TextureHandle>,
    similar_source: Option<String>,
    rank: Option<std::sync::Arc<Vec<String>>>,
    person: String,
    singles: bool,
    people_log: bool,
    groups: Value,
    trash_failed: bool,
    trash: Value,
    trash_oldest: bool,
    phone: Value,
    rescan_pending: bool,
    phone_status_error: Option<String>,
    usb_status: Value,
    checking_usb: bool,
    usb_confirm: Option<(String,String)>,
    status: Value,
    backup: Value,
    host: String,
    arrival:Option<(String,String,usize,Instant)>,
    undo_person:Option<(Value,Instant)>,
    undo_request:bool,
    returning_photo:Option<(String,String,Instant)>,
    flow: motion::Reflow,
    filter_fade:Option<(Instant,Vec<(String,Rect)>)>,
    layout: LayoutData,
    selecting: bool,
    batch_favorite: bool,
    anchor_pick: Option<String>,
    selection: HashSet<String>,
    zoom_motion: Option<viewer::ZoomMotion>,
    picking_people: bool,
    picked_people: Vec<String>,
    flights: flights::Flights,
    album_aliases: HashMap<String,String>,
    sort: usize,
    density: f32,
    layouts: [mosaic::Style; 2],
    fit_tiles: bool,
    album_width: f32,
    collapsed: bool,
    theme: usize,
    inside: bool,
    dialog: Dialog,
    work: work::Tools,
    msg: String,
    notice_scope: NoticeScope,
    missing_components: Vec<String>,
    history: history::History,
    until: Instant,
    busy: String,
    last: Instant,
    phone_at: Instant,
    view: Option<usize>,
    assistant: assistant::Desk,
    enhance: Option<enhance::Preview>,
    preview_token: String,
    scenery_model: bool,
    show_original: bool,
    return_id: Option<String>,
    return_mark: Option<(usize, Instant)>,
    orientation: viewer::Orientation,
    zoom: f32,
    pan: Vec2,
    face: Option<Rect>,
    start: Option<Pos2>,
    sample: bool,
    hwnd: isize,
    movie: Option<native_video::Session>,
    movie_full: bool,
    movie_volume: f32,
    details: bool,
    clean_view: bool,
    nav: navigation::Navigation,
    tour: usize,
    guide_menu: bool,
    guide_item: Option<String>,
    guide_count: usize,
    guide_book: Option<(String,bool)>,
    saved: Option<guide::Saved>,
    focus_rect: Option<Rect>,
    placement: Option<Value>,
    bench: Option<bench::Run>,
}
impl App {
    fn configure_window(cc: &eframe::CreationContext<'_>) -> isize {
        Self::configure_fonts(&cc.egui_ctx);
        match cc.window_handle().unwrap().as_raw() {
            RawWindowHandle::Win32(w) => w.hwnd.get(),
            _ => 0,
        }
    }
    fn configure_fonts(c:&Context) {
        let mut fonts = FontDefinitions::default();
        for (key, path) in [
            ("yahei", r"C:\Windows\Fonts\msyh.ttc"),
            ("icons", r"C:\Windows\Fonts\segmdl2.ttf"),
            ("symbols", r"C:\Windows\Fonts\seguisym.ttf"),
        ] {
            if let Ok(b) = fs::read(path) {
                fonts
                    .font_data
                    .insert(key.into(), FontData::from_owned(b).into());
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .push(key.into());
            }
        }
        let mut heading = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(data) = fs::read(r"C:\Windows\Fonts\msyhbd.ttc") {
            fonts
                .font_data
                .insert("yahei-bold".into(), FontData::from_owned(data).into());
            heading.insert(0, "yahei-bold".into());
        }
        fonts
            .families
            .insert(FontFamily::Name("heading".into()), heading);
        c.set_fonts(fonts);
    }
    fn new(cc: &eframe::CreationContext<'_>, benchmark: bool) -> Self {
        let c = &cc.egui_ctx;
        let hwnd=Self::configure_window(cc);
        let pref: Value = if benchmark {
            Value::Null
        } else {
            fs::read(prefs())
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        };
        let client = Client::new(c.clone());
        client.get("library");
        let mut app = Self::from_parts(c,hwnd,benchmark,pref,client,Images::new(c.clone()));
        if !benchmark {
            app.opening = Some(opening::Opening::new());
            app.startup_transition = placement::StartupTransition::begin(hwnd);
        }
        if !benchmark && hwnd != 0 && flag(&geometry()["max"]) {
            // Restore the real maximized state only after window creation.
            // The normal rectangle was fitted to the target monitor in placement.
            unsafe { ShowWindow(hwnd, 3); } // SW_MAXIMIZE
        }
        app
    }
    fn from_parts(c:&Context,hwnd:isize,benchmark:bool,pref:Value,client:Client,mut images:Images)->Self {
        let now = Instant::now();
        let empty = String::new;
        let im = image::open(base().join("桌面端/album.ico"))
            .unwrap_or_else(|_| image::DynamicImage::new_rgba8(32, 32))
            .thumbnail(80, 80);
        let brand = c.load_texture(
            "brand",
            ColorImage::from_rgba_unmultiplied(
                [im.width() as _, im.height() as _],
                &im.into_rgba8(),
            ),
            TextureOptions::LINEAR,
        );
        let frost_preview=benchmark && std::env::args().any(|s|s=="--frost");
        let mut a = Self {
            brand,
            light_field:aurora::texture(c),
            hidden:navigation::read_hidden(&pref["hiddenPages"]),
            previous_pages:None,
            aurora:!(benchmark && std::env::args().any(|s|s=="--classic")) && !flag(&pref["classic"]) && !flag(&pref["frost"]) && !frost_preview,
            frost:flag(&pref["frost"]) || frost_preview,
            searching: false,
            client,
            images: {
                images.mask_docs=pref["maskDocuments"].as_bool().unwrap_or(true);
                images
            },
            photos: vec![],
            index: Default::default(),
            docs: Default::default(),
            favorites: Default::default(),
            compare: None,
            slides: None,
            orders: Default::default(),
            folders: Default::default(),
            albums: Default::default(),
            album_cards: Vec::new(),
            filtered: vec![],
            root: empty(),
            revision: Value::Null,
            ready: false,
            connecting_since: now,
            opening: None,
            startup_transition: None,
            awaiting_library: true,
            connection_failed: false,
            guide_video: false,
            mode: All,
            album: empty(),
            folder: empty(),
            search: empty(),
            visual: empty(),
            reference: None,
            similar_source: None,
            rank: None,
            person: empty(),
            singles: false,
            people_log: false,
            groups: Value::Null,
            trash_failed: false,
            trash: Value::Null,
            trash_oldest: false,
            phone: Value::Null,
            rescan_pending: false,
            phone_status_error: None,
            usb_status: Value::Null,
            checking_usb: false,
            usb_confirm: None,
            status: Value::Null,
            backup: Value::Null,
            host: empty(),
            arrival:None,undo_person:None,undo_request:false,returning_photo:None,
            flow: Default::default(),filter_fade:None,
            layout: Default::default(),
            selecting: false,
            batch_favorite: false,
            anchor_pick: None,
            selection: Default::default(),
            zoom_motion: None,
            picking_people: false,
            picked_people: vec![],
            flights: flights::Flights{collages:serde_json::from_value(pref["coverGrids"].clone()).unwrap_or_default(),covers:serde_json::from_value(pref["covers"].clone()).unwrap_or_default(),..Default::default()},
            album_aliases: serde_json::from_value(pref["albumAliases"].clone()).unwrap_or_default(),
            sort: n(&pref["sort"]).min(2),
            album_width: pref["albumWidth"]
                .as_f64()
                .unwrap_or(236.)
                .clamp(125., 450.) as f32,
            collapsed: flag(&pref["collapsed"]),
            layouts: ["timelineLayout","albumLayout"].map(|key| mosaic::Style::read(&pref[key])),
            fit_tiles: flag(&pref["fitTiles"]),
            density: pref["density"].as_f64().unwrap_or(155.).clamp(115., 320.) as f32,
            theme: n(&pref["theme"]).min(2),
            inside: flag(&pref["inside"]),
            dialog: Default::default(),
            work: Default::default(),
            msg: empty(),
            notice_scope: NoticeScope::General,
            missing_components: Vec::new(),
            history: Default::default(),
            until: now,
            busy: empty(),
            last: now,
            phone_at: now,
            view: None,
            assistant: Default::default(),
            enhance: None,
            preview_token: String::new(),
            scenery_model: false,
            show_original: false,
            return_id: None,
            return_mark: None,
            orientation: Default::default(),
            zoom: 1.,
            pan: Vec2::ZERO,
            face: None,
            start: None,
            sample: false,
            hwnd,
            movie: None,
            movie_full: false,
            movie_volume: pref["movieVolume"].as_f64().unwrap_or(0.70).clamp(0.,1.) as f32,
            details: false,
            clean_view: false,
            nav: Default::default(),
            tour: 0,
            guide_menu: false,
            guide_item: None,
            guide_count: 0,
            guide_book: None,
            saved: None,
            focus_rect: None,
            placement: None,
            bench: benchmark.then(bench::Run::new),
        };
        a.appearance(c);
        a
    }
    fn appearance(&mut self, c: &Context) {
        Self::palette(c, self.aurora, self.theme);
        frost::style(c,self.frost);
    }
    fn palette(c:&Context, aurora:bool, theme:usize) {
        c.data_mut(|d|d.insert_temp(Id::new("aurora-mode"),aurora));
        c.all_styles_mut(|s| {
            let v = &mut s.visuals;
            let dark = v.dark_mode;
            let fg = if aurora {
                if dark {Color32::from_rgb(245,246,255)} else {Color32::from_rgb(24,32,65)}
            } else if dark {
                Color32::from_rgb(239, 243, 246)
            } else {
                Color32::from_rgb(35, 46, 51)
            };

            let main = if aurora {
                if dark {Color32::from_rgb(40,46,80)} else {Color32::from_rgb(233,236,255)}
            } else if dark {
                Color32::from_rgb(43, 54, 60)
            } else {
                Color32::from_rgb(235, 241, 240)
            };
            let hover = if aurora {
                if dark {Color32::from_rgb(61,64,117)} else {Color32::from_rgb(213,216,255)}
            } else if dark {
                Color32::from_rgb(53, 71, 76)
            } else {
                Color32::from_rgb(216, 232, 229)
            };
            v.hyperlink_color = match (aurora, dark) {
                (true, true) => Color32::from_rgb(174,191,255),
                (true, false) => Color32::from_rgb(73,73,182),
                (false, true) => Color32::from_rgb(137,219,208),
                (false, false) => Color32::from_rgb(32,106,99),
            };
            v.window_fill = if aurora {
                if dark {Color32::from_rgb(29,34,68)} else {Color32::from_rgb(242,243,255)}
            } else if dark {
                Color32::from_rgb(30, 37, 42)
            } else {
                Color32::WHITE
            };
            v.panel_fill = v.window_fill;
            v.extreme_bg_color = if aurora {
                if dark {Color32::from_rgb(15,18,38)} else {Color32::from_rgb(246,247,255)}
            } else if dark {
                Color32::from_rgb(19, 24, 28)
            } else {
                Color32::from_rgb(245, 248, 247)
            };
            v.window_stroke = Stroke::new(1_f32, main);
            v.window_shadow = Shadow{offset:[0,0], blur:14, spread:0, color:Color32::from_black_alpha(if dark { 52 } else { 20 })};
            v.popup_shadow=Shadow::NONE;
            v.indent_has_left_vline=false;
            v.window_corner_radius = 19.into();
            v.menu_corner_radius = 15.into();
            v.widgets.noninteractive.bg_fill = main;
            v.widgets.noninteractive.weak_bg_fill = main;
            v.widgets.noninteractive.fg_stroke.color = fg;
            v.widgets.noninteractive.bg_stroke.color = main;
            for w in [
                &mut v.widgets.active,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.open,
            ] {
                w.fg_stroke.color = fg;
                w.corner_radius = 15.into();
                w.bg_stroke.color = main;
                w.bg_fill = main;
                w.weak_bg_fill = main;
            }
            v.widgets.hovered.weak_bg_fill = hover;
            v.widgets.hovered.bg_fill = hover;
            v.widgets.hovered.bg_stroke = Stroke::new(
                1.0_f32,
                if aurora {
                    Color32::from_rgb(133,135,212)
                } else if dark {
                    Color32::from_rgb(86, 139, 137)
                } else {
                    Color32::from_rgb(135, 185, 178)
                },
            );
            v.widgets.hovered.expansion = 0.5;
            v.interact_cursor = Some(CursorIcon::PointingHand);
            s.interaction.tooltip_delay = 0.85;
            v.selection.bg_fill = hover;
            v.selection.stroke.color = fg;
            s.spacing.menu_margin = Margin::same(15);
            s.spacing.item_spacing = vec2(9., 8.);
            s.spacing.button_padding = vec2(13., 9.);
            s.spacing.interact_size.y = 30.;
            s.visuals.widgets.inactive.corner_radius = 15.into();
            for (t, v) in [
                (TextStyle::Body, 15.),
                (TextStyle::Button, 14.),
                (TextStyle::Heading, 24.),
            ] {
                s.text_styles.insert(t, FontId::proportional(v));
            }
        });

        c.set_theme(
            [
                ThemePreference::System,
                ThemePreference::Light,
                ThemePreference::Dark,
            ][theme],
        );
    }
    fn save_settings(&self) {
        if self.tour != 0 {return;}
        if self.bench.is_none() {
            let _=fs::write(prefs(),json!({"coverGrids":self.flights.collages,"covers":self.flights.covers,"albumAliases":self.album_aliases,"timelineLayout":self.layouts[0].key(),"albumLayout":self.layouts[1].key(),"fitTiles":self.fit_tiles,"maskDocuments":self.images.mask_docs,"hiddenPages":self.hidden,"classic":!self.aurora,"frost":self.frost,"albumWidth":self.album_width,"collapsed":self.collapsed,"density":self.density,"sort":self.sort,"theme":self.theme,"inside":self.inside,"movieVolume":self.movie_volume}).to_string());
        }
    }
    fn say(&mut self, text: impl Into<String>) {
        self.say_for(NoticeScope::General,text);
    }
    fn clear_notice(&mut self, scope: NoticeScope) {
        if self.notice_scope==scope {
            self.msg.clear();
            self.until=Instant::now();
            self.notice_scope=NoticeScope::General;
        }
    }
    fn missing_component(&self, folder: &str) -> bool {
        self.missing_components.iter().any(|path|path.starts_with(folder))
    }
    fn say_for(&mut self, scope: NoticeScope, text: impl Into<String>) {
        self.notice_scope = scope;
        self.msg = text.into();
        self.until = Instant::now() + Duration::from_secs(5);
    }
    fn install(&mut self, v: &Value) {
        if !flag(&v["ready"]) {
            return;
        }
        self.preview_token = st(&v["token"]);
        self.scenery_model = flag(&v["sceneryModel"]);
        let root = st(&v["root"]);
        let same_album = !root.is_empty() && self.root == root;
        self.root = root;
        self.revision = v["revision"].clone();
        self.ready = true;
        self.guide_video = flag(&v["guideVideo"]);
        let anchor = same_album.then(|| self.browse_anchor()).flatten();
        self.photos = arr(&v["items"]).iter().map(Photo::new).collect();
        if self.rescan_pending && !flag(&v["scanning"]) {
            self.rescan_pending = false;
            self.say(format!("图库已刷新，共 {} 项", self.photos.len()));
        }
        self.missing_components=arr(&v["missing"]).iter().map(st).collect();
        if !self.missing_components.is_empty() && !same_album {
            self.say("部分离线模型缺失，请在相册管理查看清单");
        }
        self.favorites = arr(&v["favorites"]).iter().map(st).collect();
        self.docs = arr(&v["documents"]).iter().map(st).collect();
        self.images.documents.clone_from(&self.docs);
        self.images.enhanced = v["enhanced"].as_object().into_iter().flatten()
            .filter_map(|(k,t)| t.as_str().map(|s| (k.clone(),s.to_owned()))).collect();
        self.images.versions = self.photos.iter().map(|p| (p.id.clone(), p.version.clone())).collect();
        if !self.flights.previous.is_empty() && self.flights.move_at.is_none(){self.flights.move_at=Some(Instant::now());}
        self.index.clear();
        self.folders.clear();
        self.albums.clear();
        for (i, p) in self.photos.iter().enumerate() {
            self.index.insert(p.id.clone(), i);
            count_folders(&mut self.folders, &p.path);
            self.albums.entry(p.album.clone()).or_default().push(i);
        }
        // Keep physical folders authoritative. Ignore links to folders no longer indexed.
        for (i,p) in self.photos.iter().enumerate() {
            for key in p.linked_albums() {
                if let Some(members)=self.albums.get_mut(key) { members.push(i); }
            }
        }
        let photos = &self.photos;
        for (k, o) in self.orders.iter_mut().enumerate() {
            *o = (0..photos.len()).collect();
            o.sort_by(|&a, &b| {
                let (a, b) = (&photos[a], &photos[b]);
                match k {
                    0 => b.date.cmp(&a.date),
                    1 => a.date.cmp(&b.date),
                    _ => a
                        .letter
                        .cmp(&b.letter)
                        .then_with(|| {
                            unsafe { StrCmpLogicalW(a.key.as_ptr(), b.key.as_ptr()) }.cmp(&0)
                        })
                        .then_with(|| a.path.cmp(&b.path)),
                }
            })
        }
        let edited=std::mem::take(&mut self.work.edited) && same_album;
        let top=self.layout.top;
        self.images.refresh_grid(same_album);
        self.work.reload=self.work.grouped();
        self.client.post("studio", json!({"action":"overview","client":"native"}));
        self.rebuild();
        if edited {self.layout.jump=Some(top);}
        self.layout.restore=anchor;
    }
    fn order(&self) -> usize {
        self.sort
    }
    fn group(&self) -> Option<&Value> {
        arr(&self.groups["groups"])
            .iter()
            .find(|g| g["id"] == self.person)
    }
    fn favorite_filter(&self) -> bool {
        self.mode == Favorites || self.search.split_whitespace().any(|s| filter_group(s) == 2)
    }
    fn photo_list(&self) -> bool {
        !self.work.grouped() && (self.mode != Visual || self.rank.is_some())
            && !matches!(self.mode, Albums | Trash | Assistant)
            && (self.mode != People || !self.person.is_empty())
    }
    fn matches_query(&self,p:&Photo,terms:&[SearchTerm<'_>])->bool {
        terms.iter().all(|term| term.matches(p, &self.favorites)
                    || matches!(term, SearchTerm::Text(s) if self.work.has_text(p,s) || self.album_alias(&p.album).to_lowercase().contains(*s)))
    }
    fn rebuild(&mut self) {
        self.picking_people=false;
        self.picked_people.clear();
        self.filter_fade=None;
        let query = self.search.to_lowercase();
        let today = day();
        let terms = search_terms(&query, &today);
        let ids: HashSet<_> = self
            .group()
            .map(|g| arr(&g["ids"]).iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let ok = |i: &usize| {
            let p = &self.photos[*i];
            in_folder(&p.path, &self.folder)
                && (self.album.is_empty() || p.in_album(&self.album))
                && (self.person.is_empty() || ids.contains(p.id.as_str()))
                && (self.mode != Videos || p.video)
                && (self.mode != Favorites || self.favorites.contains(&p.id))
                && (self.mode != Docs || self.docs.contains(&p.id))
                && self.work.matches(p, &self.favorites)
                && self.matches_query(p,&terms)
        };
        self.filtered = if self.mode == Assistant {
            self.assistant.indices(&self.index)
        } else if self.work.grouped() {vec![]} else if let Some(rank) = &self.rank {
            rank.iter()
                .filter_map(|id| self.index.get(id).copied())
                .filter(ok)
                .take(60)
                .collect()
        } else if self.work.scope.is_empty() && terms.is_empty() && self.folder.is_empty() && self.album.is_empty()
            && self.person.is_empty() && !matches!(self.mode, Videos | Docs | Favorites)
        {
            self.orders[self.order()].clone()
        } else {
            self.orders[self.order()]
                .iter()
                .copied()
                .filter(ok)
                .collect()
        };
        if self.mode == Albums {
            self.rebuild_album_cards();
        }
        self.return_mark = None;
        self.return_id = None;
        self.layout = LayoutData {
            jump: Some(0.),
            ..Default::default()
        };
        self.anchor_pick = None;
        self.selection.clear();
        self.selecting = false;
    }
    fn reference_search(&mut self,ctx:&Context,key:Option<String>){
        if !self.busy.is_empty(){self.say("请等待当前操作完成");return;}
        let Some(key)=key else{self.say_for(NoticeScope::Visual,"请使用可读取的图片，或重新复制后粘贴");return};
        self.go(Visual);
        self.reference=assistant::decode_preview(ctx,&key[5..]);
        self.post("visual",json!({"reference":key}));
    }
    fn go(&mut self, m: Mode) {
        self.reset_navigation(m);
        self.rebuild();
    }
    fn reset_navigation(&mut self,m:Mode){
        self.clear_notice(NoticeScope::Visual);
        self.clear_slide_warning();
        self.work.clear_scope();
        self.flights.lift=None;
        self.flights.previous.clear();
        self.flights.still=None;
        self.flights.book=None;
        self.arrival=None;
        self.returning_photo=None;
        self.mode = m;
        self.people_log=false;
        self.searching = false;
        self.folder.clear();
        self.album.clear();
        self.person.clear();
        self.search.clear();
        self.rank = None;
        self.similar_source=None;
        self.visual.clear();
        self.reference=None;
        if m == People {
            self.client.get("people")
        }
        if m == Trash {
            self.trash_failed=false;
            self.client.get("trash")
        }
    }
    fn toggle_favorites(&mut self, ids: Vec<String>,batch:bool) {
        if ids.is_empty() || self.tour != 0 || !self.busy.is_empty() { return; }
        let value = ids.iter().any(|key| !self.favorites.contains(key));
        self.post("favorites", json!({"ids":ids, "value":value}));
        self.batch_favorite=batch && self.busy=="favorites";
    }
    fn post(&mut self, k: &str, mut b: Value) {
        if self.tour != 0 && k!="guide-video" {return;} // Only the explicit local demo is allowed.
        if self.busy.is_empty() {
            if k == "person-name" || k == "person-correct" && flag(&b["undo"]) {
                b["peopleVersion"] = self.groups["revision"].clone();
            } else if matches!(k, "restore" | "purge") {
                let ids:HashSet<_>=arr(&b["ids"]).iter().filter_map(Value::as_str).collect();
                let mut stamps=json!({});
                for row in arr(&self.trash) {
                    if let Some(id)=row["trashId"].as_str().filter(|id|ids.contains(id)){
                        stamps[id]=row["trashVersion"].clone();
                    }
                }
                b["versions"]=stamps;
            } else if k == "cross-review" && b["action"] == "remove" {
                b["versions"] = row_versions(&self.dialog.cross["items"], "key", "version");
            } else if matches!(k, "studio" | "favorites" | "rename" | "move" | "delete" | "person-sample" | "person-correct") {
                b["versions"] = selected_versions(&self.images.versions, &b);
            }
            if b["versions"].is_object() {
                let field = if k == "cross-review" { "keys" } else { "ids" };
                let missing = arr(&b[field]).iter().chain(b.get("id"))
                    .filter(|id| st(&b["versions"][st(id)]).is_empty()).count();
                if missing > 0 {
                    self.say(format!("有 {missing} 项缺少版本，整批未执行。请升级并重启相册服务，刷新后重新选择。"));
                    return;
                }
            }
            // Keep the backend version check above, but distinguish the reply
            // from background studio status and overview requests.
            let route=if k=="studio" && b["action"]=="edit" && self.dialog.kind=="标签与备注" {
                "annotation"
            } else {k};
            if k=="person-correct"{self.undo_request=flag(&b["undo"]);}
            if k == "cross-review" {
                self.dialog.reviewing_phone = b["action"] == "phone";
            }
            self.busy = route.into();
            self.client.post(route, b);
        }
    }
    fn phone_cmd(&mut self, action: &str) {
        self.phone_at = Instant::now();
        self.post("phone", json!({"action":action,"host":self.host,"usbKey":self.usb_status["active"]}));
    }
    fn receive(&mut self, c: &Context) {
        while let Ok((op, res)) = self.client.rx.try_recv() {
            if op == "library" && !self.ready {
                self.awaiting_library = false;
                self.connection_failed = res.is_err();
            }
            if op == "usb-status" {
                self.checking_usb = false;
                self.usb_status = res.unwrap_or_else(|err| json!({"available":false,"reason":err}));
                continue;
            }
            let busy = self.busy == op;
            if busy {
                self.busy.clear()
            }
            // A failed review invalidates its preview, not the user's current page.
            if op == "cross-review" && self.dialog.kind == "相册管理" && self.dialog.option == 4 {
                self.dialog.apply_review(res);
                continue;
            }
            let batch_favorite=busy && op=="favorites" && std::mem::take(&mut self.batch_favorite);
            let v = match res {
                Ok(v) => v,
                Err(err) => {
                    if op=="phone" && !busy {
                        // A status poll is background work. Avoid repeating a toast on
                        // every retry or offering stale connection controls.
                        self.phone_status_error=Some(err);
                        continue;
                    }
                    if op=="trash" { self.trash_failed=true; }
                    if op=="annotation" && self.dialog.kind=="标签与备注" {
                        self.dialog.editor.status=format!("未保存 · {err}");
                        continue;
                    }
                    if op == "studio" && self.dialog.kind == "最近操作" && busy {
                        self.history.failed(err);
                        continue;
                    }
                    if op=="visual" {
                        if self.mode==Visual {self.say_for(NoticeScope::Visual,err);}
                    } else if self.ready || busy {
                        self.say(err)
                    }
                    if busy && matches!(op.as_str(), "rename" | "move" | "delete" | "restore" | "purge" | "person-sample" | "person-correct" | "person-name") {
                        self.close_view();
                        self.dialog = Default::default();
                        self.selection.clear();
                        self.selecting = false;
                        self.client.get("library");
                        self.client.get("trash")
                    }
                    continue;
                }
            };
            match op.as_str() {
                "cross-review" => {} // The user left this page while the request was in flight.
                "library" => {
                    if self.tour == 0
                        && self.view.is_none() && self.compare.is_none() && self.slides.is_none()
                        && self.dialog.kind.is_empty()
                        && !self.selecting
                    {
                        self.install(&v)
                    }
                }
                "status" => {
                    if self.ready
                        && self.tour == 0
                        && (self.rescan_pending || self.work.edited || self.revision != v["revision"])
                        && !flag(&v["scanning"])
                        && self.view.is_none() && self.compare.is_none() && self.slides.is_none()
                        && !self.selecting
                        && self.dialog.kind.is_empty()
                    {
                        self.client.get("library");
                        if self.mode == People {
                            self.client.get("people")
                        }
                    }
                    self.status = v
                }
                "trash" if v.is_array() && !matches!(self.dialog.kind.as_str(),"恢复文件"|"永久删除") => {
                    self.trash_failed=false;
                    self.trash=v;
                    if let Some(items)=self.trash.as_array_mut(){
                        items.sort_by(|a,b|b["deletedAt"].as_str().cmp(&a["deletedAt"].as_str()));
                        if self.trash_oldest { items.reverse(); }
                        if self.mode==Trash && self.selecting {
                            let keys:HashSet<_>=items.iter().map(|r|st(&r["trashId"])).collect();
                            self.selection.retain(|key|keys.contains(key));
                        }
                    }
                },
                "backup-status" => self.backup = v,
                "phone" => {
                    self.phone_status_error=None;
                    if flag(&self.phone["running"]) && !flag(&v["running"]) {
                        self.say("同步结束，请查看同步结果");
                        self.revision = Value::Null
                    }
                    let choices = arr(&v["choices"]);
                    if flag(&v["active"]) && !flag(&v["usb"]) {
                        self.host = st(&v["host"]);
                    } else if !choices.iter().any(|item| item[0] == self.host) {
                        self.host = choices.first().map(|item| st(&item[0])).unwrap_or_default();
                    }
                    self.phone = v
                }
                "people" => {
                    if self.groups["revision"]!=v["revision"] && !self.picked_people.is_empty(){
                        self.picked_people.clear();
                        self.say("人物分组已更新，请重新选择");
                    }
                    self.groups = v;
                    if !self.person.is_empty() && !self.selecting && self.view.is_none() && self.compare.is_none() && self.slides.is_none() {
                        self.rebuild()
                    }
                }
                "favorites" => {
                    let added = flag(&v["value"]);
                    for id in arr(&v["ids"]).iter().map(st) {
                        if added { self.favorites.insert(id); } else { self.favorites.remove(&id); }
                    }
                    if batch_favorite && self.selecting && self.view.is_none() && self.compare.is_none()
                        && self.slides.is_none() && same_selection(&self.selection,arr(&v["ids"]).iter().filter_map(Value::as_str)) {
                        self.finish_selection();
                    }
                    // Keep an open comparison or viewer stable until the user leaves.
                    if self.revision == v["previous"] {
                        self.revision = v["revision"].clone();
                    }
                    if self.favorite_filter() && self.view.is_none() && self.compare.is_none() && self.slides.is_none() {
                        self.rebuild();
                    }
                    if self.view.is_none() || arr(&v["ids"]).len()>1 {
                        self.say(if added {"已收藏"} else {"已取消收藏"});
                        self.until = Instant::now() + Duration::from_millis(950);
                    }
                }
                "annotation" => self.annotation_saved(v),
                "studio" => self.work_response(v),
                "scenery-change" => {
                    let key = st(&v["id"]);
                    let ticket = st(&v["ticket"]);
                    if !flag(&v["ok"]) || self.images.versions.get(&key).map(String::as_str) != v["version"].as_str() {
                        self.say("版本已变化，请刷新相册");
                        continue;
                    }
                    if v["action"] == "save" {
                        if let Some(panel) = &mut self.enhance {panel.committed(&ticket);}
                        self.images.enhanced.insert(key, ticket);
                        self.say("增强版已保存在电脑，原图保留 · 未备份");
                    } else if v["action"] == "remove" {
                        self.images.enhanced.remove(&key);
                        self.say("已移除增强版，原图保留");
                    }
                    self.enhance = None;
                    self.show_original = false;
                    self.images.clear_large();
                    self.images.retry();
                    if v["action"] == "save" {
                        self.zoom = 1.;
                        self.pan = Vec2::ZERO;
                    }
                    c.request_repaint();
                }
                "guide-video" => self.say("已打开演示视频"),
                "similar" => self.show_similar(&v),
                "visual" => {
                    if self.mode == Visual {
                        if flag(&v["reference"])!=self.reference.is_some(){continue;}
                        let ids=if self.reference.is_some(){
                            if arr(&v["ids"]).is_empty(){self.say_for(NoticeScope::Visual,st(&v["note"]));}
                            &v["ids"]
                        }else{&v};
                        self.similar_source=None;
                        self.rank = Some(arr(ids).iter().map(st).collect::<Vec<_>>().into());
                        self.rebuild()
                    }
                }
                "rescan" => {
                    if self.dialog.kind == "相册管理" {
                        self.dialog = Default::default();
                    }
                    self.rescan_pending = true;
                    self.last = Instant::now();
                    self.say("正在检查新文件");
                    self.revision = Value::Null
                }
                "rename" | "move" | "delete" | "restore" | "purge" => {
                    self.close_view();
                    self.dialog = Default::default();
                    self.selection.clear();
                    self.selecting = false;
                    self.client.get("library");
                    self.client.get("trash");
                    if op=="rename"{self.say("✓ 已保存文件名")}else if op=="move"&&arr(&v["completed"]).is_empty(){self.say("所选文件已在目标目录，没有移动")}else{self.say(format!("已处理 {} 项", arr(&v["completed"]).len()))}
                }
                "person-name" | "person-sample" | "person-correct" => {
                    if flag(&v["confirm"]) {
                        self.dialog.confirm = true;
                        continue;
                    }
                    self.close_view();
                    self.dialog = Default::default();
                    self.selection.clear();
                    self.selecting = false;
                    if op == "person-sample" {
                        self.groups = v["people"].clone();
                        if let Some(id) = v["group"].as_str() {
                            self.go(People);
                            self.person = id.to_owned();
                        }
                    } else if op == "person-correct" {
                        if std::mem::take(&mut self.undo_request) && self.mode==People && motion::enabled(){
                            self.returning_photo=restored_member(&self.groups,&v).map(|(gid,id)|(gid,id,Instant::now()));
                        }
                        self.groups = v
                    }
                    if !self.person.is_empty() && self.group().is_none() {
                        self.person.clear()
                    }
                    self.client.get("people");
                    self.rebuild();
                    self.undo_person=None;
                    if op=="person-correct" && flag(&self.groups["canUndo"]) && !self.groups["revision"].is_null(){
                        self.until=Instant::now();
                        self.undo_person=Some((self.groups["revision"].clone(),Instant::now()));
                    }else{self.say("人物资料已更新，原文件未移动")}

                }
                _ => {}
            }
        }
        let period = Duration::from_millis(if !self.ready {
            if self.connecting_since.elapsed() >= Duration::from_secs(5) { 1000 } else { 200 }
        } else if self.rescan_pending && self.dialog.kind.is_empty() && !flag(&self.status["scanning"]) {
            750
        } else {
            4000
        });
        if self.last.elapsed() >= period {
            self.last = Instant::now();
            if !self.ready {
                // Cold starts may need several paginated reads. Keep only one in flight.
                if !self.awaiting_library {
                    self.awaiting_library = true;
                    self.client.get("library");
                }
            } else {
                self.client.get("status");
                if self.mode == People
                    && self.person.is_empty()
                    && n(&self.groups["done"]) < n(&self.groups["total"])
                {
                    self.client.get("people")
                }
                if self.work.running && self.busy.is_empty() {
                    self.client.post("studio",json!({"action":"status","client":"native"}));
                }
                if self.dialog.kind == "相册管理" {
                    self.client.get("backup-status")
                }
            }
        }
        if self.phone_at.elapsed() > Duration::from_secs(3)
            && (self.dialog.kind == "连接手机" || flag(&self.phone["running"]))
            && self.busy.is_empty()
        {
            self.phone_at = Instant::now();
            self.client.post("phone", json!({"action":"status"}));
        }
        let mut delay = period.saturating_sub(self.last.elapsed());
        if self.dialog.kind == "连接手机" || flag(&self.phone["running"]) {
            delay = delay.min(Duration::from_secs(3).saturating_sub(self.phone_at.elapsed()).max(Duration::from_millis(200)));
        }
        if self.until > Instant::now() {
            delay = delay.min(self.until.saturating_duration_since(Instant::now()));
        }
        c.request_repaint_after(delay);
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if assistant::take_paste() && raw.focused && self.dialog.kind.is_empty() && self.view.is_none() {
            let used=if self.mode==Assistant {self.assistant.paste_picture(ctx)}
                else if self.mode==Visual && !self.searching {
                    if let Some(key)=assistant::clipboard_reference(){self.reference_search(ctx,Some(key));true}else{false}
                }else{false};
            if used{raw.events.retain(|event| !matches!(event,Event::Paste(_)));}
        }
        if let Some(test) = &self.bench {
            test.layout_input(raw)
        }
    }
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        if self.bench.is_none() {
            c.input(|i|{
            let v=i.viewport();
            if v.minimized==Some(true)||v.fullscreen==Some(true){return}
            if v.maximized==Some(true){
              if self.placement.is_none(){self.placement=Some(geometry())}
              if let Some(saved)=self.placement.as_mut(){saved["max"]=json!(true)}
            }else if let (Some(r),Some(pos))=(v.inner_rect,v.outer_rect){
              if r.width()>=880.&&r.height()>=540.{
               self.placement=Some(json!({"width":r.width(),"height":r.height(),"x":pos.left(),"y":pos.top(),"max":false}))
              }
            }
          });
        }
        self.receive(c);
        self.assistant_tick(c);
        self.images.update(c);
        if self.startup_transition.is_some() {
            if self.connecting_since.elapsed() >= Duration::from_millis(500) {
                self.startup_transition = None;
            } else {
                c.request_repaint_after(Duration::from_millis(100));
            }
        }
        self.draw_navigable(c);
        motion::show_hint(c);
        self.images.finish_frame();
        if let Some(mut run) = self.bench.take() {
            run.step(self, c);
            self.bench = Some(run)
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.assistant.flush(&self.preview_token);
        if let Some(v) = &self.placement {
            let _ = fs::write(base().join("原生端/window.json"), v.to_string());
        }
        self.stop_player()
    }
}
fn geometry() -> Value {
    fs::read(base().join("原生端/window.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or(json!({}))
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn SetForegroundWindow(handle: isize) -> i32;
    fn IsIconic(handle: isize) -> i32;
    fn ShowWindow(handle: isize, cmd: i32) -> i32;
}
fn main() {
    if std::env::args().nth(1).as_deref()==Some("--player") {
        player_window::run();
    } else {
        gallery();
    }
    native_video::drain();
}
fn gallery() {
    let bench = std::env::args().any(|s| s == "--bench" || s == "--design" || s == "--smoke");
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([1150., 740.])
        .with_min_inner_size([890., 550.])
        .with_decorations(false)
        .with_active(!bench);
    if !bench {
        let name: Vec<_> = "时光相册 · 原生版".encode_utf16().chain([0]).collect();
        unsafe {
            let handle = FindWindowW(std::ptr::null(), name.as_ptr());
            if handle != 0 {
                if IsIconic(handle) != 0 {
                    ShowWindow(handle, 9);
                }
                SetForegroundWindow(handle);
                return;
            }
        }

    }
    // Start once, after the existing-window check. Let the backend load
    // alongside graphics and fonts, without delaying the first frame.
    session();
    if let Ok(bytes) = fs::read(base().join("桌面端/album.ico")) {
        if let Ok(ic) = eframe::icon_data::from_png_bytes(&bytes) {
            viewport = viewport.with_icon(ic)
        }
    }
    let opt = eframe::NativeOptions {
        viewport,
        window_builder: (!bench).then(|| Box::new(placement::restore) as eframe::WindowBuilderHook),
        vsync: true,
        event_loop_builder:Some(Box::new(|builder|{
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_msg_hook(assistant::observe_paste);
        })),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "时光相册 · 原生版",
        opt,
        Box::new(move |cc| Ok(Box::new(App::new(cc, bench)))),
    ) {
        let _ = fs::write(base().join("原生端/启动错误.txt"), e.to_string());
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    #[test]
    fn small_files_do_not_display_as_empty_megabytes() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(321), "321 B");
        assert_eq!(fmt_size(1536), "1.5 KB");
        assert_eq!(fmt_size(1048576), "1.0 MB");
        assert_eq!(fmt_size(1073741824), "1.00 GB");
    }
    #[test]
    fn flexible_calendar_search() {
        let p=Photo::new(&json!({"date":"2024-02-09 18:30:00","name":"海边.jpg","path":"相机/海边.jpg"}));
        let check=|q:&str|search_terms(q,"2026-08-09").iter().all(|x|x.matches(&p,&HashSet::new()));
        for q in ["2024-2-9","2024.2.09","2024/02/9","20240209","2024年2月9号","2024 年 2 月 9 日","2024 / 02 / 09","202402","2024年2月","2月9日","02-09","2/9","2024.2.3 至 2024/2/9","20240209..20240212","2024-2-9 海边"] {
            assert!(check(q),"{q}");
        }
        for q in ["2024-2-8","2024-2-29","2月8日","2024/2/10~2024/2/11","20240230","2024/2/30"] {assert!(!check(q),"{q}");}
        for q in ["IMG_20240209.jpg","123","20240209.png","旅行2024","2024年会"] {assert!(matches!(search_terms(q,"2026-08-09")[0],SearchTerm::Text(_)));}
    }
    #[test]
    fn date_windows_include_both_ends_and_respect_leap_days() {
        let favorite = HashSet::new();
        let matches = |q: &str, date: &str| {
            let p = Photo::new(&json!({"date": date}));
            search_terms(q, "2024-03-06").iter().all(|w| w.matches(&p, &favorite))
        };
        assert!(matches("近7天", "2024-02-29 06:50"));
        assert!(matches("近30天", "2024-02-06"));
        assert!(!matches("近7天", "2024-02-28"));
        assert!(!matches("近7天", "2024-03-07"));
        assert!(matches("2024-02-29..2024-03-06", "2024-03-06 23:59"));
        assert!(!matches("2024-02-30..2024-03-06", "2024-03-01"));
        assert_eq!(toggle_filter("昨天 杭州 仅照片", "近7天"), "杭州 仅照片 近7天");
        assert!(!valid_iso_day("年年年1"));
    }
    #[test]
    fn smart_filters_preserve_words_and_switch_exclusive_terms() {
        let q = toggle_filter("杭州 2025年8月 仅视频 未收藏", "仅截屏");
        assert_eq!(toggle_filter(&q, "已收藏"), "杭州 2025年8月 仅截屏 已收藏");
        assert_eq!(toggle_filter(&q, "未收藏"), "杭州 2025年8月 仅截屏");
        let p = Photo::new(&json!({"name":"Screenshot_001.PNG","path":"视频/phone.png","id":"s",
            "place":"杭州","date":"2025-08-01","size":10_000_000,"video":false}));
        let favs = HashSet::from([String::from("s")]);
        let matches = |q: &str| search_terms(q, "2026-08-01").iter().all(|w| w.matches(&p, &favs));
        assert!(matches("杭州 2025年8月 已收藏 仅照片 仅截屏 有地点 大文件 格式：.png 往年今日"));
        assert!(!matches("未收藏"));
        assert!(!matches("仅视频"));
        assert!(!matches("格式:jpg"));
        assert!(is_screenshot("pic.jpg", "foo/Screen Shots"));
        assert!(!is_screenshot("pic.jpg", "foo/Screenshots2020"));
    }
    #[test]
    fn binds_selection_and_sample_to_displayed_items() {
        let snapshot = HashMap::from([("a".into(), "old".into()), ("b".into(), "v".into())]);
        assert_eq!(selected_versions(&snapshot, &json!({"ids":["a","missing"]})), json!({"a":"old"}));
        assert_eq!(selected_versions(&snapshot, &json!({"id":"b"})), json!({"b":"v"}));
        assert_eq!(row_versions(&json!([{"trashId":"r","trashVersion":"s"}]),"trashId","trashVersion"), json!({"r":"s"}));
        assert_eq!(row_versions(&json!([{"key":"u","version":"v"}]),"key","version"), json!({"u":"v"}));
    }
    #[test]
    fn matches_place_date_and_anniversaries() {
        let p = Photo::new(&json!({"date":"2024-02-29 15:00:00", "place":"厦门", "path":"A/2023-02-28.jpg"}));
        let test = |s: &str, today: &str| search_terms(s, today).iter().all(|w| w.matches(&p, &HashSet::new()));
        assert!(test("厦门 2024年2月29日 照片", "2024-05-11"));
        assert!(test("昨天", "2024-03-01"));
        assert!(test("往年今日", "2028-02-29"));
        assert!(!test("往年今日", "2024-02-29"));
        assert!(!test("2023年2月28日", "2024-03-01"));
        assert!(!test("厦门 视频", "2024-03-01"));
        assert_eq!(yesterday("2026-01-01"), "2025-12-31");
    }
    #[test]
    fn texture_keys_are_versioned() {
        let mut images = Images::new(Context::default());
        assert_eq!(images.versioned("a"),"a?v=unknown");
        images.versions.insert("a".into(),"1".into());
        let first = images.versioned("a");
        images.versions.insert("a".into(),"2".into());
        assert_ne!(first,images.versioned("a"));
    }
}

// Compare confirmed membership only. A rename, failed undo, or missing
// binding must never animate an arbitrary photo into somebody's group.
fn restored_member(before:&Value,after:&Value)->Option<(String,String)>{
    let old:HashMap<_,_>=arr(&before["groups"]).iter().filter_map(|g|Some((g["id"].as_str()?,g))).collect();
    for group in arr(&after["groups"]){
        let Some(gid)=group["id"].as_str() else{continue};
        let previous=old.get(gid).map(|g|arr(&g["ids"])).unwrap_or_default();
        if previous.len()>=arr(&group["ids"]).len(){continue}
        let known:HashSet<_>=previous.iter().filter_map(Value::as_str).collect();
        if let Some(id)=arr(&group["ids"]).iter().filter_map(Value::as_str).find(|id|!known.contains(id)){
            return Some((gid.into(),id.into()))
        }
    }
    None
}
#[test]
fn undo_animation_only_uses_returned_members(){
    let old=json!({"groups":[{"id":"p","ids":["a"]}]});
    let new=json!({"groups":[{"id":"p","ids":["a","b"]}]});
    assert_eq!(restored_member(&old,&new),Some(("p".into(),"b".into())));
    assert_eq!(restored_member(&new,&old),None);
    assert_eq!(restored_member(&old,&old),None);
}

#[test]
fn linked_folder_membership_keeps_the_physical_source_and_ignores_self_links() {
    let photo=Photo::new(&json!({"album":"来源/相机","notes":{
        "folderAlbums":["来源/相机","手机/旅行","电脑/旅行","",null],
        "albums":["家人"]
    }}));
    assert_eq!(photo.linked_albums().collect::<Vec<_>>(),["手机/旅行","电脑/旅行"]);
    for name in ["来源/相机","手机/旅行","电脑/旅行"] {assert!(photo.in_album(name));}
    assert!(!photo.in_album("旅行"));
    assert!(!photo.in_album("家人"));
    assert_eq!(photo.album,"来源/相机");
}
