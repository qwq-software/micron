//! Promote compatible CSS boxes to editable layout. Keep unsupported layouts
//! freeform rather than changing the imported positions on the next edit.
use super::*;
use taffy::style::ExpandedLengthPercentage;

pub(super) fn tracks(value: &str) -> Option<Vec<i32>> {
    let track = |s: &str| {
        if let Some(n) = s.strip_suffix("fr") {
            let weight = n.parse::<i32>().ok()?;
            (1..=100).contains(&weight).then_some(-weight)
        } else {
            let width = css::px(s)?.round() as i32;
            (1..=10000).contains(&width).then_some(width)
        }
    };
    let words = |s| css::paint::split(s, char::is_whitespace);
    let mut tracks = Vec::new();
    for word in words(value) {
        let (count, group) = if let Some(args) = word
            .strip_prefix("repeat(")
            .and_then(|v| v.strip_suffix(')'))
        {
            let (n, group) = args.split_once(',')?;
            (n.trim().parse::<usize>().ok()?, group.trim())
        } else {
            (1, word)
        };
        if !(1..=128).contains(&count) {
            return None;
        }
        let start = tracks.len();
        for item in words(group) {
            let size = if let Some(args) = item
                .strip_prefix("minmax(")
                .and_then(|v| v.strip_suffix(')'))
            {
                let (min, max) = args.split_once(',')?;
                if css::px(min.trim())? != 0. {
                    return None;
                }
                max.trim()
            } else {
                item
            };
            tracks.push(track(size)?);
            if tracks.len() > 128 {
                return None;
            }
        }
        let end = tracks.len();
        if end == start || start + count * (end - start) > 128 {
            return None;
        }
        for _ in 1..count {
            tracks.extend_from_within(start..end)
        }
    }
    (!tracks.is_empty()).then_some(tracks)
}

pub(super) fn layout(l: &mut Layer, s: &Style, b: &Layout, parent_flow: usize) {
    use taffy::util::MaybeResolve;
    let edges = if s.box_sizing == BoxSizing::ContentBox {
        [
            b.padding.left + b.padding.right + b.border.left + b.border.right,
            b.padding.top + b.padding.bottom + b.border.top + b.border.bottom,
        ]
    } else {
        [0.; 2]
    };
    for (a, (min, max)) in [
        (s.min_size.width, s.max_size.width),
        (s.min_size.height, s.max_size.height),
    ]
    .into_iter()
    .enumerate()
    {
        let fixed = |d: LengthPercentageAuto| {
            d.maybe_resolve(None, |_, _| 0.)
                .map_or(0, |v| (v + edges[a]).round().clamp(0., 100000.) as i32)
        };
        l.style.minimum[a] = fixed(min);
        let hi = fixed(max);
        l.style.maximum[a] = if hi > 0 {
            hi.max(l.style.minimum[a])
        } else {
            0
        };
    }
    if s.position != Position::Absolute
        && matches!(parent_flow, 1 | 2)
        && s.flex_grow == 1.
        && s.flex_basis.maybe_resolve(Some(1.), |_, _| 0.) == Some(0.)
    {
        l.style.sizing[usize::from(parent_flow == 1)] = document::Size::Fill;
    }
    l.style.absolute = s.position == Position::Absolute;
    if l.kind != 1 {
        return;
    }
    let vertical = s.flex_direction == FlexDirection::Column;
    l.flow = match s.display {
        Display::Flex if vertical => 1,
        Display::Flex if s.flex_direction == FlexDirection::Row => 2,
        Display::Grid if l.style.tracks.as_ref().is_some_and(|t| !t[0].is_empty()) => 3,
        _ => return,
    };
    l.style.container = true;
    l.style.text_baseline = l.flow == 2 && s.align_items == AlignItems::BASELINE;
    if l.flow == 3 {
        l.style.columns = l.style.tracks.as_ref().unwrap()[0].len() as i32;
    }
    let gap = |v: LengthPercentage, dim: f32| {
        match v.expand() {
            ExpandedLengthPercentage::Length(n) => n,
            ExpandedLengthPercentage::Percent(f) => f * dim,
            #[allow(unreachable_patterns)]
            _ => 0.,
        }
        .round()
        .clamp(0., 10000.) as i32
    };
    let x = gap(s.gap.width, b.size.width);
    let y = gap(s.gap.height, b.size.height);
    (l.gap, l.style.gap_y) = if vertical { (y, x) } else { (x, y) };
    let (p, r) = (b.padding, b.border);
    l.style.insets = Some(
        [
            p.top + r.top,
            p.right + r.right,
            p.bottom + r.bottom,
            p.left + r.left,
        ]
        .map(|n| n.round().clamp(0., 10000.) as i32),
    );
    l.style.distribute = s.justify_content == JustifyContent::SPACE_BETWEEN;
    l.style.wrap = s.flex_wrap == FlexWrap::Wrap;
    let main = match s.justify_content {
        JustifyContent::CENTER => 1,
        JustifyContent::END | JustifyContent::FLEX_END => 2,
        _ => 0,
    };
    let cross = match s.align_items {
        AlignItems::CENTER => 1,
        AlignItems::END | AlignItems::FLEX_END => 2,
        _ => 0,
    };
    l.style.alignment = if vertical {
        main * 3 + cross
    } else {
        cross * 3 + main
    };
}
