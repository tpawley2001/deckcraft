use super::style::{Cell, ParaShaped};
use super::{FontFace, ParaProps};

pub(crate) fn measure_str(face: &FontFace, size: f64, s: &str) -> (f64, Vec<(u32, f64)>) {
    let g = deckcraft_fonts::shape(face, s, &[], |c| c);
    let k = size / face.upem.max(1.0);
    let mut x = 0.0;
    let mut out = vec![];
    for gl in g {
        out.push((gl.gid, x + gl.x_offset as f64 * k));
        x += gl.x_advance as f64 * k;
    }
    (x, out)
}

/// Single line spacing as a multiple of the font size. PowerPoint spaces single-spaced lines 1.2
/// times the size apart in every font (observed on twenty Latin, CJK, Thai and Indic fonts at 18
/// and 40 pt), whatever the font's own ascent and descent.
///
/// Caveat: this was measured on one Windows install of desktop PowerPoint. It may be a Windows or
/// machine setting; PowerPoint on macOS or the web may space lines by the font's own metrics.
/// Keep it a single tunable value, and re-measure on the other platform before changing it.
pub(crate) const LINE_PITCH: f64 = 1.2;

/// A line's height above and below the baseline at `size`: [`LINE_PITCH`] × size, split where
/// the font's Windows ascent and descent put the baseline.
pub(crate) fn line_metrics(face: &FontFace, size: f64) -> (f64, f64) {
    let h = size * LINE_PITCH;
    (h * face.line_split, h * (1.0 - face.line_split))
}

/// How far (pt) a line may run past its box before it wraps. PowerPoint keeps a line that is a few
/// hundredths of a point too wide on one line: "2003" in 9 pt bold Arial measures 20.0215 pt and
/// stays whole in a 20 pt box. 1/16 pt is half of PowerPoint's 1/576-inch layout unit, wide enough
/// for such rounding, far narrower than any glyph, so a real overflow still wraps.
pub(crate) const FIT_SLACK: f64 = 1.0 / 16.0;

/// A line whose rounded width ([`fit_adv`]) is exactly its available width counts as full: the
/// word that fills it wraps when there is an earlier place to break. Measured from PowerPoint's PDF
/// export of a legacy deck: "There are more than 160 large natural gas pipeline systems in the U.S."
/// in 20 pt bold Times New Roman on a 597.125 pt line. Exact advances sum to 597.764 pt; rounded to
/// 1/8 pt they sum to exactly 597.125 pt, and PowerPoint wraps "U.S.". The rounded model matches its
/// word starts on that line to within 0.09 pt (its words are drawn a little wider, at hinted widths,
/// and the gaps narrower; the space positions follow the rounded advances). A word with no break
/// opportunity that exactly fills its line stays whole and keeps [`FIT_SLACK`] ("2003" in 9 pt bold
/// Arial rounds to exactly 20.0 pt and stays on a 20.0 pt line). "Interns are useful computer savvy
/// individuals." (30 pt Arial, 606.125 pt rounded on a 606.6 pt line) is under its width either
/// way. The epsilon only absorbs floating-point noise in the width (well under 1/8 pt).
const FULL_EPS: f64 = 1e-6;

/// An advance as the line breaker counts it: rounded to the nearest 1/8 pt. PowerPoint lays text
/// out in 1/576-inch master units and rounds each glyph advance to one before deciding whether a
/// line fits. Measured from its PDF export: "Interns are useful computer savvy individuals." in
/// 30 pt Arial sums to 606.958 pt exactly but 606.125 pt rounded, and stays on one 606.6 pt line.
/// Only where a line breaks uses this; glyph positions and drawn widths keep the exact advances.
/// A non-finite advance stays non-finite, as before.
fn fit_adv(adv: f64) -> f64 {
    (adv * 8.0).round() / 8.0
}

/// Hangul syllables and jamo: PowerPoint wraps Korean at word boundaries (spaces), not between
/// syllables.
fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}' | '\u{AC00}'..='\u{D7FF}')
}

