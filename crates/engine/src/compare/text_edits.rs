//! Word-level revisions inside one text box: the inserted, deleted and changed pieces of text
//! between the open deck's text body and the compared file's, and applying one of them to the open
//! deck while the rest of the box keeps its runs and formatting.
//!
//! The two plain texts (`\n` between paragraphs) are split into tokens (a word, a run of
//! whitespace, each paragraph break on its own) and compared with Myers' shortest edit script.
//! Changed tokens with only whitespace between them form one edit.

use deckcraft_model::text::RunKind;
use deckcraft_model::{Paragraph, Run, TextBody};
use serde::Serialize;

use super::ChangeKind;

/// More tokens than this on either side: no word-level list, the whole-object change stays.
const MAX_TOKENS: usize = 4000;
/// More edits than this: no word-level list.
const MAX_EDITS: usize = 50;
/// Token insertions plus deletions the diff looks through before giving up (bounds time and
/// memory; past it the whole-object change stays).
const MAX_STEPS: usize = 1000;
/// Characters of each side quoted in an edit's `detail`.
const DETAIL_CHARS: usize = 60;

/// One inserted, deleted or changed piece of text inside a changed text box.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEdit {
    /// `changed` (the deck has some words where the file has others), `deleted` (only in the
    /// open deck) or `inserted` (only in the compared file).
    pub kind: ChangeKind,
    /// `deck` or `file` for text one side has alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_in: Option<&'static str>,
    /// 0-based paragraph of the open deck's text where the edit starts.
    pub paragraph: usize,
    /// The deck's text of the edit (empty for inserted).
    pub deck: String,
    /// The file's text of the edit (empty for deleted).
    pub file: String,
    /// Readable: `Inserted "quick"`, `Deleted "lazy"`, `Changed "slow" to "quick"`.
    pub detail: String,
    /// Character range in the deck's plain text.
    #[serde(skip)]
    pub(crate) deck_range: (usize, usize),
    /// Character range in the file's plain text.
    #[serde(skip)]
    pub(crate) file_range: (usize, usize),
    /// How many earlier edits of the same shape have the same deck and file text.
    #[serde(skip)]
    pub(crate) occurrence: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Break,
}

struct Tok<'a> {
    s: &'a str,
    class: Class,
    /// Character offsets in the plain text.
    start: usize,
    end: usize,
}

fn tokens(text: &str) -> Vec<Tok<'_>> {
    let class = |c: char| match c {
        '\n' => Class::Break,
        c if c.is_whitespace() => Class::Space,
        _ => Class::Word,
    };
    let mut out = vec![];
    // (class, byte start, char start) of the token being read.
    let mut cur: Option<(Class, usize, usize)> = None;
    let mut n = 0;
    fn push<'a>(out: &mut Vec<Tok<'a>>, text: &'a str, (k, b, c): (Class, usize, usize), end_b: usize, end_c: usize) {
        if let Some(s) = text.get(b..end_b) {
            out.push(Tok { s, class: k, start: c, end: end_c });
        }
    }
    for (b, c) in text.char_indices() {
        let k = class(c);
        match cur {
            Some(t) if t.0 == k && k != Class::Break => {}
            Some(t) => {
                push(&mut out, text, t, b, n);
                cur = Some((k, b, n));
            }
            None => cur = Some((k, b, n)),
        }
        n += 1;
    }
    if let Some(t) = cur {
        push(&mut out, text, t, text.len(), n);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Same,
    Del,
    Ins,
}

/// The edit script turning `a` into `b`; `None` past [`MAX_STEPS`].
fn script(a: &[&str], b: &[&str]) -> Option<Vec<Op>> {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a2, b2) = (a.get(pre..)?, b.get(pre..)?);
    let suf = a2.iter().rev().zip(b2.iter().rev()).take_while(|(x, y)| x == y).count();
    let am = a2.get(..a2.len().saturating_sub(suf))?;
    let bm = b2.get(..b2.len().saturating_sub(suf))?;
    let mut ops = vec![Op::Same; pre];
    ops.extend(myers(am, bm)?);
    ops.extend(std::iter::repeat_n(Op::Same, suf));
    Some(ops)
}

