//! Data lines as a transit map. Each source, or each named trace, is a
//! coloured line that runs left to right through the stations it reaches.
//!
//! A station's column is how many steps it is from the start. Between two
//! columns every line runs level, turns once at 45 degrees and runs level
//! again. The turns meet in the middle, so no two lines share a stretch.

use crate::card::{blank, place};
use crate::cells::{merge, unlabelled};
use crate::doubt::MARK;
use crate::finish::{Placed, Plan, samples, scene, simplify};
use crate::flow::{instead, ranks};
use crate::scene::*;
use crate::text::{fit, widest};
use crate::trail::Trace;
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Edge, Id, Model, ROOT, Rich, Span};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Between two lines side by side, and the unit that every height is in.
const LANE: f64 = 8.0;
/// How far apart sloping lines start, to look as far apart as level ones.
const SLOPE: f64 = 11.3;
const NAME_W: f64 = 104.0;
const NAME_H: f64 = 14.0;
/// Half a station's mark.
const STOP: f64 = 7.0;
/// Lines with a colour of their own. More can't be told apart.
const MOST: usize = 12;
/// Steps past other stations before the map can't be drawn quickly, or read.
const MOST_STEPS: usize = 40_000;

struct Link<'a> {
    edge: Cow<'a, Edge>,
    from: usize,
    to: usize,
    /// The data runs right to left here.
    back: bool,
    lanes: Vec<usize>,
}

/// A station, or a place where a line passes through a column.
#[derive(Default)]
struct Node {
    station: Option<usize>,
    lanes: Vec<usize>,
    above: i64,
    below: i64,
    y: i64,
    /// Nodes in the next column, with a lane they share.
    next: Vec<(usize, usize)>,
    last: Vec<(usize, usize)>,
}

impl Node {
    fn slot(&self, lane: usize) -> i64 {
        self.lanes.iter().position(|&l| l == lane).unwrap_or(0) as i64
    }
}

