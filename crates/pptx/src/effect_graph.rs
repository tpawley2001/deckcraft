//! Retention of shape effect containers, without evaluating or rendering the graph.

use deckcraft_model::{EffectGraphSource, Shape, style::Effects};

use crate::{
    read::Part,
    xml::{El, W},
};

/// Preserve the bounded part's graph with the namespace bindings needed on a later save.
pub fn keep_source(part: &Part, graph: &El, effects: &Option<Effects>) -> Option<EffectGraphSource> {
    let mut graph = graph.clone();
    if !graph.attrs.iter().any(|(k, _)| k == "xmlns")
        && let Some((k, v)) = part.ns.iter().find(|(k, _)| k == "xmlns")
    {
        graph.attrs.push((k.clone(), v.clone()));
    }
    let xml = part.keep_inner(&graph);
    valid_source(&xml).then(|| EffectGraphSource { xml, effects: effects.clone() })
}

/// Native JSON can supply XML too: check bounds, well-formedness, namespaces and relationships
/// before writing it verbatim. Effect references are names within the graph, not OPC links.
fn valid_source(xml: &str) -> bool {
    use quick_xml::{NsReader, events::Event, name::ResolveResult};
    if xml.len() > crate::opc::MAX_XML_PART {
        return false;
    }
    let mut reader = NsReader::from_str(xml);
    let mut depth = 0usize;
    let mut nodes = 0usize;
    let mut root_seen = false;
    loop {
        let Ok((ns, event)) = reader.read_resolved_event() else { return false };
        let start = matches!(&event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                nodes = nodes.saturating_add(1);
                if nodes > crate::xml::MAX_NODES || depth >= crate::xml::MAX_DEPTH || matches!(ns, ResolveResult::Unknown(_)) {
                    return false;
                }
                if depth == 0 {
                    if root_seen
                        || e.local_name().as_ref() != b"effectDag"
                        || !matches!(ns, ResolveResult::Bound(n) if n.as_ref() == crate::opc::NS_A.as_bytes())
                    {
                        return false;
                    }
                    root_seen = true;
                }
                for attr in e.attributes() {
                    let Ok(attr) = attr else { return false };
                    if attr.normalized_value(quick_xml::XmlVersion::default()).is_err() {
                        return false;
                    }
                    let (ns, _) = reader.resolver().resolve_attribute(attr.key);
                    if matches!(ns, ResolveResult::Unknown(_))
                        || matches!(ns, ResolveResult::Bound(n) if n.as_ref() == crate::opc::NS_R.as_bytes()
                            || n.as_ref() == b"http://purl.oclc.org/ooxml/officeDocument/relationships")
                    {
                        return false;
                    }
                }
                if start {
                    depth += 1;
                }
            }
            Event::End(_) => {
                let Some(next) = depth.checked_sub(1) else { return false };
                depth = next;
            }
            Event::DocType(_) | Event::Decl(_) | Event::CData(_) | Event::GeneralRef(_) => return false,
            Event::Text(t) if t.as_ref().iter().any(|b| !b.is_ascii_whitespace()) => return false,
            Event::Eof => return root_seen && depth == 0,
            _ => {}
        }
    }
}

/// Explicit edits to modelled effects win; geometry, text and position do not affect reuse.
pub fn write_source(w: &mut W, shape: &Shape) -> bool {
    if let Some(source) = &shape.effect_graph_source
        && shape.effects == source.effects
        && valid_source(&source.xml)
    {
        w.raw(&source.xml);
        return true;
    }
    false
}
