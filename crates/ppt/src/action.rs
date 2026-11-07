//! Shape actions: the `InteractiveInfoAtom` of a shape's mouse-click and mouse-over containers
//! ([MS-PPT] 2.6.10, 2.7) and the document's hyperlink list (`ExObjListContainer`, 2.10.1).

use std::collections::HashMap;

use deckcraft_model::text::{Action, Hyperlink};
use deckcraft_model::{MediaId, SlideId};

use crate::doc::rt;
use crate::record::Rec;

/// One `ExHyperlinkContainer`: its target and location strings.
#[derive(Clone, Debug, Default)]
pub struct ExHyperlink {
    pub target: String,
    pub location: String,
}

/// The document's hyperlinks by `exHyperlinkId`.
pub type Links = HashMap<u32, ExHyperlink>;

/// Read the `ExObjListContainer` of the document container.
pub fn links(document: &Rec) -> Links {
    let mut out = Links::new();
    let Some(list) = document.child(rt::EX_OBJ_LIST) else { return out };
    for h in list.children_of(rt::EX_HYPERLINK) {
        let Some(id) = h.child(rt::EX_HYPERLINK_ATOM).and_then(|a| a.u32(0)) else { continue };
        let mut link = ExHyperlink::default();
        for s in h.children_of(rt::CSTRING) {
            match s.instance {
                1 => link.target = cstring(&s),
                3 => link.location = cstring(&s),
                _ => {}
            }
        }
        out.entry(id).or_insert(link);
    }
    out
}

/// A `CString` record body: UTF-16LE, any odd trailing byte ignored.
pub(crate) fn cstring(r: &Rec) -> String {
    let units: Vec<u16> = (0..r.data.len() / 2).filter_map(|i| crate::cfb::u16_at(r.data, i * 2)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

/// The shape action an `InteractiveInfo` container (0x0FF2) describes, or `None` when it has no
/// usable action and no sound. `slides` maps a `SlidePersistAtom` slide id to the slide it became;
/// `sounds` maps an `InteractiveInfoAtom.soundIdRef` to the media item it became.
pub fn hyperlink(container: &Rec, links: &Links, slides: &HashMap<u32, SlideId>, sounds: &HashMap<u32, MediaId>) -> Option<Hyperlink> {
    let info = container.child(rt::INTERACTIVE_INFO_ATOM)?;
    if info.data.len() < 13 {
        return None;
    }
    let macro_name = || container.children_of(rt::CSTRING).find(|s| s.instance == 2).map(|s| cstring(&s)).unwrap_or_default();
    let flags = info.u8(11)?;
    let sound = info.u32(0).filter(|&id| id != 0).and_then(|id| sounds.get(&id).copied());
    let stop_sound = flags & 0x2 != 0;
    let action = match info.u8(8)? {
        1 => Action::Macro { name: macro_name() },
        2 => Action::Program { path: macro_name() },
        3 => match info.u8(10)? {
            1 => Action::NextSlide,
            2 => Action::PreviousSlide,
            3 => Action::FirstSlide,
            4 => Action::LastSlide,
            5 => Action::LastViewed,
            6 => Action::EndShow,
            _ => return None,
        },
        4 => {
            let link = links.get(&info.u32(4)?)?;
            match info.u8(12)? {
                0 => Action::NextSlide,
                1 => Action::PreviousSlide,
                2 => Action::FirstSlide,
                3 => Action::LastSlide,
                7 => {
                    let first = link.location.split(',').next()?.trim();
                    Action::Slide { slide: *slides.get(&first.parse::<u32>().ok()?)? }
                }
                8 if !link.location.is_empty() && !link.target.is_empty() => Action::Url { url: format!("{}#{}", link.target, link.location) },
                8 | 10 if !link.target.is_empty() => Action::Url { url: link.target.clone() },
                9 if !link.target.is_empty() => {
                    let mut parts = link.location.splitn(3, ',');
                    let _slide_id = parts.next();
                    let slide_index = parts.next().and_then(|n| n.trim().parse::<u32>().ok());
                    let slide_title = parts.next().unwrap_or_default().to_string();
                    Action::OtherPresentation { path: link.target.clone(), slide_index, slide_title }
                }
                _ => return None,
            }
        }
        6 => Action::PlayMedia,
        7 => Action::CustomShow { name: macro_name(), returns: flags & 0x4 != 0 },
        // No action: the sound (or stopping the previous one) is the whole effect.
        0 if sound.is_some() || stop_sound => Action::NoAction,
        _ => return None,
    };
    Some(Hyperlink {
        action,
        tooltip: String::new(),
        highlight_click: flags & 0x1 != 0,
        sound,
        stop_sound,
        zoom_return: None,
        history: None,
        target_frame: None,
    })
}