pub fn arrange(m: &Model, measure: Measure, small: bool, traces: &[Trace]) -> Scene {
    let (stations, mut links) = links(m);
    if links.is_empty() {
        let text = "a transit map draws data lines, and there are none here. Write one as `a -[data]-> b`".into();
        return scene(m, measure, Plan { width: 60.0, height: 24.0, warnings: vec![Warning { at: Span::default(), text }], ..Plan::default() });
    }
    let mut warnings = Vec::new();
    let names = colour(m, &stations, &mut links, traces, &mut warnings);
    let rank = columns(m, &stations, &mut links);
    let steps: usize = links.iter().map(|l| rank[l.from].abs_diff(rank[l.to])).sum();
    if steps > MOST_STEPS {
        return instead(m, measure, small, &format!("its {} data lines pass too many other stations", links.len()));
    }

    let words: Vec<Vec<Rich>> = stations
        .iter()
        .map(|&i| {
            let (lines, cut) = fit(measure, Style::Text, &m[i].label, NAME_W, 3);
            if cut {
                warnings.push(Warning { at: m[i].at.clone(), text: format!("the name of `{}` doesn't fit its station, so the end is left off", m[i].path) });
            }
            lines
        })
        .collect();
    let mut nodes: Vec<Node> = (0..stations.len()).map(|s| Node { station: Some(s), ..Node::default() }).collect();
    let mut cols: Vec<Vec<usize>> = vec![vec![]; rank.iter().max().map_or(0, |r| r + 1)];
    let mut order: Vec<(usize, usize)> = (0..stations.len()).map(|s| (usize::MAX, s)).collect();
    for l in &links {
        for s in [l.from, l.to] {
            order[s].0 = order[s].0.min(l.lanes[0]);
        }
    }
    order.sort_unstable();
    order.into_iter().for_each(|(_, s)| cols[rank[s]].push(s));
    let mut chains = Vec::new();
    for l in &links {
        let (a, b) = if l.back { (l.to, l.from) } else { (l.from, l.to) };
        let mut chain = vec![a];
        for col in cols.iter_mut().take(rank[b]).skip(rank[a] + 1) {
            col.push(nodes.len());
            chain.push(nodes.len());
            nodes.push(Node { lanes: l.lanes.clone(), ..Node::default() });
        }
        chain.push(b);
        for i in [a, b] {
            nodes[i].lanes.extend(&l.lanes);
        }
        for w in chain.windows(2) {
            nodes[w[0]].next.push((w[1], l.lanes[0]));
            nodes[w[1]].last.push((w[0], l.lanes[0]));
        }
        chains.push(chain);
    }
    for n in &mut nodes {
        n.lanes.sort_unstable();
        n.lanes.dedup();
        let up = |px: f64| (px / LANE).ceil() as i64;
        let high = n.station.map_or(LANE / 2.0, |s| STOP + 5.0 + NAME_H * words[s].len() as f64);
        n.above = up(high);
        n.below = n.lanes.len() as i64 - 1 + up(if n.station.is_some() { STOP + 6.0 } else { LANE / 2.0 });
    }
    untangle(&nodes, &mut cols);
    settle(&mut nodes, &cols);

    // A question mark goes beside the end of a name, clear of the lines.
    let unsure = |s: usize| m[stations[s]].status == Some(Status::Unconfirmed);
    let last = |s: usize| words[s].last().map_or(0.0, |l| crate::text::width(measure, Style::Text, l));

    // Across the page.
    let zones: Vec<Option<String>> = cols.iter().map(|c| zone(m, c.iter().filter_map(|&n| nodes[n].station).map(|s| stations[s]))).collect();
    let titled = zones.iter().any(Option::is_some);
    let mut left = Vec::new();
    let mut x = 0.0;
    for (c, col) in cols.iter().enumerate() {
        let wide = col
            .iter()
            .filter_map(|&n| nodes[n].station)
            .fold(24.0f64, |w, s| w.max(widest(measure, Style::Text, &words[s])).max(if unsure(s) { last(s) + 2.0 * (MARK + 3.0) } else { 0.0 }));
        let title = zones[c].as_ref().map_or(0.0, |z| measure.width(Style::Head, z) + 4.0);
        let wide = (wide + 16.0).max(title).ceil();
        let turn = col
            .iter()
            .flat_map(|&n| nodes[n].next.iter().map(move |&(k, lane)| (n, k, lane)))
            .map(|(n, k, _)| {
                nodes[n].lanes.iter().filter(|l| nodes[k].lanes.contains(l)).map(|&l| (nodes[n].y + nodes[n].slot(l) - nodes[k].y - nodes[k].slot(l)).abs()).max().unwrap_or(0)
            })
            .max()
            .unwrap_or(0);
        left.push((x, wide));
        x += wide + if c + 1 < cols.len() { (turn as f64 * LANE + 16.0).max(40.0) } else { 0.0 };
    }
    let width = x;
    let top = nodes.iter().map(|n| n.y - n.above).min().unwrap_or(0);
    let head = if titled { 34.0 } else { 6.0 };
    let y_of = |n: &Node, slot: i64| head + 4.0 + (n.y - top + slot) as f64 * LANE;
    let height = nodes.iter().map(|n| y_of(n, n.below)).fold(0.0, f64::max) + 8.0;
    let mid = |c: usize| left[c].0 + left[c].1 / 2.0;

    let mut turns: Vec<Turns> = cols.iter().map(|_| Turns::default()).collect();
    let mut paths: Vec<(usize, usize, Vec<Point>)> = Vec::new();
    let mut bends = Vec::new();
    for (i, l) in links.iter().enumerate() {
        let start = rank[chains[i][0]];
        for &lane in &l.lanes {
            let at = |k: usize| {
                let n = &nodes[chains[i][k]];
                y_of(n, n.slot(lane))
            };
            let (n, path) = (chains[i].len(), paths.len());
            paths.push((i, lane, vec![Point { x: mid(start), y: at(0) }]));
            bends.extend((1..n).map(|k| (((at(k) - at(k - 1)).abs() * 8.0) as i64, path, k, start + k - 1, at(k - 1), at(k))));
            paths[path].2.resize(2 * n, Point::default());
            paths[path].2[2 * n - 1] = Point { x: mid(start + n - 1), y: at(n - 1) };
        }
    }
    // The shortest turns have the least room to move, so they choose first.
    bends.sort_by_key(|b| (b.0, b.1, b.2));
    for (_, path, k, gap, a, b) in bends {
        let centre = (left[gap].0 + left[gap].1 + left[gap + 1].0) / 2.0;
        let x = centre + turns[gap].choose(a, b, paths[path].1);
        let half = (b - a).abs() / 2.0;
        paths[path].2[2 * k - 1] = Point { x: x - half, y: a };
        paths[path].2[2 * k] = Point { x: x + half, y: b };
    }

    let mut ground = Vec::new();
    let mut c = 0;
    while titled && c < cols.len() {
        let mut to = c;
        while to + 1 < cols.len() && zones[to + 1] == zones[c] {
            to += 1;
        }
        let edge = |c: usize| if c == 0 { 0.0 } else { (left[c - 1].0 + left[c - 1].1 + left[c].0) / 2.0 + 2.0 };
        let (x, right) = (edge(c), if to + 1 < cols.len() { edge(to + 1) - 4.0 } else { width });
        let texts = zones[c].iter().map(|z| place(Style::Head, Ink::Muted, Anchor::Start, x + 10.0, 21.0, &z.as_str().into())).collect();
        ground.push(Ground::Band { rect: Rect { x, y: 0.0, w: right - x, h: height }, layer: "zone".into(), texts });
        c = to + 1;
    }
    let boxes = stations
        .iter()
        .enumerate()
        .map(|(s, &i)| {
            let (n, x) = (&nodes[s], mid(rank[s]));
            let (y, long) = (y_of(n, 0), (n.lanes.len() - 1) as f64 * LANE);
            let stop = Rect { x: x - STOP, y: y - STOP, w: 2.0 * STOP, h: long + 2.0 * STOP };
            let (w, h) = (widest(measure, Style::Text, &words[s]).max(2.0 * STOP), NAME_H * words[s].len() as f64);
            let mut b = blank(&m[i], Rect { x: x - w / 2.0, y: stop.y - 5.0 - h, w, h: h + 5.0 + stop.h }, 0);
            b.stop = Some(stop);
            b.doubt = unsure(s).then(|| Point { x: x + last(s) / 2.0 + 3.0 + MARK / 2.0, y: stop.y - 5.0 - NAME_H / 2.0 });
            b.tone = m[i].tone.map(|t| (t, Point { x, y: y + long / 2.0 }));
            b.texts = words[s].iter().enumerate().map(|(k, t)| place(Style::Text, Ink::Ink, Anchor::Middle, x, b.rect.y + 11.0 + NAME_H * k as f64, t)).collect();
            b
        })
        .collect();
    // A trace that nothing here is on has no colour to explain.
    let shown: BTreeSet<usize> = paths.iter().map(|p| p.1).collect();
    let lines = paths
        .into_iter()
        .map(|(i, lane, points)| {
            let mut points = simplify(&points);
            if links[i].back {
                points.reverse();
            }
            Placed { track: Some(names[lane].1), ..Placed::new(unlabelled(links[i].edge.clone()), points) }
        })
        .collect();
    let mut s = scene(m, measure, Plan { width, height, ground, boxes, lines, warnings, plain: true });
    let back: BTreeSet<(&str, &str)> = links.iter().filter(|l| l.back).map(|l| (m[l.edge.from].path.as_str(), m[l.edge.to].path.as_str())).collect();
    for r in s.routes.iter_mut().filter(|r| back.contains(&(r.from.as_str(), r.to.as_str()))) {
        // Everything else runs to the right.
        let longest = r.points.windows(2).filter(|w| w[0].y == w[1].y).max_by(|a, b| (a[0].x - a[1].x).total_cmp(&(b[0].x - b[1].x)));
        r.marks.extend(longest.map(|w| (Point { x: (w[0].x + w[1].x) / 2.0, y: w[0].y }, 180.0)));
    }
    samples(measure, &mut s, names.into_iter().enumerate().filter(|n| shown.contains(&n.0)).map(|(_, (name, track))| (Line::Data, Part::Track(track), name)).collect());
    s
}

