use super::{ActionSound, Click, FollowedLink, HitShape, Hyperlink, PlacedShape, Presentation, Rect, ShapeId, Show, SlideApp, pos2, vec2};
use craft::behavior::kurbo::Point;
use craft::behavior::{CanvasView, Proposal};
use craft::timeline::ui::transport::MediaControls;
use craft::ui::contract::ShowContainer as _;
use craft::ui::layout_components::Stack;
use craft::ui::runtime::env::{Env, Word};
use deckcraft_anim::AnimState;

/// The media-host voice for slide transition sounds (no shape has this id).
pub(crate) const TRANSITION_SOUND: ShapeId = ShapeId(u32::MAX);

/// The media-host voice for animation sounds (Effect Options > Sound; no shape has this id).
pub(crate) const EFFECT_SOUND: ShapeId = ShapeId(u32::MAX - 1);

/// The media-host voice for the sounds of clicked actions (Action Settings > Play Sound; no shape
/// has this id). One voice: a new action sound replaces the one playing.
pub(crate) const ACTION_SOUND: ShapeId = ShapeId(u32::MAX - 2);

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

/// Play the animation sounds the show's steps set off, on one voice: a new sound replaces the one
/// playing. Leaving the slide stops it with the slide's other media.
pub(super) fn run_sound_cues(app: &mut SlideApp, show: &mut Show, doc_uid: u64, doc: &Presentation) {
    for media in std::mem::take(&mut show.sound_cues) {
        let clip = deckcraft_model::MediaClip { media, volume: 1.0, loop_play: false, ..Default::default() };
        app.media.play(doc_uid, doc, EFFECT_SOUND, &clip, Some(0.0), crate::media::Owner::Show);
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
            "pause" => {
                // A clip that starts (not one that resumes after a pause) sets off what its start triggers.
                let resumes = app.media.is_playing(id) || app.media.status(id).is_some_and(|s| s.state == deckcraft_media::PlayState::Paused);
                app.media.toggle(doc_uid, doc, id, &clip, crate::media::Owner::Show);
                if !resumes && app.media.is_playing(id) {
                    show.media_started(doc, id, now);
                }
            }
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

/// The widest a clip's playback bar grows.
const BAR_WIDEST: f32 = 420.0;

/// The height of a clip's playback bar as the show draws it: the over-picture media controls.
pub(super) fn media_bar_height(ctx: &egui::Context, env: &Env) -> f32 {
    Stack::new()
        .measure_with_env(ctx, env, Proposal::Width(BAR_WIDEST), |ui, _| {
            MediaControls::new(Word::plain("Media controls"), 0.0, 1.0).over_picture().show(ui)
        })
        .y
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

/// The bookmarks (name, time in ms) a clip playing on from `prev_ms` to `now_ms` reached: those
/// after `prev_ms` and at or before `now_ms`. None when the position didn't move forward.
pub(crate) fn crossed_bookmarks(prev_ms: u32, now_ms: u32, bookmarks: &[(String, u32)]) -> Vec<&str> {
    bookmarks.iter().filter(|(_, t)| prev_ms < *t && *t <= now_ms).map(|(n, _)| n.as_str()).collect()
}

/// How far (ms) a clip's position may run ahead of the show clock between two frames and still
/// count as playing on rather than a seek.
const BOOKMARK_SLACK_MS: f64 = 250.0;

/// Clips of the current slide that played past one of their bookmarks: the sequence each such
/// bookmark triggers plays its next step. A seek past a bookmark (a jump further than the show
/// clock moved, or a move while paused) does not count; a bookmark counts again once the clip has
/// gone back before it.
pub(super) fn run_media_bookmarks(app: &mut SlideApp, show: &mut Show, doc: &Presentation, now: f64) {
    if show.ended {
        show.bookmark_clock.clear();
        return;
    }
    let mut clock = Vec::new();
    for (id, _, clip) in crate::media::slide_media(doc, show.state.slide) {
        if clip.bookmarks.is_empty() {
            continue;
        }
        let Some(st) = app.media.status(id) else { continue };
        let pos = if st.position.is_finite() { (st.position.max(0.0) * 1000.0).round().min(f64::from(u32::MAX)) as u32 } else { 0 };
        clock.push((id, pos, now));
        if st.state != deckcraft_media::PlayState::Playing {
            continue;
        }
        let Some(&(_, prev, then)) = show.bookmark_clock.iter().find(|(s, ..)| *s == id) else { continue };
        let wall = if now.is_finite() && then.is_finite() { (now - then).max(0.0) * 1000.0 } else { 0.0 };
        if f64::from(pos.saturating_sub(prev)) > wall + BOOKMARK_SLACK_MS {
            continue;
        }
        let crossed: Vec<u32> = crossed_bookmarks(prev, pos, &clip.bookmarks)
            .into_iter()
            .filter_map(|name| clip.bookmarks.iter().position(|(n, _)| n == name))
            .filter_map(|i| u32::try_from(i).ok())
            .collect();
        for b in crossed {
            show.media_bookmark(doc, id, b, now);
        }
    }
    show.bookmark_clock = clock;
}

/// Playback bar `h` high for one clip: along the bottom inside a large shape, just under a small icon.
fn media_bar_rect(shape: Rect, h: f32) -> Rect {
    let w = shape.width().clamp(160.0, BAR_WIDEST);
    if shape.height() >= h + 16.0 && shape.width() >= 160.0 {
        Rect::from_min_size(pos2(shape.min.x + 4.0, shape.max.y - h - 4.0), vec2((shape.width() - 8.0).min(w), h))
    } else {
        Rect::from_min_size(pos2(shape.center().x - w / 2.0, shape.max.y + 4.0), vec2(w, h))
    }
}

/// Map media shapes through the canvas view before placing their screen-space playback bars, `bar_height` high.
pub(super) fn slide_media_bars(
    view: CanvasView,
    doc: &Presentation,
    slide: usize,
    bar_height: f32,
) -> Vec<(ShapeId, deckcraft_model::MediaClip, Rect, Rect)> {
    crate::media::slide_media(doc, slide)
        .into_iter()
        .map(|(id, x, clip)| {
            let r = Rect::from_two_pos(view.to_screen(Point::new(x.x, x.y)), view.to_screen(Point::new(x.x + x.w, x.y + x.h)));
            let bar = media_bar_rect(r, bar_height);
            (id, clip, r, bar)
        })
        .collect()
}

/// The clip whose bar or shape is under the pointer, when Show Media Controls is on.
pub(super) fn media_bar_target(
    doc: &Presentation,
    show: &Show,
    view: CanvasView,
    at: Point,
    bar_height: f32,
) -> Option<(ShapeId, deckcraft_model::MediaClip, Rect)> {
    if !doc.show.show_media_controls || show.pen || show.ended || show.blank.is_some() {
        return None;
    }
    let p = view.to_screen(at);
    let items = slide_media_bars(view, doc, show.state.slide, bar_height);
    if let Some((id, clip, _, bar)) = items.iter().rev().find(|(_, _, _, bar)| bar.contains(p)) {
        return Some((*id, clip.clone(), *bar));
    }
    let (id, clip, _, bar) = items.iter().rev().find(|(_, _, r, _)| r.contains(p))?;
    Some((*id, clip.clone(), *bar))
}

/// The media shape under the pointer on the shown slide.
pub(super) fn media_hit(doc: &Presentation, slide: usize, at: Point) -> Option<(ShapeId, deckcraft_model::MediaClip)> {
    crate::media::slide_media(doc, slide)
        .into_iter()
        .rev()
        .find_map(|(id, x, clip)| (at.x >= x.x && at.x <= x.x + x.w && at.y >= x.y && at.y <= x.y + x.h).then_some((id, clip)))
}

/// What a click on the pointer's spot acts on.
#[derive(Clone)]
pub(super) enum Pick {
    /// A hyperlink in text.
    Text(Hyperlink, Option<FollowedLink>),
    /// A shape with an action or a triggered animation.
    Shape,
}

/// The slide's shapes at the pointer, for [`ShowState::click`].
#[derive(Default)]
pub(crate) struct Under {
    shapes: Vec<HitShape>,
    /// Whether each of `shapes` is currently shown (an animation may have hidden it).
    visible: Vec<bool>,
    /// The topmost text link or actionable shape at this pass's pointer.
    pub(super) pick: Option<Pick>,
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
pub(super) fn shapes_under_pointer(show: &mut Show, doc: &Presentation, at: Point, now: f64) -> Option<Under> {
    let (x, y) = (at.x, at.y);
    let i = show.state.slide;
    if show.links.as_ref().is_none_or(|(s, ..)| *s != i) {
        let placed = deckcraft_render::place_slide(doc, i);
        show.links = Some((i, placed.links, placed.shapes));
    }
    show.timeline(doc);
    let (Some((_, tl)), Some((_, links, shapes))) = (&show.timeline, &show.links) else { return None };
    let (step, plays, stamps) = (show.state.step, show.state.trigger_plays(), show.state.trigger_stamps());
    let t = if show.state.playing { now - show.step_start } else { 0.0 };
    let states: Vec<AnimState> = shapes.iter().map(|s| tl.state_ordered(s.id, None, step, t, &plays, &stamps)).collect();
    let point_for = |i: usize| hit_point((x, y), shapes, &states, i);
    let hits: Vec<HitShape> = shapes
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let under_pointer = point_for(i).is_some_and(|(x, y)| s.rect.x0 <= x && x <= s.rect.x1 && s.rect.y0 <= y && y <= s.rect.y1);
            HitShape { id: s.id, parent: s.parent, is_group: s.is_group, link: s.link.as_ref().map(|l| l.action.clone()), under_pointer }
        })
        .collect();
    let visible: Vec<bool> = states.iter().map(|a| a.visible && a.opacity > 0.0).collect();
    let mut under = Under { shapes: hits, visible, pick: None };
    let shown = |id: ShapeId| under.visible(id);
    // A hyperlink in text applies when its shape is the one on top.
    let top = show.state.top(doc, tl, &under.shapes, &shown);
    let text = links.iter().rev().filter(|l| l.text).find(|l| {
        let Some(i) = shapes.iter().position(|s| s.id == l.shape) else { return false };
        let Some((x, y)) = point_for(i) else { return false };
        if !(l.rect.x0 <= x && x <= l.rect.x1 && l.rect.y0 <= y && y <= l.rect.y1) {
            return false;
        }
        let mut at = top;
        (0..=under.shapes.len()).any(|_| match at.and_then(|k| under.shapes.get(k)) {
            Some(h) if h.id == l.shape => true,
            Some(h) => {
                at = h.parent;
                false
            }
            None => false,
        })
    });
    under.pick = match text {
        Some(l) => Some(Pick::Text(l.link.clone(), l.followed)),
        None => show.state.target(doc, tl, &under.shapes, &shown).map(|_| Pick::Shape),
    };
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

    /// The show's clip of media shape `id` played past its bookmark number `bookmark`: the
    /// sequence that bookmark triggers plays its next step.
    pub(super) fn media_bookmark(&mut self, doc: &Presentation, id: ShapeId, bookmark: u32, now: f64) {
        self.timeline(doc);
        if let Some((_, tl)) = &self.timeline {
            self.state.media_bookmark(doc, tl, id, bookmark, now);
        }
    }

    /// A click on the slide: the shape under the pointer acts, or the background advances.
    pub(super) fn click_slide(&mut self, doc: &Presentation, under: &Under, now: f64) -> Click {
        self.timeline(doc);
        let last = self.last_viewed;
        let Some((_, tl)) = &self.timeline else { return Click::None };
        // The sound goes with the clicked shape's action, whatever the action does.
        let target = self.state.target(doc, tl, &under.shapes, &|id| under.visible(id));
        let link = target.and_then(|t| self.links.as_ref()?.2.iter().find(|s| s.id == t.shape)?.link.clone());
        let click = self.state.click(doc, tl, &under.shapes, &|id| under.visible(id), now, last);
        if let Some(l) = link {
            self.cue_link_sound(&l);
        }
        click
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

#[cfg(test)]
mod bookmark_tests {
    use super::crossed_bookmarks;

    fn marks() -> Vec<(String, u32)> {
        vec![("Intro".into(), 1500), ("Chorus".into(), 4200)]
    }

    #[test]
    fn playing_past_a_bookmark_reaches_it_once() {
        let b = marks();
        assert_eq!(crossed_bookmarks(1000, 1600, &b), ["Intro"]);
        // Reaching the bookmark's time exactly counts.
        assert_eq!(crossed_bookmarks(1600, 4200, &b), ["Chorus"]);
        // Already at it: not again.
        assert!(crossed_bookmarks(1500, 1500, &b).is_empty());
        // Going back (a seek or a loop) reaches nothing.
        assert!(crossed_bookmarks(4300, 500, &b).is_empty());
    }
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