/// East Asian commas and full stops, the punctuation PowerPoint lets hang past the end of a line
/// (`hangingPunct`). Closing brackets don't hang: "「。」" overflowing by its "」" moves to the next
/// line whole.
fn is_hanging_punct(c: char) -> bool {
    matches!(c, '、' | '。' | '，' | '．' | '､' | '｡')
}

/// Small kana, the prolonged sound mark and iteration marks: PowerPoint keeps them off the start
/// of a line (strict Japanese line breaking), where UAX #14's default allows a break before them.
fn is_cj_nonstarter(c: char) -> bool {
    matches!(
        c,
        'ぁ' | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'っ'
            | 'ゃ'
            | 'ゅ'
            | 'ょ'
            | 'ゎ'
            | 'ゕ'
            | 'ゖ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | 'ヮ'
            | 'ヵ'
            | 'ヶ'
            | 'ー'
            | '々'
            | '〻'
            | 'ゝ'
            | 'ゞ'
            | 'ヽ'
            | 'ヾ'
            | '\u{31F0}'..='\u{31FF}'
            | 'ｧ'..='ｰ'
    )
}

/// A character that continues a Latin-style word: a letter or digit that Unicode does not break
/// between, as opposed to CJK ideographs, kana, spaces, punctuation and symbols such as `&` or `×`
/// (which share the AL and AI line-break classes with letters).
fn is_word_char(c: char) -> bool {
    use unicode_linebreak::BreakClass::{Alphabetic, Ambiguous, HebrewLetter, Numeric};
    matches!(unicode_linebreak::break_property(c as u32), Alphabetic | Ambiguous | HebrewLetter | Numeric) && c.is_alphanumeric()
}

/// Break opportunities: allowed[i] = a line may start at char i. Unicode line breaking, then
/// PowerPoint's differences: without `latinLnBrk` a word doesn't break after `/`, `\`, `?`, `!`, `}`
/// or `+` inside a word (measured in PowerPoint 2016 for Windows; before an ideograph or a space
/// the Unicode break stays), Korean breaks only between words, and a tab wraps together with the
/// word directly after it (a line may start at a tab, never between a tab and a following word).
/// Without `latinLnBrk` a closing `)` or `]` directly followed by an opening `(` or `[` does not
/// break either: PowerPoint wraps "(§75.19(c)(1)(iv)(C))" as one word (measured for `)(`; the
/// square-bracket pairs are assumed to match), where UAX #14 (LB31) breaks between them.
/// A line may start at a `/` that follows a space (U+0020, not a no-break space) and precedes a
/// non-space, so a path wraps as "in the /home" / "/xmclimate/...", where UAX #14 (LB13) forbids it.
pub(crate) fn break_opportunities(text: &str, latin_break: bool) -> (Vec<bool>, Vec<bool>) {
    let n = text.chars().count();
    let mut allowed = vec![false; n + 1];
    let mut mandatory = vec![false; n + 1];
    let mut byte_to_char = std::collections::HashMap::new();
    for (ci, (b, _)) in text.char_indices().enumerate() {
        byte_to_char.insert(b, ci);
    }
    byte_to_char.insert(text.len(), n);
    for (b, op) in unicode_linebreak::linebreaks(text) {
        if let Some(&ci) = byte_to_char.get(&b) {
            if let Some(a) = allowed.get_mut(ci) {
                *a = true;
            }
            if op == unicode_linebreak::BreakOpportunity::Mandatory
                && let Some(m) = mandatory.get_mut(ci)
            {
                *m = true;
            }
        }
    }
    let chars: Vec<char> = text.chars().collect();
    allow_closing_quote_space_open(&chars, &mut allowed);
    for (i, w) in chars.windows(2).enumerate() {
        let (prev, next) = (w[0], w[1]);
        // PowerPoint never breaks after a zero-width space, nor before an em dash (only after it).
        let keep = if (is_hangul(prev) && is_hangul(next)) || prev == '\u{200B}' || next == '\u{2014}' || is_cj_nonstarter(next) {
            false
        } else {
            latin_break
                || (!matches!(prev, '/' | '\\' | '?' | '!' | '}' | '+') || !is_word_char(next))
                    && !(matches!(prev, ')' | ']') && matches!(next, '(' | '['))
        };
        if !keep
            && !mandatory.get(i + 1).copied().unwrap_or(false)
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = false;
        }
        // PowerPoint glues a tab to the word right after it (UAX #14 would break after the tab,
        // class BA): a line may start at the tab, but not between the tab and that word. A tab
        // followed by spaces keeps the break after the spaces.
        if prev == '\t'
            && !next.is_whitespace()
            && !mandatory.get(i + 1).copied().unwrap_or(false)
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = false;
        }
        if next == '\t'
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = true;
        }
        // PowerPoint breaks after a hyphen-minus that follows a space and precedes a digit
        // ("9/1/87 -" / "7/4/94"), where UAX #14 (LB25, HY × NU) keeps "-7" together as a
        // negative number. The break at the space stays too.
        if prev == '-'
            && next.is_ascii_digit()
            && i.checked_sub(1).and_then(|j| chars.get(j)) == Some(&' ')
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = true;
        }
        // PowerPoint also breaks after a hyphen-minus between a letter or digit and a digit
        // ("1998-" / "1999", "281-" / "483-0304", "0.15-" / "0.56)", "CP-" / "526,555",
        // "NASA-STD-" / "8719.8", "e-" / "2DEG"), measured in Microsoft 365 PowerPoint PDFs;
        // UAX #14 (LB25, HY × NU) keeps them together. A hyphen after punctuation ("(-5") is
        // unchanged.
        if prev == '-'
            && next.is_ascii_digit()
            && i.checked_sub(1).and_then(|j| chars.get(j)).is_some_and(|c| c.is_alphanumeric())
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = true;
        }
    }
    for (i, w) in chars.windows(3).enumerate() {
        if w[0] == ' '
            && w[1] == '/'
            && !w[2].is_whitespace()
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = true;
        }
    }
    (allowed, mandatory)
}