/// The stations and the data lines between them. A container that has lines of
/// its own is a station, and joins on to what's inside it.
fn links(m: &Model) -> (Vec<Id>, Vec<Link<'_>>) {
    let edges: Vec<Cow<Edge>> = merge(m).into_iter().map(|e| e.1).filter(|e| e.line == Line::Data).collect();
    let ends: BTreeSet<Id> = edges.iter().flat_map(|e| [e.from, e.to]).collect();
    let stations: Vec<Id> = m.walk(ROOT).into_iter().filter(|i| ends.contains(i)).collect();
    let at: BTreeMap<Id, usize> = stations.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let mut out: Vec<Link> = edges
        .into_iter()
        .filter(|e| at.contains_key(&e.from) && at.contains_key(&e.to))
        .map(|edge| {
            let (from, to) = (at[&edge.from], at[&edge.to]);
            Link { edge, from, to, back: false, lanes: vec![] }
        })
        .collect();
    let feeds: BTreeSet<usize> = out.iter().map(|l| l.from).collect();
    let fed: BTreeSet<usize> = out.iter().map(|l| l.to).collect();
    let sample = out.first().map(|l| (*l.edge).clone());
    for (s, &i) in stations.iter().enumerate().filter(|s| !m[*s.1].is_leaf()) {
        let inside = m.walk(i).into_iter().filter_map(|k| at.get(&k).copied());
        let into = fed.contains(&s);
        for k in inside.filter(|k| if into { !fed.contains(k) } else { !feeds.contains(k) }) {
            let (from, to) = if into { (s, k) } else { (k, s) };
            let Some(e) = &sample else { continue };
            let edge =
                Edge { from: stations[from], to: stations[to], label: Rich::default(), tip: Rich::default(), status: None, both: false, volume: 0.0, weight: 0, ..e.clone() };
            out.push(Link { edge: Cow::Owned(edge), from, to, back: false, lanes: vec![] });
        }
    }
    (stations, out)
}

