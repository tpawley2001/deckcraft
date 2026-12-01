//! Sequences triggered by a clip reaching one of its bookmarks ([MS-PPTX] 2.3.3.13, `p14:bmkTgt`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use deckcraft_model::anim::TriggerEvent;
use deckcraft_model::{AnimClass, AnimStart, Animation, MediaClip, Presentation, Shape, ShapeId, ShapeKind, Slide, SlideId, Xfrm};

use crate::{Click, ShowState, Timeline};

fn shape(id: u32) -> Shape {
    Shape { id: ShapeId(id), name: format!("S{id}"), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }
}

/// A `Disappear` of `target`, started when clip 2 reaches bookmark `name`.
fn exit_at(target: u32, name: &str) -> Animation {
    Animation {
        shape: ShapeId(target),
        class: AnimClass::Exit,
        effect: "disappear".into(),
        duration_ms: 0,
        start: AnimStart::OnClick,
        trigger: Some(ShapeId(2)),
        trigger_event: TriggerEvent::MediaBookmark,
        trigger_bookmark: Some(name.into()),
        ..Default::default()
    }
}

struct Run {
    pres: Presentation,
    show: ShowState,
}

impl Run {
    /// A clip (2) with bookmarks "Intro" (0) and "Chorus" (1), and text boxes 3 and 4.
    fn new(animations: Vec<Animation>) -> Run {
        let mut clip = shape(2);
        clip.kind = ShapeKind::Media(MediaClip { bookmarks: vec![("Intro".into(), 1500), ("Chorus".into(), 4200)], ..Default::default() });
        let s1 = Arc::new(Slide { id: SlideId(1000), shapes: vec![shape(3), shape(4), clip], animations, ..Default::default() });
        let pres = Presentation { slides: vec![s1], ..Default::default() };
        let show = ShowState::new(&pres);
        Run { pres, show }
    }

    fn tl(&self) -> Timeline {
        ShowState::timeline(&self.pres, self.show.slide)
    }

    fn visible(&self, id: u32) -> bool {
        let st = self.show.anim_state(&self.tl(), ShapeId(id), 0.0);
        st.visible && st.opacity > 0.0
    }

    fn reached(&mut self, bookmark: u32) -> Click {
        let tl = self.tl();
        self.show.media_bookmark(&self.pres, &tl, ShapeId(2), bookmark, 0.0)
    }
}

#[test]
fn each_bookmark_plays_only_its_own_sequence() {
    let mut r = Run::new(vec![exit_at(3, "Intro"), exit_at(4, "Chorus")]);
    assert!(r.visible(3) && r.visible(4));
    assert_eq!(r.reached(1), Click::Animated);
    assert!(r.visible(3) && !r.visible(4));
    assert_eq!(r.reached(0), Click::Animated);
    assert!(!r.visible(3));
}

#[test]
fn starting_or_ending_the_clip_does_not_play_a_bookmark_sequence() {
    let mut r = Run::new(vec![exit_at(3, "Chorus")]);
    let tl = r.tl();
    assert_eq!(r.show.media_started(&r.pres, &tl, ShapeId(2), 0.0), Click::None);
    assert_eq!(r.show.media_ended(&r.pres, &tl, ShapeId(2), 0.0), Click::None);
    assert_eq!(r.reached(0), Click::None, "Intro triggers nothing");
    assert!(r.visible(3));
}

#[test]
fn a_bookmark_the_clip_does_not_have_starts_nothing() {
    let mut r = Run::new(vec![exit_at(3, "Missing")]);
    for b in [0, 1, crate::NO_BOOKMARK] {
        assert_eq!(r.reached(b), Click::None);
    }
    assert!(r.visible(3));
}
