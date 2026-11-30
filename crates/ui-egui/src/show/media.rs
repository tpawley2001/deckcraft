use super::render::fit;
use super::{ActionSound, Click, HitShape, Hyperlink, PlacedShape, Presentation, Rect, ShapeId, Show, SlideApp, Ui, pos2, vec2};
use deckcraft_anim::AnimState;

/// The media-host voice for slide transition sounds (no shape has this id).
pub(crate) const TRANSITION_SOUND: ShapeId = ShapeId(u32::MAX);

/// The media-host voice for animation sounds (Effect Options > Sound; no shape has this id).
pub(crate) const EFFECT_SOUND: ShapeId = ShapeId(u32::MAX - 1);

/// The media-host voice for the sounds of clicked actions (Action Settings > Play Sound; no shape
/// has this id). One voice: a new action sound replaces the one playing.
pub(crate) const ACTION_SOUND: ShapeId = ShapeId(u32::MAX - 2);

/// Slack around a shape's outline for a click, in screen pixels (converted to slide points).
const HIT_TOLERANCE: f64 = 3.0;

/// Media keys in the show, for the clip playing on the slide (else its first): Alt+P or
/// Ctrl+Space play or pause, Alt+Q stops, Alt+Shift+Page Down / Page Up seek 3 s forward / back,
/// and Alt+Shift+Right / Left 0.25 s, paused. They are consumed so Space doesn't also advance.
pub(super) fn media_keys(app: &mut SlideApp, ctx: &egui::Context, show: &Show, doc_uid: u64, doc: &Presentation) {
    use egui::Key::*;
    let keys: Vec<(egui::Key, egui::Modifiers)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None })
            .collect()
    });
    for (k, m) in keys {
        let ctrl = m.command || m.ctrl;
        let toggle = (k == P && m.alt && !ctrl && !m.shift) || (k == Space && ctrl && !m.alt && !m.shift);
        let stop = k == Q && m.alt && !ctrl && !m.shift;
        let seek = match k {
            PageDown if m.alt && m.shift && !ctrl => Some((3.0, false)),
            PageUp if m.alt && m.shift && !ctrl => Some((-3.0, false)),
            ArrowRight if m.alt && m.shift && !ctrl => Some((0.25, true)),
            ArrowLeft if m.alt && m.shift && !ctrl => Some((-0.25, true)),
            _ => None,
        };
        if !(toggle || stop || seek.is_some()) || show.ended {
            continue;
        }
        let all = crate::media::slide_media(doc, show.state.slide);
        let target = all.iter().find(|(id, ..)| app.media.is_playing(*id)).or(all.first()).map(|(id, _, clip)| (*id, clip.clone()));
        let Some((id, clip)) = target else { continue };
        let owner = crate::media::Owner::Show;
        if toggle {
            app.media.toggle(doc_uid, doc, id, &clip, owner);
        } else if stop {
            app.media.stop(id);
        } else if let Some((by, pause)) = seek {
            let t = app.media.status(id).map(|s| s.position).unwrap_or(0.0);
            app.media.seek(doc_uid, doc, id, &clip, (t + by).max(0.0), owner);
            if pause {
                app.media.pause(id);
            }
        }
        ctx.input_mut(|i| i.consume_key(m, k));
    }
}

/// Start the media of a newly shown slide: media from the previous slide stops unless it plays
/// across slides; media set to start automatically plays. Everything stops at the end.
pub(super) fn show_media(app: &mut SlideApp, show: &mut Show, doc_uid: u64, doc: &Presentation, now: f64) {
    let cur = if show.ended { None } else { Some(show.state.slide) };
    if show.media_slide == cur {
        return;
    }
    show.media_slide = cur;
    let trans = cur.and_then(|i| doc.effective_transition(i));
    let sound = trans.and_then(|t| t.sound);
    let sound_loop = trans.is_some_and(|t| t.sound_loop);
    // [Stop Previous Sound] ends a transition sound still playing.
    let stop_previous = trans.is_some_and(|t| t.stop_sound);
    let keep: Vec<ShapeId> = match cur {
        Some(i) => app
            .media
            .ids()
            .into_iter()
            .filter(|id| app.media.clip(*id).is_some_and(|c| crate::media::carries_over(c, doc, *id, i)))
            // A transition sound plays to its end, as in PowerPoint, unless the new slide has its own.
            .chain((sound.is_none() && !stop_previous).then_some(TRANSITION_SOUND).filter(|id| app.media.is_playing(*id)))
            // So does a clicked action's sound, which a transition sound of the new slide replaces.
            .chain((sound.is_none() && !stop_previous).then_some(ACTION_SOUND).filter(|id| app.media.is_playing(*id)))
            .collect(),
        None => vec![],
    };
    for id in app.media.ids() {
        if !keep.contains(&id) {
            app.media.stop(id);
        }
    }
    if let Some(media) = sound {
        // Loop Until Next Sound: it repeats until another slide's sound or Stop Previous Sound.
        let clip = deckcraft_model::MediaClip { media, volume: 1.0, loop_play: sound_loop, ..Default::default() };
        app.media.play(doc_uid, doc, TRANSITION_SOUND, &clip, None, crate::media::Owner::Show);
    }
    if let Some(i) = cur {
        for (id, _, clip) in crate::media::slide_media(doc, i) {
            if clip.autoplay && !keep.contains(&id) {
                app.media.play(doc_uid, doc, id, &clip, None, crate::media::Owner::Show);
                show.media_started(doc, id, now);
            }
        }
    }
}

