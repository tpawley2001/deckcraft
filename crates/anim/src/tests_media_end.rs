//! Sequences triggered by a clip reaching its end (`p:cond evt="onEnd"`, ECMA-376 Part 1 §19.7.48).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use deckcraft_model::anim::TriggerEvent;
use deckcraft_model::{AnimClass, AnimStart, Animation, Presentation, Shape, ShapeId, Slide, SlideId, Xfrm};

use crate::{Click, HitShape, ShowState, Timeline};

fn shape(id: u32) -> Shape {
    Shape { id: ShapeId(id), name: format!("S{id}"), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }
}

/// A triggered `Disappear` of `target`, started by `event` on `trigger`.
fn exit(trigger: u32, target: u32, event: TriggerEvent) -> Animation {
    Animation {
        shape: ShapeId(target),
        class: AnimClass::Exit,
        effect: "disappear".into(),
        duration_ms: 0,
        start: AnimStart::OnClick,
        trigger: Some(ShapeId(trigger)),
        trigger_event: event,
        ..Default::default()
    }
}

struct Run {
    pres: Presentation,
    show: ShowState,
}

impl Run {
    /// Slide 1: a media shape (2) and text boxes (3, 4); each animation hides one box.
    fn new(animations: Vec<Animation>) -> Run {
        let s1 = Arc::new(Slide { id: SlideId(1000), shapes: vec![shape(3), shape(4), shape(2)], animations, ..Default::default() });
        let s2 = Arc::new(Slide { id: SlideId(1001), ..Default::default() });
        let pres = Presentation { slides: vec![s1, s2], ..Default::default() };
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

    fn ended(&mut self, id: u32) -> Click {
        let tl = self.tl();
        self.show.media_ended(&self.pres, &tl, ShapeId(id), 0.0)
    }

    fn started(&mut self, id: u32) -> Click {
        let tl = self.tl();
        self.show.media_started(&self.pres, &tl, ShapeId(id), 0.0)
    }

    /// The click target under the pointer when it is over the clip.
    fn target_on_clip(&self) -> Option<ShapeId> {
        let tl = self.tl();
        let hits = [HitShape { id: ShapeId(2), parent: None, is_group: false, link: None, under_pointer: true }];
        self.show.target(&self.pres, &tl, &hits, &|_| true).map(|t| t.shape)
    }
}

#[test]
fn the_clip_ending_plays_its_end_sequence() {
    let mut r = Run::new(vec![exit(2, 3, TriggerEvent::MediaEnd)]);
    assert!(r.visible(3));
    assert_eq!(r.ended(2), Click::Animated);
    assert!(!r.visible(3));
}

#[test]
fn starting_or_clicking_the_clip_does_not_play_its_end_sequence() {
    let mut r = Run::new(vec![exit(2, 3, TriggerEvent::MediaEnd)]);
    assert_eq!(r.started(2), Click::None);
    assert_eq!(r.target_on_clip(), None, "the clip is no click target for its end sequence");
    assert!(r.visible(3));
}

#[test]
fn the_clip_ending_does_not_play_other_events_sequences() {
    for event in [TriggerEvent::MediaBegin, TriggerEvent::Click, TriggerEvent::StopAudio] {
        let mut r = Run::new(vec![exit(2, 3, event)]);
        assert_eq!(r.ended(2), Click::None, "{event:?}");
        assert!(r.visible(3), "{event:?}");
    }
    // Another shape ending does not count.
    let mut r = Run::new(vec![exit(2, 3, TriggerEvent::MediaEnd)]);
    assert_eq!(r.ended(3), Click::None);
    assert!(r.visible(3));
}

#[test]
fn each_end_plays_the_next_step() {
    // Two click-steps on the same end trigger: the first end hides 3, the second hides 4.
    let mut r = Run::new(vec![exit(2, 3, TriggerEvent::MediaEnd), exit(2, 4, TriggerEvent::MediaEnd)]);
    assert_eq!(r.ended(2), Click::Animated);
    assert!(!r.visible(3));
    assert!(r.visible(4));
    assert_eq!(r.ended(2), Click::Animated);
    assert!(!r.visible(4));
}

#[test]
fn start_and_end_sequences_on_one_clip_play_independently() {
    let mut r = Run::new(vec![exit(2, 3, TriggerEvent::MediaBegin), exit(2, 4, TriggerEvent::MediaEnd)]);
    assert_eq!(r.started(2), Click::Animated);
    assert!(!r.visible(3));
    assert!(r.visible(4));
    assert_eq!(r.ended(2), Click::Animated);
    assert!(!r.visible(4));
}
