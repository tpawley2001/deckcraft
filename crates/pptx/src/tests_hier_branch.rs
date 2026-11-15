//! `dgm:hierBranch` on a node's presentation point is read into `DiagramNode::hier_branch`
//! (serialised as `hierBranch`): an empty element is `std` (the attribute default), `val` is kept as
//! written, and a node without one has none.

fn data(pres: &str) -> String {
    format!(
        r#"<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst>
<dgm:pt modelId="D" type="doc"><dgm:prSet/><dgm:spPr/><dgm:t><a:bodyPr/><a:p><a:endParaRPr/></a:p></dgm:t></dgm:pt>
<dgm:pt modelId="A"><dgm:prSet/><dgm:spPr/><dgm:t><a:bodyPr/><a:p><a:r><a:t>Top</a:t></a:r></a:p></dgm:t></dgm:pt>
<dgm:pt modelId="B"><dgm:prSet/><dgm:spPr/><dgm:t><a:bodyPr/><a:p><a:r><a:t>Mid</a:t></a:r></a:p></dgm:t></dgm:pt>
<dgm:pt modelId="C"><dgm:prSet/><dgm:spPr/><dgm:t><a:bodyPr/><a:p><a:r><a:t>Leaf</a:t></a:r></a:p></dgm:t></dgm:pt>
{pres}
</dgm:ptLst><dgm:cxnLst>
<dgm:cxn modelId="1" srcId="D" destId="A" srcOrd="0" destOrd="0"/>
<dgm:cxn modelId="2" srcId="A" destId="B" srcOrd="0" destOrd="0"/>
<dgm:cxn modelId="3" srcId="B" destId="C" srcOrd="0" destOrd="0"/>
</dgm:cxnLst></dgm:dataModel>"#
    )
}

fn branches(pres: &str) -> Vec<serde_json::Value> {
    let xml = data(pres);
    let doc = crate::xml::parse(xml.as_bytes()).unwrap();
    let nodes = crate::dgm::outline(&doc.root);
    assert_eq!(nodes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Top", "Mid", "Leaf"]);
    nodes.iter().map(|n| serde_json::to_value(n).unwrap().get("hierBranch").cloned().unwrap_or(serde_json::Value::Null)).collect()
}

#[test]
fn empty_hier_branch_is_std_and_val_is_kept() {
    let pres = r#"<dgm:pt modelId="P1" type="pres"><dgm:prSet presAssocID="A" presName="hierRoot1"><dgm:presLayoutVars><dgm:hierBranch val="init"/></dgm:presLayoutVars></dgm:prSet><dgm:spPr/></dgm:pt>
<dgm:pt modelId="P2" type="pres"><dgm:prSet presAssocID="B" presName="hierRoot2"><dgm:presLayoutVars><dgm:hierBranch/></dgm:presLayoutVars></dgm:prSet><dgm:spPr/></dgm:pt>"#;
    let b = branches(pres);
    assert_eq!(b[0], "init");
    assert_eq!(b[1], "std");
    assert_eq!(b[2], serde_json::Value::Null, "a node without dgm:hierBranch has none");
}

#[test]
fn no_hier_branch_anywhere_reads_none() {
    let b = branches("");
    assert!(b.iter().all(|v| v.is_null()), "{b:?}");
}