/// Carry out the media effects the show's steps set off: Play starts from the beginning unless
/// the clip is already playing, Pause toggles, Stop stops.
pub(super) fn run_media_cues(app: &mut SlideApp, show: &mut Show, doc_uid: u64, doc: &Presentation, now: f64) {
    for (id, effect) in std::mem::take(&mut show.media_cues) {
        let Some(clip) = crate::media::find_clip(doc, id, Some(show.state.slide)) else { continue };
        match effect.as_str() {
            "pause" => app.media.toggle(doc_uid, doc, id, &clip, crate::media::Owner::Show),
            "stop" => app.media.stop(id),
            // Already playing (it also starts automatically): leave it running.
            _ if app.media.is_playing(id) => {}
            _ => {
                app.media.play(doc_uid, doc, id, &clip, Some(0.0), crate::media::Owner::Show);
                show.media_started(doc, id, now);
            }
        }
    }
}

/// Clips of the current slide that played to their end: the sequences their end triggers play
/// their next step. A stopped or looping clip never ends, so it never gets here.
pub(super) fn run_media_ends(app: &mut SlideApp, show: &mut Show, doc: &Presentation, now: f64) {
    let ended = app.media.take_ended();
    if ended.is_empty() || show.ended {
        return;
    }
    let here = crate::media::slide_media(doc, show.state.slide);
    for id in ended {
        if here.iter().any(|(s, ..)| *s == id) {
            show.media_ended(doc, id, now);
        }
    }
}

/// Play the animation sounds the show's steps set off, on one voice: a new sound replaces the one
/// playing. Leaving the slide stops it with the slide's other media.
pub(super) fn run_sound_cues(app: &mut SlideApp, show: &mut Show, doc_uid: u64, doc: &Presentation) {
    for media in std::mem::take(&mut show.sound_cues) {
        let clip = deckcraft_model::MediaClip { media, volume: 1.0, loop_play: false, ..Default::default() };
        app.media.play(doc_uid, doc, EFFECT_SOUND, &clip, Some(0.0), crate::media::Owner::Show);
    }
}

/// Carry out the sounds of clicked actions: Stop Previous Sound, then the action's own sound.
/// Runs before the new slide's media, so a transition sound of the slide the click moved to
/// replaces the action's sound.
pub(super) fn run_action_sounds(app: &mut SlideApp, show: &mut Show, doc_uid: u64, doc: &Presentation) {
    for cue in std::mem::take(&mut show.action_sounds) {
        match cue {
            // `endSnd` stops the sounds that are playing (ECMA-376 Part 1, 21.1.2.3.5): the show's
            // sound voices and its audio clips. Videos keep playing.
            ActionSound::Stop => {
                for id in app.media.ids() {
                    let voice = [TRANSITION_SOUND, EFFECT_SOUND, ACTION_SOUND].contains(&id);
                    let audio = app.media.clip(id).is_some_and(|c| !c.video) && app.media.owner(id) == Some(crate::media::Owner::Show);
                    if voice || audio {
                        app.media.stop(id);
                    }
                }
            }
            ActionSound::Play(media) => {
                let clip = deckcraft_model::MediaClip { media, volume: 1.0, loop_play: false, ..Default::default() };
                app.media.play(doc_uid, doc, ACTION_SOUND, &clip, Some(0.0), crate::media::Owner::Show);
            }
        }
    }
}

