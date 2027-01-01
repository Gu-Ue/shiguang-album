use super::*;

pub(super) struct Slides {
    photos: Vec<usize>,
    at: usize,
    seconds: u64,
    repeat: bool,
    playing: bool,
    due: Option<Instant>,
    remaining: Option<Duration>,
    reveal: Option<Instant>,
}

impl Slides {
    fn new(photos: Vec<usize>) -> Self {
        Self {
            playing: photos.len() > 1,
            photos,
            at: 0,
            repeat: false,
            seconds: 5,
            due: None,
            remaining: None,
            reveal: None,
        }
    }
    fn next(&self) -> Option<usize> {
        if self.at + 1 < self.photos.len() {
            Some(self.at + 1)
        } else if self.repeat && self.photos.len() > 1 {
            Some(0)
        } else {
            None
        }
    }
    fn step(&mut self, forward: bool) {
        self.due = None;
        self.remaining = None;
        let target = if forward {
            self.next()
        } else if self.at > 0 {
            Some(self.at - 1)
        } else if self.repeat {
            Some(self.photos.len() - 1)
        } else {
            None
        };
        if let Some(i) = target {
            self.at = i;
            self.reveal = None;
        }
        if self.next().is_none() {
            self.playing = false;
        }
    }
    fn toggle(&mut self) {
        if self.photos.len() == 1 {
            return;
        }
        if self.playing { self.pause(Instant::now()); return; }
        self.playing = true;
        if self.playing && self.next().is_none() {
            self.at = 0;
            self.remaining = None;
            self.reveal = None;
        }
    }
    fn pause(&mut self,now:Instant) {
        if let Some(due)=self.due.take(){self.remaining=Some(due.saturating_duration_since(now));}
        self.playing=false;
    }
    fn progress(&self,now:Instant)->f32 {
        let left=self.due.map(|d|d.saturating_duration_since(now)).or(self.remaining);
        left.map_or(0.,|dur|1.-(dur.as_secs_f32()/self.seconds as f32).clamp(0.,1.))
    }
    // A slow photo gets the same reading time as a cached one.
    fn tick(&mut self, now: Instant, ready: bool) -> Option<Duration> {
        if !ready || !self.playing {
            self.due = None;
            return None;
        }
        let due = *self
            .due
            .get_or_insert_with(||now + self.remaining.take().unwrap_or(Duration::from_secs(self.seconds)));
        if now >= due {
            self.step(true);
            return Some(Duration::ZERO);
        }
        Some(due - now)
    }
}

const NO_SLIDES: &str = "没有可播放的照片。已跳过视频、疑似证件和缺少预览的项目";

impl App {
    pub(super) fn clear_slide_warning(&mut self) {
        if self.msg == NO_SLIDES {
            self.until = Instant::now();
        }
    }
    pub(super) fn start_slides(&mut self) {
        if self.view.is_none() {
            self.start_slides_at(None);
        }
    }

    // Keep the viewer and its selection intact while the slideshow owns the screen.
    pub(super) fn start_slides_at(&mut self, origin: Option<usize>) {
        if !self.ready
            || self.tour != 0
            || !self.busy.is_empty()
            || !self.dialog.kind.is_empty()
            || (!self.photo_list() && self.mode != Assistant)
            || self.view.and_then(|j| self.filtered.get(j).copied()) != origin
            || self.compare.is_some()
            || self.slides.is_some()
        {
            return;
        }
        let photos: Vec<_> = self
            .filtered
            .iter()
            .copied()
            .filter(|i| {
                let p = &self.photos[*i];
                !p.video && !p.no_memory
                    && !p.version.is_empty()
                    && !self.docs.contains(&p.id)
                    && (self.selection.is_empty() || self.selection.contains(&p.id))
            })
            .collect();
        if photos.is_empty() {
            self.say(NO_SLIDES);
            return;
        }
        let mut slides = Slides::new(photos);
        if let Some(index) = origin {
            let Some(at) = slides.photos.iter().position(|&i| i == index) else {
                self.say("当前照片不在可播放范围内，请先检查选片或回忆设置");
                return;
            };
            slides.at = at;
            slides.playing = slides.next().is_some();
        }
        self.clear_slide_warning();
        self.slides = Some(slides);
    }