/// Opening quotation marks (general category Pi).
const OPENING_QUOTES: [char; 12] =
    ['\u{AB}', '\u{2018}', '\u{201B}', '\u{201C}', '\u{201F}', '\u{2039}', '\u{2E02}', '\u{2E04}', '\u{2E09}', '\u{2E0C}', '\u{2E1C}', '\u{2E20}'];

/// A line may start at an opening bracket after a closing (or ASCII) quotation mark and spaces.
/// `unicode-linebreak` implements UAX #14 15.0, whose LB15 `QU SP* × OP` glues them together;
/// 15.1 narrowed it to opening quotes (LB15a/LB15b), which matches PowerPoint: it starts
/// `“Resiliency”   (Nassif: 3246A)` on a new line at the `(`, not mid-word.
fn allow_closing_quote_space_open(chars: &[char], allowed: &mut [bool]) {
    use unicode_linebreak::BreakClass::{OpenPunctuation, Quotation};
    // The last non-space char seen so far.
    let mut before_spaces: Option<char> = None;
    for (i, w) in chars.windows(2).enumerate() {
        let (c, next) = (w[0], w[1]);
        if c != ' ' {
            before_spaces = Some(c);
            continue;
        }
        if unicode_linebreak::break_property(next as u32) == OpenPunctuation
            && let Some(q) = before_spaces
            && unicode_linebreak::break_property(q as u32) == Quotation
            && !OPENING_QUOTES.contains(&q)
            && let Some(a) = allowed.get_mut(i + 1)
        {
            *a = true;
        }
    }
}

pub(crate) struct RawLine {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// End including trailing spaces / the break char consumed.
    next: usize,
}