/// Slide rectangle the show draws into (the reading bar keeps its strip).
pub(super) fn shown_slide_rect(ui: &Ui, show: &Show, doc: &Presentation) -> Rect {
    let full = ui.max_rect();
    let avail = if show.reading { Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - 34.0)) } else { full };
    fit(avail, doc)
}

/// Playback bar for one clip: along the bottom inside a large shape, just under a small icon.
fn media_bar_rect(shape: Rect) -> Rect {
    let h = 26.0f32;
    let w = shape.width().clamp(160.0, 420.0);
    if shape.height() >= h + 16.0 && shape.width() >= 160.0 {
        Rect::from_min_size(pos2(shape.min.x + 4.0, shape.max.y - h - 4.0), vec2((shape.width() - 8.0).min(w), h))
    } else {
        Rect::from_min_size(pos2(shape.center().x - w / 2.0, shape.max.y + 4.0), vec2(w, h))
    }
}

pub(super) fn slide_media_bars(srect: Rect, doc: &Presentation, slide: usize) -> Vec<(ShapeId, deckcraft_model::MediaClip, Rect, Rect)> {
    let k = srect.width() / doc.slide_size.width.max(1.0) as f32;
    crate::media::slide_media(doc, slide)
        .into_iter()
        .map(|(id, x, clip)| {
            let r = Rect::from_min_size(pos2(srect.min.x + x.x as f32 * k, srect.min.y + x.y as f32 * k), vec2(x.w as f32 * k, x.h as f32 * k));
            let bar = media_bar_rect(r);
            (id, clip, r, bar)
        })
        .collect()
}

/// The clip whose bar or shape is under the pointer, when Show Media Controls is on.
pub(super) fn media_bar_target(
    ctx: &egui::Context,
    doc: &Presentation,
    show: &Show,
    srect: Rect,
) -> Option<(ShapeId, deckcraft_model::MediaClip, Rect)> {
    if !doc.show.show_media_controls || show.pen || show.ended || show.blank.is_some() {
        return None;
    }
    let p = ctx.input(|i| i.pointer.hover_pos())?;
    let items = slide_media_bars(srect, doc, show.state.slide);
    if let Some((id, clip, _, bar)) = items.iter().rev().find(|(_, _, _, bar)| bar.contains(p)) {
        return Some((*id, clip.clone(), *bar));
    }
    let (id, clip, _, bar) = items.iter().rev().find(|(_, _, r, _)| r.contains(p))?;
    Some((*id, clip.clone(), *bar))
}

/// True when the pointer is on a visible playback bar, so that click must not advance the show.
pub(super) fn pointer_on_media_bar(ctx: &egui::Context, ui: &Ui, doc: &Presentation, show: &Show, now: f64) -> bool {
    if !doc.show.show_media_controls || !show.pointer_awake(now) || show.pen || show.ended || show.blank.is_some() {
        return false;
    }
    let Some(p) = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos())) else { return false };
    let srect = shown_slide_rect(ui, show, doc);
    slide_media_bars(srect, doc, show.state.slide).iter().any(|(_, _, _, bar)| bar.contains(p))
}

/// The media shape under the pointer on the shown slide.
pub(super) fn media_hit(ctx: &egui::Context, ui: &Ui, show: &Show, doc: &Presentation) -> Option<(ShapeId, deckcraft_model::MediaClip)> {
    let p = ctx.input(|i| i.pointer.interact_pos())?;
    let full = ui.max_rect();
    let avail = if show.reading { Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - 34.0)) } else { full };
    let srect = fit(avail, doc);
    let k = srect.width() / doc.slide_size.width.max(1.0) as f32;
    crate::media::slide_media(doc, show.state.slide).into_iter().rev().find_map(|(id, x, clip)| {
        let r = Rect::from_min_size(pos2(srect.min.x + x.x as f32 * k, srect.min.y + x.y as f32 * k), vec2(x.w as f32 * k, x.h as f32 * k));
        r.contains(p).then_some((id, clip))
    })
}

/// What a click on the pointer's spot acts on.
#[derive(Clone)]
pub(super) enum Pick {
    /// A hyperlink in text.
    Text(Hyperlink),
    /// A shape with an action or a triggered animation.
    Shape,
}