/// Myers' greedy shortest edit script, keeping each round's furthest points to walk back.
fn myers(a: &[&str], b: &[&str]) -> Option<Vec<Op>> {
    let (n, m) = (isize::try_from(a.len()).ok()?, isize::try_from(b.len()).ok()?);
    let max = a.len().saturating_add(b.len());
    if max == 0 {
        return Some(vec![]);
    }
    let limit = isize::try_from(max.min(MAX_STEPS)).ok()?;
    let at = |v: &[isize], d: isize, k: isize| usize::try_from(k + d).ok().and_then(|i| v.get(i)).copied().unwrap_or(0);
    let same = |x: isize, y: isize| {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return false };
        matches!((a.get(x), b.get(y)), (Some(p), Some(q)) if p == q)
    };
    // trace[d][k + d]: the furthest x on diagonal k after d steps.
    let mut trace: Vec<Vec<isize>> = vec![];
    let mut prev: Vec<isize> = vec![];
    let mut done = false;
    for d in 0..=limit {
        let mut v = vec![0isize; usize::try_from(2 * d + 1).ok()?];
        let mut k = -d;
        while k <= d {
            let down = k == -d || (k != d && at(&prev, d - 1, k - 1) < at(&prev, d - 1, k + 1));
            let mut x = if d == 0 {
                0
            } else if down {
                at(&prev, d - 1, k + 1)
            } else {
                at(&prev, d - 1, k - 1) + 1
            };
            let mut y = x - k;
            while x < n && y < m && same(x, y) {
                x += 1;
                y += 1;
            }
            if let Some(slot) = usize::try_from(k + d).ok().and_then(|i| v.get_mut(i)) {
                *slot = x;
            }
            if x >= n && y >= m {
                done = true;
                break;
            }
            k += 2;
        }
        trace.push(v.clone());
        prev = v;
        if done {
            break;
        }
    }
    if !done {
        return None;
    }
    let mut ops = vec![];
    let (mut x, mut y) = (n, m);
    for d in (0..trace.len()).rev() {
        let di = isize::try_from(d).ok()?;
        if di == 0 {
            while x > 0 && y > 0 {
                ops.push(Op::Same);
                x -= 1;
                y -= 1;
            }
            break;
        }
        let pv = trace.get(d - 1)?;
        let k = x - y;
        let down = k == -di || (k != di && at(pv, di - 1, k - 1) < at(pv, di - 1, k + 1));
        let pk = if down { k + 1 } else { k - 1 };
        let px = at(pv, di - 1, pk);
        let py = px - pk;
        while x > px && y > py {
            ops.push(Op::Same);
            x -= 1;
            y -= 1;
        }
        ops.push(if down { Op::Ins } else { Op::Del });
        (x, y) = (px, py);
    }
    ops.reverse();
    Some(ops)
}