/// Wrapping geometry of one paragraph: line widths, start offsets, wrap flag and tab settings.
pub(crate) struct BreakParams<'a> {
    pub(crate) first_w: f64,
    pub(crate) rest_w: f64,
    pub(crate) wrap: bool,
    pub(crate) tab_stops: &'a [Tab],
    pub(crate) default_tab: f64,
    pub(crate) x0_first: f64,
    pub(crate) x0_rest: f64,
}

pub(crate) fn break_lines(p: &ParaShaped, params: &BreakParams) -> Vec<RawLine> {
    let BreakParams { first_w, rest_w, wrap, tab_stops, default_tab, x0_first, x0_rest } = *params;
    let text: String = p.cells.iter().map(|c| c.ch).collect();
    let (allowed, _) = break_opportunities(&text, p.props.latin_line_break.unwrap_or(false));
    let hang = p.props.hanging_punct.unwrap_or(false);
    let n = p.cells.len();
    let mut lines = vec![];
    let mut start = 0;
    if n == 0 {
        return vec![RawLine { start: 0, end: 0, next: 0 }];
    }
    while start < n {
        let avail = if lines.is_empty() { first_w } else { rest_w };
        let x0 = if lines.is_empty() { x0_first } else { x0_rest };
        let mut x = 0.0;
        // Running width in rounded advances ([`fit_adv`]): decides the fit; `x` stays exact.
        let mut fx = 0.0;
        let mut last_break: Option<usize> = None;
        let mut glue_until: Option<usize> = None;
        // Cells placed by a tab aligned to the line's right edge ([`aligns_to_edge`]) never wrap.
        let mut edge_until: Option<usize> = None;
        let mut i = start;
        let mut end = n;
        let mut next = n;
        while i < n {
            let c = p.cells.get(i).map(|c| c.ch).unwrap_or(' ');
            if c == '\u{b}' || c == '\n' {
                end = i;
                next = i + 1;
                break;
            }
            let adv = if c == '\t' {
                if aligns_to_edge(x0 + x, tab_stops, i == start, lines.is_empty(), x0 + avail) {
                    // The text up to the next tab or line end is placed to end at the edge.
                    edge_until = Some((i + 1..n).find(|&j| p.cells.get(j).is_some_and(|c| matches!(c.ch, '\t'..='\u{b}'))).unwrap_or(n));
                }
                tab_advance(x0 + x, tab_stops, default_tab, tab_segment(&p.cells, i), i == start, lines.is_empty(), x0 + avail)
            } else {
                p.cells.get(i).map(|c| c.adv).unwrap_or(0.0)
            };
            let fit = fx + fit_adv(adv);
            let breakable = |j: usize| p.cells.get(j).is_none_or(|c| c.breakable(j));
            if i > start && allowed.get(i).copied().unwrap_or(false) && breakable(i) {
                last_break = Some(i);
            }
            // Closing East Asian punctuation hangs past the end instead of wrapping
            // (`hangingPunct`); the line breaks after it.
            if wrap && hang && fit > avail + FIT_SLACK && fx <= avail + FIT_SLACK && is_hanging_punct(c) && i > start {
                end = i + 1;
                next = i + 1;
                break;
            }
            // A tab that would run past the end moves to the next line (and to its first stop there).
            if wrap && c == '\t' && fit > avail + FIT_SLACK && i > start {
                end = i;
                next = i;
                while end > start && p.cells.get(end - 1).is_some_and(|c| c.ch == ' ') {
                    end -= 1;
                }
                break;
            }
            // A line that starts with a tab carries the word glued to it whole, even past the end,
            // as long as that word alone would fit the line (else it breaks mid-word as usual).
            if wrap && glue_until.is_none() && fit > avail + FIT_SLACK && !c.is_whitespace() && i > start && last_break.is_none_or(|b| b <= start) {
                glue_until = glued_word_end(p, &allowed, start, i, avail);
            }
            // At a break opportunity the line must come in under its width ([`FULL_EPS`]); a word
            // with nowhere to break only breaks mid-word once past the width plus [`FIT_SLACK`].
            let over = edge_until.is_none_or(|e| i >= e)
                && if last_break.is_some_and(|b| b > start) { fit > avail - FULL_EPS } else { fit > avail + FIT_SLACK };
            if wrap && glue_until.is_none_or(|g| i >= g) && over && !c.is_whitespace() && i > start {
                // Break at the last opportunity, or force mid-word (between clusters).
                let b = last_break
                    .filter(|b| *b > start)
                    .unwrap_or_else(|| (start + 1..=i).rev().find(|&j| breakable(j)).or_else(|| (i + 1..n).find(|&j| breakable(j))).unwrap_or(n));
                end = b;
                next = b;
                // Trailing spaces belong to the line but don't count.
                while end > start && p.cells.get(end - 1).is_some_and(|c| c.ch == ' ') {
                    end -= 1;
                }
                break;
            }
            x += adv;
            fx = fit;
            i += 1;
        }
        if i >= n {
            end = n;
            next = n;
        }
        lines.push(RawLine { start, end, next });
        if next <= start {
            // No progress: force one char.
            let last = lines.len() - 1;
            let to = (start + 1..n).find(|&j| p.cells.get(j).is_none_or(|c| c.breakable(j))).unwrap_or(n);
            if let Some(l) = lines.get_mut(last) {
                l.end = to;
                l.next = to;
            }
            start = to;
        } else {
            start = next;
        }
        if next == n && p.cells.last().is_some_and(|c| c.ch == '\u{b}') && start >= n {
            // A trailing line break opens an empty last line.
            lines.push(RawLine { start: n, end: n, next: n });
        }
    }
    lines
}