/// The slide's shapes at the pointer, for [`ShowState::click`].
#[derive(Default)]
pub(super) struct Under {
    shapes: Vec<HitShape>,
    /// Whether each of `shapes` is currently shown (an animation may have hidden it).
    visible: Vec<bool>,
    pub(super) pick: Option<Pick>,
    /// The text Mouse Over action under the pointer: its shape, its run (`PlacedHover::run`) and
    /// the action.
    text_hover: Option<(ShapeId, usize, Hyperlink)>,
}

/// Convert a slide-space point back into a shape's own coordinates, undoing its animation.
fn hit_point(point: (f64, f64), shapes: &[PlacedShape], states: &[AnimState], index: usize) -> Option<(f64, f64)> {
    let shape = shapes.get(index)?;
    inverse_transform_point(point, (shape.rect.center().x, shape.rect.center().y), *states.get(index)?)
}

fn inverse_transform_point(p: (f64, f64), center: (f64, f64), state: AnimState) -> Option<(f64, f64)> {
    if state.scale_x.abs() <= f64::EPSILON || state.scale_y.abs() <= f64::EPSILON {
        return None;
    }
    let (x, y) = (p.0 - center.0 - state.offset_x, p.1 - center.1 - state.offset_y);
    let angle = -state.rotate.to_radians();
    let (x, y) = (x * angle.cos() - y * angle.sin(), x * angle.sin() + y * angle.cos());
    Some((center.0 + x / state.scale_x, center.1 + y / state.scale_y))
}

impl Under {
    fn visible(&self, id: ShapeId) -> bool {
        self.shapes.iter().zip(&self.visible).find(|(h, _)| h.id == id).is_none_or(|(_, v)| *v)
    }
}

/// What is under the pointer on the shown slide: the slide's shapes with their animation state, the
/// topmost of them that does something when clicked, and a text hyperlink on it. Only shapes that
/// are shown can be clicked, and a shape without an action hides the ones beneath it.
pub(super) fn shapes_under_pointer(ctx: &egui::Context, ui: &Ui, show: &mut Show, doc: &Presentation, now: f64) -> Option<Under> {
    let p = ctx.input(|i| i.pointer.hover_pos())?;
    let full = ui.max_rect();
    let avail = if show.reading { Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - 34.0)) } else { full };
    let srect = fit(avail, doc);
    let k = (srect.width() / doc.slide_size.width.max(1.0) as f32) as f64;
    let (x, y) = ((p.x - srect.min.x) as f64 / k, (p.y - srect.min.y) as f64 / k);
    let i = show.state.slide;
    if show.links.as_ref().is_none_or(|(s, ..)| *s != i) {
        let placed = deckcraft_render::place_slide(doc, i);
        show.links = Some((i, placed.links, placed.shapes, placed.hover_links));
    }
    show.timeline(doc);
    let (Some((_, tl)), Some((_, links, shapes, hovers))) = (&show.timeline, &show.links) else { return None };
    let (step, plays, stamps) = (show.state.step, show.state.trigger_plays(), show.state.trigger_stamps());
    let t = if show.state.playing { now - show.step_start } else { 0.0 };
    let states: Vec<AnimState> = shapes.iter().map(|s| tl.state_ordered(s.id, None, step, t, &plays, &stamps)).collect();
    let point_for = |i: usize| hit_point((x, y), shapes, &states, i);
    let hits: Vec<HitShape> = shapes
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let under_pointer = point_for(i).is_some_and(|(x, y)| s.contains(x, y, HIT_TOLERANCE / k.max(1e-6)));
            HitShape { id: s.id, parent: s.parent, is_group: s.is_group, link: s.link.as_ref().map(|l| l.action.clone()), under_pointer }
        })
        .collect();
    let visible: Vec<bool> = states.iter().map(|a| a.visible && a.opacity > 0.0).collect();
    let mut under = Under { shapes: hits, visible, pick: None, text_hover: None };
    let shown = |id: ShapeId| under.visible(id);
    // Text (a hyperlink or a Mouse Over action) applies when its shape is the one on top.
    let top = show.state.top(doc, tl, &under.shapes, &shown);
    let on_text = |shape: ShapeId, [x0, y0, x1, y1]: [f64; 4]| {
        let Some(i) = shapes.iter().position(|s| s.id == shape) else { return false };
        let Some((x, y)) = point_for(i) else { return false };
        if !(x0 <= x && x <= x1 && y0 <= y && y <= y1) {
            return false;
        }
        let mut at = top;
        (0..=under.shapes.len()).any(|_| match at.and_then(|k| under.shapes.get(k)) {
            Some(h) if h.id == shape => true,
            Some(h) => {
                at = h.parent;
                false
            }
            None => false,
        })
    };
    let text = links.iter().rev().filter(|l| l.text).find(|l| on_text(l.shape, [l.rect.x0, l.rect.y0, l.rect.x1, l.rect.y1]));
    let text_hover =
        hovers.iter().rev().find(|h| on_text(h.shape, [h.rect.x0, h.rect.y0, h.rect.x1, h.rect.y1])).map(|h| (h.shape, h.run, h.link.clone()));
    under.pick = match text {
        Some(l) => Some(Pick::Text(l.link.clone())),
        None => show.state.target(doc, tl, &under.shapes, &shown).map(|_| Pick::Shape),
    };
    under.text_hover = text_hover;
    Some(under)
}