/// The word-level edits between the open deck's body `deck` and the file's `file`; empty when the
/// texts are the same or past the caps (then the whole-object change stands alone).
pub(crate) fn diff(deck: &TextBody, file: &TextBody) -> Vec<TextEdit> {
    let (dt, ft) = (deck.text(), file.text());
    if dt == ft {
        return vec![];
    }
    let (a, b) = (tokens(&dt), tokens(&ft));
    if a.len() > MAX_TOKENS || b.len() > MAX_TOKENS {
        return vec![];
    }
    let sa: Vec<&str> = a.iter().map(|t| t.s).collect();
    let sb: Vec<&str> = b.iter().map(|t| t.s).collect();
    let Some(ops) = script(&sa, &sb) else { return vec![] };
    // Maximal runs of changed tokens: (deck lo, deck hi, file lo, file hi) token indices.
    let mut runs: Vec<(usize, usize, usize, usize)> = vec![];
    let (mut i, mut j) = (0usize, 0usize);
    let mut open: Option<(usize, usize)> = None;
    for op in ops.iter().chain(std::iter::once(&Op::Same)) {
        match op {
            Op::Same => {
                if let Some((lo_a, lo_b)) = open.take() {
                    runs.push((lo_a, i, lo_b, j));
                }
                i += 1;
                j += 1;
            }
            Op::Del | Op::Ins => {
                open.get_or_insert((i, j));
                if *op == Op::Del {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
    }
    // Runs with only (unchanged) whitespace between them are one edit.
    let mut merged: Vec<(usize, usize, usize, usize)> = vec![];
    for r in runs {
        if let Some(last) = merged.last_mut()
            && a.get(last.1..r.0).is_some_and(|gap| gap.iter().all(|t| t.class == Class::Space))
        {
            last.1 = r.1;
            last.3 = r.3;
            continue;
        }
        merged.push(r);
    }
    if merged.len() > MAX_EDITS {
        return vec![];
    }
    let span = |t: &[Tok<'_>], lo: usize, hi: usize, total: usize| -> (usize, usize, String) {
        let start = t.get(lo).map_or(total, |x| x.start);
        let end = if hi > lo { t.get(hi - 1).map_or(start, |x| x.end) } else { start };
        (start, end, t.get(lo..hi).unwrap_or_default().iter().map(|x| x.s).collect())
    };
    let (da, fa) = (dt.chars().count(), ft.chars().count());
    let mut out: Vec<TextEdit> = vec![];
    for (alo, ahi, blo, bhi) in merged {
        let (ds, de, deck_text) = span(&a, alo, ahi, da);
        let (fs, fe, file_text) = span(&b, blo, bhi, fa);
        let paragraph = a.get(..alo).unwrap_or_default().iter().filter(|t| t.class == Class::Break).count();
        let (kind, only_in, detail) = if deck_text.is_empty() {
            (ChangeKind::Inserted, Some("file"), format!("Inserted \"{}\"", quote(&file_text)))
        } else if file_text.is_empty() {
            (ChangeKind::Deleted, Some("deck"), format!("Deleted \"{}\"", quote(&deck_text)))
        } else {
            (ChangeKind::Changed, None, format!("Changed \"{}\" to \"{}\"", quote(&deck_text), quote(&file_text)))
        };
        let occurrence = out.iter().filter(|e| e.deck == deck_text && e.file == file_text).count();
        out.push(TextEdit {
            kind,
            only_in,
            paragraph,
            deck: deck_text,
            file: file_text,
            detail,
            deck_range: (ds, de),
            file_range: (fs, fe),
            occurrence,
        });
    }
    out
}

/// An edit's text for its detail: trimmed, breaks as spaces, shortened.
fn quote(s: &str) -> String {
    let s: String = s.trim().chars().map(|c| if c == '\n' || c == '\u{b}' { ' ' } else { c }).collect();
    if s.chars().count() > DETAIL_CHARS { format!("{}…", s.chars().take(DETAIL_CHARS).collect::<String>()) } else { s }
}

/// A body flattened to what its plain text is made of.
#[derive(Clone, Copy)]
enum Unit<'a> {
    /// A character of a text run, with the run it came from: (from the file, paragraph, run).
    Ch(char, (bool, usize, usize), &'a Run),
    /// A run that is not split (a line break, field, equation or an empty text run).
    Atom(&'a Run),
    /// The break before this paragraph.
    Para(&'a Paragraph),
}

impl Unit<'_> {
    fn width(&self) -> usize {
        match self {
            Unit::Ch(..) | Unit::Para(_) => 1,
            Unit::Atom(r) => r.char_len(),
        }
    }
}

fn flatten(body: &TextBody, file: bool) -> Vec<Unit<'_>> {
    let mut out = vec![];
    for (pi, p) in body.paragraphs.iter().enumerate() {
        if pi > 0 {
            out.push(Unit::Para(p));
        }
        for (ri, r) in p.runs.iter().enumerate() {
            if r.kind == RunKind::Text && !r.text.is_empty() {
                out.extend(r.text.chars().map(|c| Unit::Ch(c, (file, pi, ri), r)));
            } else {
                out.push(Unit::Atom(r));
            }
        }
    }
    out
}

/// The units covering characters `[s, e)`; `None` when an unsplittable run straddles an edge.
fn cover(units: &[Unit<'_>], (s, e): (usize, usize)) -> Option<(usize, usize)> {
    let mut starts = Vec::with_capacity(units.len());
    let mut pos = 0usize;
    for u in units {
        starts.push(pos);
        pos = pos.saturating_add(u.width());
    }
    let lo = starts.partition_point(|p| *p < s);
    let hi = starts.partition_point(|p| *p < e).max(lo);
    let ends_at = |i: usize| starts.get(i).copied().unwrap_or(0).saturating_add(units.get(i).map_or(0, Unit::width));
    if lo > 0 && ends_at(lo - 1) > s {
        return None;
    }
    if hi > 0 && ends_at(hi - 1) > e {
        return None;
    }
    Some((lo, hi))
}

fn head(p: &Paragraph) -> Paragraph {
    Paragraph { level: p.level, props: p.props.clone(), runs: vec![], def_props: p.def_props.clone(), end_props: p.end_props.clone() }
}

/// The open deck's body `deck` with edit `e` taken from the file's body `file`: the deck's
/// characters of the edit replaced by the file's, inserted characters and paragraphs keeping the
/// file's formatting, everything else as it was. `None` when the edit no longer fits the bodies.
pub(crate) fn apply(deck: &TextBody, file: &TextBody, e: &TextEdit) -> Option<TextBody> {
    let (du, fu) = (flatten(deck, false), flatten(file, true));
    let (dlo, dhi) = cover(&du, e.deck_range)?;
    let (flo, fhi) = cover(&fu, e.file_range)?;
    let units = du.get(..dlo)?.iter().chain(fu.get(flo..fhi)?).chain(du.get(dhi..)?);
    let mut paras = vec![head(deck.paragraphs.first()?)];
    let mut last: Option<(bool, usize, usize)> = None;
    for u in units {
        let cur = paras.last_mut()?;
        match *u {
            Unit::Para(p) => {
                paras.push(head(p));
                last = None;
            }
            Unit::Atom(r) => {
                cur.runs.push(r.clone());
                last = None;
            }
            Unit::Ch(c, key, r) => match cur.runs.last_mut() {
                Some(run) if last == Some(key) => run.text.push(c),
                _ => {
                    cur.runs.push(Run { text: c.to_string(), ..r.clone() });
                    last = Some(key);
                }
            },
        }
    }
    let body = TextBody { paragraphs: paras, ..deck.clone() };
    // The result must be the deck's text with the edit's characters swapped.
    let dt: Vec<char> = deck.text().chars().collect();
    let ft: Vec<char> = file.text().chars().collect();
    let want: String = dt.get(..e.deck_range.0)?.iter().chain(ft.get(e.file_range.0..e.file_range.1)?).chain(dt.get(e.deck_range.1..)?).collect();
    (body.text() == want).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edits(a: &str, b: &str) -> Vec<(String, String)> {
        diff(&TextBody::from_text(a), &TextBody::from_text(b)).into_iter().map(|e| (e.deck.trim().to_string(), e.file.trim().to_string())).collect()
    }

    #[test]
    fn words_next_to_each_other_are_one_edit_and_others_are_separate() {
        assert_eq!(edits("a slow brown fox jumps", "a quick red fox jumps"), vec![("slow brown".into(), "quick red".into())]);
        assert_eq!(edits("one two three four", "1 two three 4"), vec![("one".into(), "1".into()), ("four".into(), "4".into())]);
    }

    #[test]
    fn applying_every_edit_gives_the_files_text() {
        let cases = [
            ("The slow fox\nover the lazy dog", "The quick fox\nover the dog"),
            ("a\nb\nc", "a\nc\nd"),
            ("", "new words\nhere"),
            ("gone entirely", ""),
            ("x  y", "x y z"),
        ];
        for (a, b) in cases {
            let file = TextBody::from_text(b);
            let mut deck = TextBody::from_text(a);
            // Applied one at a time, each against a fresh diff.
            for _ in 0..20 {
                let Some(e) = diff(&deck, &file).into_iter().next() else { break };
                deck = apply(&deck, &file, &e).expect("applies");
            }
            assert_eq!(deck.text(), b, "{a:?} -> {b:?}");
        }
    }

    #[test]
    fn too_many_edits_list_none() {
        let a: Vec<String> = (0..120).map(|i| format!("w{i}")).collect();
        let b: Vec<String> = (0..120).map(|i| if i % 2 == 0 { format!("x{i}") } else { format!("w{i}") }).collect();
        assert!(edits(&a.join(" "), &b.join(" ")).is_empty());
    }
}