/// End of the word glued to the tab(s) a line starts with, when the line from `start` is only
/// tabs and one word that overflows at `i`, and that word alone fits `avail`: the line keeps the
/// whole word rather than splitting it after its tab moved down. `None` otherwise.
fn glued_word_end(p: &ParaShaped, allowed: &[bool], start: usize, i: usize, avail: f64) -> Option<usize> {
    let cells = p.cells.get(start..)?;
    let tabs = cells.iter().take_while(|c| c.ch == '\t').count();
    let word = start.checked_add(tabs)?;
    if tabs == 0 || word > i {
        return None;
    }
    let mut end = i;
    while end < p.cells.len() && !allowed.get(end).copied().unwrap_or(true) {
        end += 1;
    }
    let w: f64 = p.cells.get(word..end)?.iter().filter(|c| !c.ch.is_whitespace()).map(|c| fit_adv(c.adv)).sum();
    (w <= avail + FIT_SLACK).then_some(end)
}

/// How a tab stop aligns the text after it (`a:tab/@algn`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum TabAlign {
    Left,
    Center,
    Right,
    /// The first "." of the text sits at the stop (text without one ends there).
    Decimal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tab {
    pos: f64,
    align: TabAlign,
    /// The stop `tabs_of` adds at a hanging indent's `marL`, not one the paragraph lists.
    implicit: bool,
}

/// The paragraph's tab stops in position order (a stop at no finite position is left out), so
/// [`tab_advance`] finds the next one by binary search instead of a scan per tab.
pub(crate) fn tabs_of(props: &ParaProps) -> Vec<Tab> {
    let mut tabs: Vec<Tab> = props
        .tabs
        .as_ref()
        .map(|t| {
            t.iter()
                .filter(|s| s.pos.is_finite())
                .map(|s| Tab {
                    pos: s.pos,
                    align: match s.align.as_str() {
                        "ctr" => TabAlign::Center,
                        "r" => TabAlign::Right,
                        "dec" => TabAlign::Decimal,
                        _ => TabAlign::Left,
                    },
                    implicit: false,
                })
                .collect()
        })
        .unwrap_or_default();
    tabs.sort_by(|a, b| a.pos.total_cmp(&b.pos));
    // A hanging indent's `marL` is an implicit left tab stop: on a line that starts left of `marL`
    // (the first line of a hanging-indent paragraph), the first tab lands there and later tabs at
    // the next stops, as PowerPoint lays them out (#1683).
    let margin_left = props.margin_left.unwrap_or(0.0);
    let indent = props.indent.unwrap_or(0.0);
    if indent < 0.0 && margin_left > 0.0 && margin_left.is_finite() && !tabs.iter().any(|t| (t.pos - margin_left).abs() < 0.5) {
        let at = tabs.partition_point(|t| t.pos < margin_left);
        tabs.insert(at, Tab { pos: margin_left, align: TabAlign::Left, implicit: true });
    }
    tabs
}