impl Show {
    /// Advance the clock of the running triggered animations.
    pub(super) fn tick_triggers(&mut self, doc: &Presentation, now: f64) {
        self.timeline(doc);
        if let Some((_, tl)) = &self.timeline {
            self.state.tick(tl, now);
        }
    }

    /// The show started playing the clip of media shape `id`: the sequence its start triggers
    /// plays its next step.
    pub(super) fn media_started(&mut self, doc: &Presentation, id: ShapeId, now: f64) {
        self.timeline(doc);
        if let Some((_, tl)) = &self.timeline {
            self.state.media_started(doc, tl, id, now);
        }
    }

    /// The show's clip of media shape `id` played to its end: the sequence its end triggers plays
    /// its next step.
    pub(super) fn media_ended(&mut self, doc: &Presentation, id: ShapeId, now: f64) {
        self.timeline(doc);
        if let Some((_, tl)) = &self.timeline {
            self.state.media_ended(doc, tl, id, now);
        }
    }

    /// A click on the slide: the shape under the pointer acts, or the background advances.
    pub(super) fn click_slide(&mut self, doc: &Presentation, under: &Under, now: f64) -> Click {
        self.timeline(doc);
        let last = self.last_viewed;
        let Some((_, tl)) = &self.timeline else { return Click::None };
        // The sound goes with the clicked shape's action, whatever the action does.
        let from = self.state.slide;
        let target = self.state.target(doc, tl, &under.shapes, &|id| under.visible(id));
        let shape = target.as_ref().map(|t| t.shape);
        let link = target.and_then(|t| self.links.as_ref()?.2.iter().find(|s| s.id == t.shape)?.link.clone());
        let click = self.state.click(doc, tl, &under.shapes, &|id| under.visible(id), now, last);
        self.arm_zoom(doc, from, shape, &click);
        if let Some(l) = link {
            self.cue_link_sound(&l);
        }
        click
    }

    /// The Mouse Over action (`a:hlinkHover`) to run now: the shape a click would act on, tested
    /// the same way but with the shapes' hover actions, when the pointer has just moved onto it.
    /// `None` while the pointer stays on the same shape, so the action runs once per entry.
    pub(super) fn hover_slide(&mut self, doc: &Presentation, under: &Under) -> Option<Hyperlink> {
        let slide = self.state.slide;
        // Text with a Mouse Over action under the pointer wins over its shape's own.
        let found = if let Some((id, run, l)) = &under.text_hover {
            Some(((slide, *id, Some(*run)), l.clone()))
        } else {
            let hovers = slide_hover_links(doc, slide);
            if hovers.is_empty() {
                None
            } else {
                self.timeline(doc);
                let (_, tl) = self.timeline.as_ref()?;
                let hover_of = |id: ShapeId| hovers.iter().find(|(s, _)| *s == id).map(|(_, l)| l);
                let hits: Vec<HitShape> =
                    under.shapes.iter().map(|h| HitShape { link: hover_of(h.id).map(|l| l.action.clone()), ..h.clone() }).collect();
                let target = self.state.target(doc, tl, &hits, &|id| under.visible(id));
                target.and_then(|t| Some(((slide, t.shape, None), hover_of(t.shape)?.clone())))
            }
        };
        let key = found.as_ref().map(|(k, _)| *k);
        if key == self.hover_shape {
            return None;
        }
        self.hover_shape = key;
        found.map(|(_, l)| l)
    }

    /// Queue what a followed link or action does to the show's sound.
    pub(super) fn cue_link_sound(&mut self, link: &Hyperlink) {
        if link.stop_sound {
            self.action_sounds.push(ActionSound::Stop);
        }
        if let Some(media) = link.sound {
            self.action_sounds.push(ActionSound::Play(media));
        }
    }
}