    pub(super) fn slides_view(&mut self, c: &Context) {
        let mut s = self.slides.take().unwrap();
        let was_playing=s.playing;
        let mut close = c.input(|i| {
            if !i.focused {
                s.pause(Instant::now());
            } else if i.key_pressed(Key::Space) {
                s.toggle();
            } else if i.key_pressed(Key::ArrowLeft) {
                s.step(false);
            } else if i.key_pressed(Key::ArrowRight) {
                s.step(true);
            }
            i.key_pressed(Key::Escape) || i.pointer.button_pressed(PointerButton::Extra1)
        });
        let bg=Color32::TRANSPARENT;
        let dim=c.style().visuals.text_color().gamma_multiply(0.83);
        TopBottomPanel::bottom("slide_controls")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(if self.frost{frost::tint(c.style().visuals.dark_mode,128)}else{c.style().visuals.panel_fill})
                    .inner_margin(12),
            )
            .show(c, |u| {

                u.spacing_mut().interact_size.y = 36.;
                u.spacing_mut().button_padding = vec2(11., 7.);
                u.horizontal(|u| {
                    let center = u.available_rect_before_wrap().center().x;
                    close |= crate::ui::back_button(u,"返回上一页  Esc").clicked();
                    // Leave a stable centre for playback as the index changes digit count.
                    u.add_space((center - 232. - u.next_widget_position().x).max(12.));
                    let many = s.photos.len() > 1;
                    if u.add_enabled(s.at > 0 || (many && s.repeat), Button::new("上一张"))
                        .clicked()
                    {
                        s.step(false);
                    }
                    let icon_click=u.add_enabled_ui(many,|u| motion::play_icon(u,s.playing,s.progress(Instant::now()))).inner;
                    let label = if s.playing {
                        "暂停"
                    } else if s.next().is_none() && many {
                        "重播"
                    } else {
                        "播放"
                    };
                    if u.add_enabled(
                        many,
                        Button::new(RichText::new(label).color(u.visuals().window_fill))
                            .fill(u.visuals().hyperlink_color)
                            .min_size(vec2(66., 34.)),
                    )
                    .on_hover_text("空格键")
                    .clicked() || icon_click && many
                    {
                        s.toggle();
                    }
                    if u.add_enabled(s.next().is_some(), Button::new("下一张"))
                        .clicked()
                    {
                        s.step(true);
                    }
                    u.add_space(6.);
                    for sec in [3, 5, 8] {
                        if u.selectable_label(s.seconds == sec, format!("{sec} 秒"))
                            .clicked()
                        {
                            s.seconds = sec;
                            s.remaining=None;
                            s.due = None;
                        }
                    }
                    u.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1_f32, dim.gamma_multiply(0.7));
                    if u.add(crate::ui::option_switch(&mut s.repeat,"循环",true)).changed() && s.next().is_none() {
                        s.playing = false;
                    }
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        let photo = &self.photos[s.photos[s.at]];
                        u.label(RichText::new(format!("{} / {}", s.at + 1, s.photos.len())).color(dim))
                            .on_hover_text(&photo.name);
                        if u.available_width() > 110. {
                            u.add_space(6.);
                            u.label(RichText::new(photo.date.get(..10).unwrap_or("")).color(dim));
                        }
                    });
                });
            });
        if close {
            self.images.clear_large();
            c.request_repaint();
            return;
        }

        let now = Instant::now();
        let key = |i: usize| self.images.versioned(&self.photos[s.photos[i]].id);
        let id = key(s.at);
        let path = format!("/fit/1600x1000/{id}");
        let next = s
            .next()
            .map(|i| format!("/fit/1600x1000/{}", key(i)))
            .unwrap_or_default();
        self.images.set_pair(&path, &next);
        let full = self.images.image(path.clone());
        let thumb = format!("/thumb/{id}");
        let image = full.or_else(|| self.images.image(thumb.clone()));
        let ready = full.is_some()
            || (self.images.failed(&path) && (image.is_some() || self.images.failed(&thumb)));
        if ready && !next.is_empty() && s.playing {
            self.images.image(next);
        }

        CentralPanel::default()
            .frame(Frame::new().fill(bg))
            .show(c, |u| {
                let area = u.max_rect().shrink(6.);
                if s.photos.len()>1 && u.interact(area,Id::new("slide play area"),Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked(){s.toggle();}
                if let Some((texture, size)) = image {
                    let scale = (area.width() / size.x).min(area.height() / size.y);
                    let rect = Rect::from_center_size(area.center(), size * scale);
                    let age = now
                        .duration_since(*s.reveal.get_or_insert(now))
                        .as_secs_f32();
                    let opacity = (age / 0.18).clamp(0., 1.);
                    if opacity < 1. {
                        c.request_repaint_after(Duration::from_millis(16));
                    }
                    u.painter().image(
                        texture,
                        rect,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE.gamma_multiply(opacity),
                    );
                } else {
                    u.painter().text(
                        area.center(),
                        Align2::CENTER_CENTER,
                        if ready {
                            "这张照片暂时无法预览"
                        } else {
                            "正在加载…"
                        },
                        FontId::proportional(17.),
                        dim,
                    );
                }
            });
        let phase=motion::value(c,Id::new("slide phase"),s.playing as u8 as f32,0.18);
        let feedback=motion::linger(c,Id::new("slide feedback"),was_playing!=s.playing && motion::enabled(),0.48);
        if feedback>0. {
            let p=c.layer_painter(LayerId::new(Order::Tooltip,Id::new("slide indicator")));
            let center=c.screen_rect().center()-vec2(0.,28.);
            p.circle_filled(center,36.,Color32::from_black_alpha(174).gamma_multiply(feedback));
            motion::ring(&p,center,34.,s.progress(now),dim.gamma_multiply(feedback));
            motion::playback_shape(&p,center,phase,1.95,Color32::WHITE.gamma_multiply(feedback));
        }
        if let Some(wait) = s.tick(now, ready) {
            let wait=if motion::enabled(){wait.min(Duration::from_millis(50))}else{wait};
            c.request_repaint_after(wait);
        }
        self.slides = Some(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_freezes_the_progress_ring_and_resumes_the_same_interval(){
        let mut s=Slides::new(vec![0,1,2]);
        let t=Instant::now();
        s.tick(t,true);
        s.pause(t+Duration::from_secs(2));
        assert!((s.progress(t+Duration::from_secs(20))-0.4).abs()<0.001);
        s.toggle();
        assert_eq!(s.tick(t+Duration::from_secs(25),true),Some(Duration::from_secs(3)));
        s.step(true);
        assert_eq!(s.progress(t),0.);
    }
    #[test]
    fn timer_starts_only_when_ready_and_stops_at_the_last_photo() {
        let mut s = Slides::new(vec![2, 1, 4]);
        let t = Instant::now();
        let d = Duration::from_secs(5);
        assert_eq!(s.tick(t, false), None);
        assert_eq!(s.tick(t + d, true), Some(d));
        s.tick(t + d * 2, true);
        assert_eq!(s.at, 1);
        s.toggle();
        assert_eq!(s.tick(t + d * 8, true), None);
        s.toggle();
        assert_eq!(s.tick(t + d * 9, true), Some(d));
        s.tick(t + d * 10, true);
        assert_eq!(s.at, 2);
        assert!(!s.playing);
        s.toggle();
        assert!(s.playing && s.at == 0);
    }
    #[test]
    fn wrap_in_both_directions_and_ignore_single_item_play() {
        let mut s = Slides::new(vec![2, 4]);
        s.repeat = true;
        s.step(false);
        assert_eq!(s.at, 1);
        s.step(true);
        assert_eq!(s.at, 0);
        assert!(s.playing && s.due.is_none());
        let mut s = Slides::new(vec![3]);
        s.toggle();
        assert!(!s.playing);
    }
}