/// Width of the text after the tab at cell `i` up to the next tab or line break, and the width of
/// that text before its first ".".
pub(crate) fn tab_segment(cells: &[Cell], i: usize) -> (f64, f64) {
    let mut w = 0.0;
    let mut dec = None;
    for c in cells.iter().skip(i + 1) {
        if matches!(c.ch, '\t'..='\u{b}') {
            break;
        }
        if c.ch == '.' && dec.is_none() {
            dec = Some(w);
        }
        w += c.adv;
    }
    (w, dec.unwrap_or(w))
}

/// The stop a tab at `x` goes to ([`tab_advance`]), or `None` for the default-stop grid. The
/// implicit `marL` stop belongs to the first line only: a later line already starts at `marL`, and
/// negative character spacing that dips its cursor left of it does not bring the stop back.
fn next_stop(x: f64, stops: &[Tab], at_line_start: bool, first_line: bool) -> Option<&Tab> {
    if x.is_nan() {
        // A NaN `x` (a NaN spacing upstream) skips the lookup and takes the finite default-stop path.
        return None;
    }
    // `stops` is in position order (`tabs_of`): the next stop is the first past x (or at x, for a
    // tab that starts its line).
    let mut first = if at_line_start { stops.partition_point(|s| s.pos < x - 0.5) } else { stops.partition_point(|s| s.pos <= x + 0.5) };
    while stops.get(first).is_some_and(|s| s.implicit && (!first_line || (at_line_start && s.pos <= x + 0.5))) {
        first += 1;
    }
    stops.get(first)
}

/// Does a tab at `x` align the text after it to a stop past `right` (right, centre or decimal),
/// which then acts as a stop at the line's edge? The text it places ends at the edge by
/// construction, so it fits the line.
pub(crate) fn aligns_to_edge(x: f64, stops: &[Tab], at_line_start: bool, first_line: bool, right: f64) -> bool {
    right.is_finite() && next_stop(x, stops, at_line_start, first_line).is_some_and(|s| s.align != TabAlign::Left && s.pos > right)
}

/// Advance of a tab at `x` (from the start edge) to the next stop, placing the text after it
/// (`seg`: its width, and its width before the decimal point) as the stop aligns it but never
/// moving back, as PowerPoint does; past the last stop, to the next default stop. A tab that is
/// the first cell of its line (`at_line_start`) also takes a stop at `x` itself (within 0.5 pt),
/// so a stop at the line's start edge keeps the text there; the implicit `marL` stop is not taken
/// at `x` (a wrapped line already starts at `marL`, and its tab goes on to the next stop).
///
/// `right` is the line's right edge in the same coordinate space as `x` (the text area's left
/// edge plus the line's start offset and width): a stop set past that edge acts as one at the
/// edge, as PowerPoint treats it (a right-aligned stop there ends the text at the margin).
pub(crate) fn tab_advance(x: f64, stops: &[Tab], default_tab: f64, seg: (f64, f64), at_line_start: bool, first_line: bool, right: f64) -> f64 {
    if let Some(s) = next_stop(x, stops, at_line_start, first_line) {
        // Past the edge, the stop's text ends at the edge: a left or right stop sits at it, a
        // centre or decimal stop moves in by the text after its alignment point (#1663).
        let pos = if right.is_finite() && right > 0.0 && s.pos > right {
            match s.align {
                TabAlign::Left | TabAlign::Right => right,
                TabAlign::Center => (right - seg.0 / 2.0).max(0.0),
                TabAlign::Decimal => (right - (seg.0 - seg.1).max(0.0)).max(0.0),
            }
        } else {
            s.pos
        };
        let to = (pos - x).max(0.0);
        return match s.align {
            TabAlign::Left => to,
            TabAlign::Right => (to - seg.0).max(0.0),
            TabAlign::Center => (to - seg.0 / 2.0).max(0.0),
            TabAlign::Decimal => (to - seg.1).max(0.0),
        };
    }
    let d = if default_tab > 1.0 { default_tab } else { 72.0 };
    let next = ((x / d).floor() + 1.0) * d;
    (next - x).max(1.0)
}