/// The Mouse Over actions of the shapes on slide `slide`, groups' children included.
fn slide_hover_links(doc: &Presentation, slide: usize) -> Vec<(ShapeId, Hyperlink)> {
    fn walk(shapes: &[deckcraft_model::Shape], out: &mut Vec<(ShapeId, Hyperlink)>) {
        for s in shapes {
            if let Some(l) = &s.hover {
                out.push((s.id, l.clone()));
            }
            if let deckcraft_model::ShapeKind::Group { children, .. } = &s.kind {
                walk(children, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(s) = doc.slides.get(slide) {
        walk(&s.shapes, &mut out);
    }
    out
}

/// A slide-space box on screen, the slide being drawn in `srect` at `k` pixels per point.
pub(super) fn on_screen(srect: Rect, k: f32, x: &deckcraft_geom::Xfrm) -> Rect {
    Rect::from_min_size(pos2(srect.min.x + x.x as f32 * k, srect.min.y + x.y as f32 * k), vec2(x.w as f32 * k, x.h as f32 * k))
}

/// The animated GIF whose play/pause button is under the pointer on the shown slide.
pub(super) fn gif_hit(ctx: &egui::Context, ui: &Ui, show: &Show, doc_uid: u64, doc: &Presentation, app: &mut SlideApp) -> Option<ShapeId> {
    let p = ctx.input(|i| i.pointer.interact_pos())?;
    let full = ui.max_rect();
    let avail = if show.reading { Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - 34.0)) } else { full };
    let srect = fit(avail, doc);
    let k = srect.width() / doc.slide_size.width.max(1.0) as f32;
    let gifs = app.media.gifs(doc_uid, doc, show.state.slide, ctx.input(|i| i.time), &app.session.gif_paused);
    gifs.iter().rev().find(|g| crate::media::gif_button_rect(on_screen(srect, k, &g.rect)).contains(p)).map(|g| g.id)
}

#[cfg(test)]
mod hit_tests {
    use super::*;

    fn shape(id: u32, parent: Option<usize>, rect: deckcraft_geom::Rect) -> PlacedShape {
        PlacedShape::boxed(ShapeId(id), parent, parent.is_none(), rect, None)
    }

    #[test]
    fn motion_path_moves_the_hit_box() {
        let shapes = [shape(1, None, deckcraft_geom::Rect::new(10.0, 10.0, 30.0, 30.0))];
        let states = [AnimState { offset_x: 50.0, scale_x: 2.0, ..Default::default() }];

        let moved = hit_point((65.0, 20.0), &shapes, &states, 0);
        let abandoned = hit_point((15.0, 20.0), &shapes, &states, 0);
        assert!(moved.is_some_and(|(x, y)| (10.0..=30.0).contains(&x) && (10.0..=30.0).contains(&y)));
        assert!(!abandoned.is_some_and(|(x, y)| (10.0..=30.0).contains(&x) && (10.0..=30.0).contains(&y)));
    }

    #[test]
    fn scale_and_rotation_move_the_hit_box() {
        let shapes = [shape(1, None, deckcraft_geom::Rect::new(10.0, 10.0, 30.0, 30.0))];
        let states = [AnimState { scale_x: 2.0, scale_y: 1.0, rotate: 90.0, ..Default::default() }];

        // The shape center is (20, 20); local (25, 25) scales and rotates to (15, 30).
        let transformed = hit_point((15.0, 30.0), &shapes, &states, 0);
        assert!(transformed.is_some_and(|(x, y)| (24.9..=25.1).contains(&x) && (24.9..=25.1).contains(&y)));
    }

    #[test]
    fn parent_animation_does_not_move_child_hit_box() {
        let shapes =
            [shape(1, None, deckcraft_geom::Rect::new(0.0, 0.0, 100.0, 100.0)), shape(2, Some(0), deckcraft_geom::Rect::new(10.0, 10.0, 30.0, 30.0))];
        let states = [AnimState { offset_x: 40.0, ..Default::default() }, AnimState::default()];

        let unchanged = hit_point((15.0, 20.0), &shapes, &states, 1);
        let displaced = hit_point((55.0, 20.0), &shapes, &states, 1);
        assert!(unchanged.is_some_and(|(x, y)| (10.0..=30.0).contains(&x) && (10.0..=30.0).contains(&y)));
        assert!(!displaced.is_some_and(|(x, y)| (10.0..=30.0).contains(&x) && (10.0..=30.0).contains(&y)));
    }
}