/// Gives every link the coloured lines that use it, and returns their names.
fn colour(m: &Model, stations: &[Id], links: &mut [Link], traces: &[Trace], warnings: &mut Vec<Warning>) -> Vec<(String, usize)> {
    let mut names: Vec<(String, usize)> = Vec::new();
    let others = |names: &mut Vec<(String, usize)>, say: &str| {
        names.push((say.into(), OTHERS));
        names.len() - 1
    };
    if !traces.is_empty() {
        for (k, t) in traces.iter().take(MOST).enumerate() {
            names.push((t.label.clone(), k));
            for s in &t.steps {
                let hit = |l: &Link| (m.within(s.from, l.edge.from) || m.within(l.edge.from, s.from)) && (m.within(s.to, l.edge.to) || m.within(l.edge.to, s.to));
                let exact = links.iter().position(|l| l.edge.from == s.from && l.edge.to == s.to);
                if let Some(i) = exact.or_else(|| links.iter().position(hit)) {
                    links[i].lanes.push(k);
                }
            }
        }
    } else {
        let mut next = vec![vec![]; stations.len()];
        let mut start = vec![true; stations.len()];
        for (i, l) in links.iter().enumerate() {
            next[l.from].push(i);
            start[l.to] = false;
        }
        // A loop with no way in starts at its first station.
        let mut seen = vec![false; stations.len()];
        let mut sources: Vec<usize> = Vec::new();
        let order = (0..stations.len()).filter(|&s| start[s]).chain((0..stations.len()).filter(|&s| !start[s]));
        for s in order {
            if !seen[s] {
                sources.push(s);
                reach(&next, links, s, |v, _| !std::mem::replace(&mut seen[v], true));
            }
        }
        let own = if sources.len() > MOST { MOST - 1 } else { sources.len() };
        for (k, &s) in sources.iter().take(own).enumerate() {
            names.push((flat_name(m, stations[s]), k));
            let mut seen = vec![false; stations.len()];
            let mut hit = Vec::new();
            reach(&next, links, s, |v, i| {
                hit.extend(i);
                !std::mem::replace(&mut seen[v], true)
            });
            hit.into_iter().for_each(|i| links[i].lanes.push(k));
        }
        if own < sources.len() {
            let text = format!("only {own} of the {} sources have a colour of their own, use `only` or a `trace` to show fewer", sources.len());
            warnings.push(Warning { at: Span::default(), text });
            let k = others(&mut names, "Other sources");
            let mut seen = vec![false; stations.len()];
            let mut hit = Vec::new();
            for &s in &sources[own..] {
                reach(&next, links, s, |v, i| {
                    hit.extend(i);
                    !std::mem::replace(&mut seen[v], true)
                });
            }
            hit.into_iter().for_each(|i| links[i].lanes.push(k));
        }
    }
    if links.iter().any(|l| l.lanes.is_empty()) {
        let k = others(&mut names, "Other data");
        links.iter_mut().filter(|l| l.lanes.is_empty()).for_each(|l| l.lanes.push(k));
    }
    for l in links {
        l.lanes.sort_unstable();
        l.lanes.dedup();
    }
    names
}