#[cfg(test)]
mod tab_tests {
    use super::*;

    #[test]
    fn a_nan_position_takes_the_finite_default_stop() {
        let stops = [Tab { pos: 100.0, align: TabAlign::Left, implicit: false }];
        assert!(tab_advance(f64::NAN, &stops, 72.0, (0.0, 0.0), false, true, 600.0).is_finite());
        assert_eq!(tab_advance(10.0, &stops, 72.0, (0.0, 0.0), false, true, 600.0), 90.0);
        assert_eq!(tab_advance(100.0, &stops, 72.0, (0.0, 0.0), true, true, 600.0), 0.0);
        assert!(tab_advance(f64::NAN, &stops, 72.0, (0.0, 0.0), true, true, 600.0).is_finite());
    }

    #[test]
    fn an_implicit_stop_at_the_line_start_is_skipped() {
        let implicit = [Tab { pos: 27.0, align: TabAlign::Left, implicit: true }];
        assert_eq!(tab_advance(27.0, &implicit, 72.0, (0.0, 0.0), true, true, 600.0), 45.0);
        assert_eq!(tab_advance(0.0, &implicit, 72.0, (0.0, 0.0), true, true, 600.0), 27.0);
        let explicit = [Tab { pos: 27.0, align: TabAlign::Left, implicit: false }];
        assert_eq!(tab_advance(27.0, &explicit, 72.0, (0.0, 0.0), true, true, 600.0), 0.0);
    }

    /// Row C: on the first line, a second tab past `marL` goes to the next default stop.
    #[test]
    fn a_later_tab_past_marl_takes_the_next_default_stop() {
        let stops = [Tab { pos: 27.0, align: TabAlign::Left, implicit: true }];
        assert_eq!(tab_advance(40.0, &stops, 72.0, (0.0, 0.0), false, true, 600.0), 32.0);
        assert_eq!(tab_advance(100.0, &stops, 72.0, (0.0, 0.0), false, true, 600.0), 44.0);
    }

    #[test]
    fn a_stop_past_the_line_ends_at_its_edge() {
        let stops = [Tab { pos: 700.0, align: TabAlign::Right, implicit: false }];
        // Right-aligned text after the tab ends at the line's right edge, not 700.
        assert_eq!(tab_advance(0.0, &stops, 72.0, (100.0, 100.0), false, true, 600.0), 500.0);
        // A stop inside the line keeps its own position.
        assert_eq!(tab_advance(0.0, &stops, 72.0, (100.0, 100.0), false, true, 800.0), 600.0);
    }

    #[test]
    fn an_offset_line_clamps_to_its_absolute_right_edge() {
        // The stop and the edge are absolute coordinates: a 100 pt start offset does not move the
        // edge in to 500 pt, so an inside stop at 550 stays there and one past 600 ends at 600.
        let inside = [Tab { pos: 550.0, align: TabAlign::Right, implicit: false }];
        assert_eq!(tab_advance(100.0, &inside, 72.0, (100.0, 100.0), false, true, 600.0), 350.0);
        let past = [Tab { pos: 700.0, align: TabAlign::Right, implicit: false }];
        assert_eq!(tab_advance(100.0, &past, 72.0, (100.0, 100.0), false, true, 600.0), 400.0);
    }
}