/// Follows the links from a station. `see` gets each station with the link that
/// led there, and says whether to go on from it.
fn reach(next: &[Vec<usize>], links: &[Link], from: usize, mut see: impl FnMut(usize, Option<usize>) -> bool) {
    see(from, None);
    let mut todo = vec![from];
    while let Some(v) = todo.pop() {
        for &i in &next[v] {
            if see(links[i].to, Some(i)) {
                todo.push(links[i].to);
            }
        }
    }
}

fn flat_name(m: &Model, i: Id) -> String {
    m[i].label.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The column of each station. Reports that end a line go last, so every line
/// finishes on one side.
fn columns(m: &Model, stations: &[Id], links: &mut [Link]) -> Vec<usize> {
    let mut next = vec![vec![]; stations.len()];
    links.iter().for_each(|l| next[l.from].push(l.to as u32));
    let mut rank = ranks(&next);
    let last = rank.iter().copied().max().unwrap_or(0);
    for (s, &i) in stations.iter().enumerate() {
        if next[s].is_empty() && m[i].kind == "report" {
            rank[s] = last;
        }
    }
    links.iter_mut().for_each(|l| l.back = rank[l.from] >= rank[l.to]);
    rank
}

/// What the stations in a column have in common.
fn zone(m: &Model, of: impl Iterator<Item = Id>) -> Option<String> {
    let of: Vec<Id> = of.collect();
    let first = &m[*of.first()?];
    let same = |f: &dyn Fn(Id) -> bool| of.iter().all(|&i| f(i));
    if let Some(t) = first.tone.filter(|&t| same(&|i| m[i].tone == Some(t))) {
        let w = t.word();
        return Some(w[..1].to_uppercase() + &w[1..]);
    }
    let plural = match first.kind.as_str() {
        "source" => "Sources",
        "dataset" => "Datasets",
        "report" => "Reports",
        "metric" => "Metrics",
        "pipeline" => "Pipelines",
        "app" => "Apps",
        "storage" => "Storage",
        _ => "",
    };
    let parent = first.parent.filter(|&p| p != ROOT && of.len() > 1 && same(&|i| m[i].parent == Some(p)));
    if let Some(p) = parent {
        return Some(flat_name(m, p)).filter(|n| n.chars().count() <= 24);
    }
    (!plural.is_empty() && same(&|i| m[i].kind == first.kind)).then(|| plural.into())
}

/// Reorders the columns to cross fewer lines.
fn untangle(nodes: &[Node], cols: &mut [Vec<usize>]) {
    let mut at = vec![0usize; nodes.len()];
    let number = |cols: &[Vec<usize>], at: &mut Vec<usize>| cols.iter().flat_map(|c| c.iter().enumerate()).for_each(|(k, &n)| at[n] = k);
    number(cols, &mut at);
    let mut best = (crossings(nodes, cols, &at), cols.to_vec());
    for pass in 0..8 {
        if best.0 == 0 {
            break;
        }
        let right = pass % 2 == 0;
        let mut order: Vec<usize> = (0..cols.len()).collect();
        if !right {
            order.reverse();
        }
        for c in order {
            let mean = |n: usize| {
                let near = if right { &nodes[n].last } else { &nodes[n].next };
                if near.is_empty() { at[n] as f64 } else { near.iter().map(|k| at[k.0] as f64).sum::<f64>() / near.len() as f64 }
            };
            let mut list: Vec<(f64, usize, usize)> = cols[c].iter().map(|&n| (mean(n), at[n], n)).collect();
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (k, (_, _, n)) in list.into_iter().enumerate() {
                cols[c][k] = n;
                at[n] = k;
            }
        }
        let now = crossings(nodes, cols, &at);
        if now < best.0 {
            best = (now, cols.to_vec());
        }
    }
    cols.clone_from_slice(&best.1);
}

/// Counts crossings between neighbouring columns, with a running tally of the
/// ends below each one.
fn crossings(nodes: &[Node], cols: &[Vec<usize>], at: &[usize]) -> usize {
    let mut all = 0;
    for w in cols.windows(2) {
        let mut tally = vec![0usize; w[1].len() + 1];
        let mut seen = 0;
        for &n in &w[0] {
            let mut ends: Vec<usize> = nodes[n].next.iter().map(|k| at[k.0]).collect();
            ends.sort_unstable();
            for &e in &ends {
                let (mut k, mut upto) = (e + 1, 0);
                while k > 0 {
                    upto += tally[k];
                    k &= k - 1;
                }
                all += seen - upto;
            }
            for e in ends {
                let mut k = e + 1;
                while k < tally.len() {
                    tally[k] += 1;
                    k += k.isolate_lowest_one();
                }
                seen += 1;
            }
        }
    }
    all
}

/// Finds heights that keep as many lines as possible level, working across the
/// columns and back.
fn settle(nodes: &mut [Node], cols: &[Vec<usize>]) {
    for c in cols {
        stack(nodes, c, &vec![(0, 0); c.len()]);
    }
    let bent = |nodes: &[Node]| -> i64 {
        nodes.iter().flat_map(|n| n.next.iter().map(move |&(k, l)| (n.y + n.slot(l) - nodes[k].y - nodes[k].slot(l)).abs())).map(|d| d + 6 * i64::from(d > 0)).sum()
    };
    let mut best = (i64::MAX, vec![]);
    for pass in 0..12 {
        let mut order: Vec<usize> = (0..cols.len()).collect();
        if pass % 2 == 1 {
            order.reverse();
        }
        for c in order {
            let want: Vec<(i64, i64)> = cols[c]
                .iter()
                .map(|&n| {
                    let me = &nodes[n];
                    let level = |list: &[(usize, usize)]| list.iter().map(|&(k, l)| nodes[k].y + nodes[k].slot(l) - me.slot(l)).collect::<Vec<i64>>();
                    let mut near = if pass % 2 == 0 { level(&me.last) } else { level(&me.next) };
                    // The last passes look both ways, to take out needless bends.
                    if near.is_empty() || pass > 7 {
                        near.extend(if pass % 2 == 0 { level(&me.next) } else { level(&me.last) });
                    }
                    near.sort_unstable();
                    let weight = near.len().min(4) as i64 + if me.station.is_none() { 4 } else { 0 };
                    near.get(near.len() / 2).map_or((me.y, 1), |&y| (y, weight))
                })
                .collect();
            stack(nodes, &cols[c], &want);
        }
        let now = bent(nodes);
        if now < best.0 {
            best = (now, nodes.iter().map(|n| n.y).collect());
        }
    }
    nodes.iter_mut().zip(best.1).for_each(|(n, y)| n.y = y);
}

/// Places a column as near as it can to the heights each node wants, given with
/// a weight, without changing the order. Neighbours that want the same room
/// move as one, to the middle of what they want.
fn stack(nodes: &mut [Node], col: &[usize], want: &[(i64, i64)]) {
    let mut from = Vec::with_capacity(col.len());
    let mut y = 0;
    for (k, &n) in col.iter().enumerate() {
        if k > 0 {
            y += nodes[col[k - 1]].below + nodes[n].above;
        }
        from.push(y);
    }
    // Each block has its own list of wishes, and how many nodes it holds.
    type Block = (Vec<(i64, i64)>, i64, usize);
    let mut blocks: Vec<Block> = Vec::new();
    let middle = |list: &[(i64, i64)]| {
        let half = list.iter().map(|w| w.1).sum::<i64>();
        let mut sum = 0;
        list.iter()
            .find(|w| {
                sum += w.1;
                2 * sum >= half
            })
            .map_or(0, |w| w.0)
    };
    for (k, w) in want.iter().enumerate() {
        let mut b = (vec![(w.0 - from[k], w.1)], w.0 - from[k], 1);
        while let Some(a) = blocks.last()
            && a.1 > b.1
        {
            let a = blocks.pop().unwrap_or_default();
            let mut list = a.0;
            list.extend(b.0);
            list.sort_unstable();
            let at = middle(&list);
            b = (list, at, a.2 + b.2);
        }
        blocks.push(b);
    }
    let mut k = 0;
    for (_, at, count) in blocks {
        for _ in 0..count {
            nodes[col[k]].y = at + from[k];
            k += 1;
        }
    }
}

type Turn = (f64, f64, f64, usize);

/// The turns already placed between two columns, by direction and by where the
/// slope would meet the left edge.
#[derive(Default)]
struct Turns(BTreeMap<(bool, i64), Vec<Turn>>);

impl Turns {
    /// How far to move a turn so it doesn't lie along another line's. It stays
    /// within its own half on both sides, so the level parts never meet.
    fn choose(&mut self, a: f64, b: f64, lane: usize) -> f64 {
        if a == b {
            return 0.0;
        }
        let (down, lo, hi) = (b > a, a.min(b), a.max(b));
        let sum = (a + b) / 2.0;
        let room = ((hi - lo) / 2.0 - LANE / 2.0).max(0.0);
        let spot = |by: f64| if down { sum - by } else { sum + by };
        let near = |c: f64| {
            let k = (c / LANE).floor() as i64;
            let beside = (k - 2..=k + 2).filter_map(|k| self.0.get(&(down, k))).flatten().filter(|t| t.3 != lane && t.1 < hi && t.2 > lo);
            // Touching is far worse than a little close.
            beside
                .map(|t| match (t.0 - c).abs() {
                    d if d < LANE - 0.01 => 100,
                    d if d < SLOPE - 0.2 => 1,
                    _ => 0,
                })
                .sum::<usize>()
        };
        let mut best = (near(spot(0.0)), 0.0);
        for k in 1..=24 {
            let by = (SLOPE - LANE) * k as f64;
            if best.0 == 0 || by > room {
                break;
            }
            for by in [by, -by] {
                let n = near(spot(by));
                if n < best.0 {
                    best = (n, by);
                }
            }
        }
        let c = spot(best.1);
        self.0.entry((down, (c / LANE).floor() as i64)).or_default().push((c, lo, hi, lane));
        best.1
    }
}
