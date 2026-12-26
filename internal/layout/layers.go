package layout

import (
	"math"
	"slices"

	"mermarch/internal/model"
)

// domains lists domains in the order they first appear.
func domains(leaves []*model.Node) []string {
	var out []string
	for _, n := range leaves {
		if !slices.Contains(out, domain(n)) {
			out = append(out, domain(n))
		}
	}
	return out
}

func domain(n *model.Node) string {
	if n.Domain == "" {
		return "Shared"
	}
	return n.Domain
}

type slot struct{ row, col int }

// section draws layers as bands and domains as columns. Lines run in the gaps
// between rows and columns, so they never pass behind a card.
func section(d *model.Diagram, m Measure) *Result {
	leaves := d.Root.Leaves()
	doms := domains(leaves)
	g := &engine{d: d, measure: m, box: map[*model.Node]*Box{}, cardW: MinCard}
	cells := map[[2]string][]*model.Node{}
	for _, n := range leaves {
		cells[[2]string{n.Layer, domain(n)}] = append(cells[[2]string{n.Layer, domain(n)}], n)
		extra := beside(n, d.Compact)
		g.cardW = max(g.cardW, snap(min(max(m("title", n.Label), m("mono", n.Meta), min(m("text", n.Detail), 110)), 132)+extra), snap(listWidth(d, n, m, d.Compact)))
	}
	// Two cards side by side per domain, fewer when there are many domains.
	per := 2
	if len(doms) > 4 {
		per = 1
	}
	first, cols := map[string]int{}, 0
	width := map[string]int{}
	for _, dn := range doms {
		w := 1
		for _, l := range model.Layers {
			w = max(w, min(per, len(cells[[2]string{l.ID, dn}])))
		}
		first[dn], width[dn] = cols, w
		cols += w
	}

	at := map[*model.Node]slot{}
	type band struct{ layer, from, to int }
	var bands []band
	rows := 0
	for li, l := range model.Layers {
		tall := 0
		for _, dn := range doms {
			list := cells[[2]string{l.ID, dn}]
			for i, n := range list {
				at[n] = slot{rows + i/width[dn], first[dn] + i%width[dn]}
			}
			tall = max(tall, (len(list)+width[dn]-1)/width[dn])
		}
		if tall > 0 {
			bands = append(bands, band{li, rows, rows + tall})
			rows += tall
		}
	}

	// A net is every line of one style leaving one card. Each net gets its own
	// track in a gap, so different nets never lie on top of each other.
	links := d.Links()
	type net struct {
		from *model.Node
		line model.Line
		tail string
	}
	netOf := func(e *model.Edge) net { return net{e.From, e.Line, e.Tail} }
	type track struct {
		gap int
		key net
	}
	tracks, used := map[track]int{}, map[int]int{}
	lane := func(gap int, key net) int {
		t := track{gap, key}
		if _, ok := tracks[t]; !ok {
			tracks[t] = used[gap]
			used[gap]++
		}
		return tracks[t]
	}
	// Gaps are numbered by the row above them, starting at 0 for the top.
	// Column gaps use negative numbers.
	type plan struct {
		exit, enter, side int // gaps left through and arrived from, side column
		up, flat          bool
	}
	plans := make([]plan, len(links))
	// Neighbours joined by several lines get them side by side, not stacked.
	type pair struct{ row, col int }
	flats, nth := map[pair]int{}, make([]int, len(links))
	between := func(e *model.Edge) pair { return pair{at[e.From].row, min(at[e.From].col, at[e.To].col)} }
	crossed := map[int]bool{} // column gaps that hold a straight line
	for i, e := range links {
		a, b := at[e.From], at[e.To]
		p := plan{side: -1}
		switch {
		case a.row == b.row && abs(a.col-b.col) == 1:
			p.flat = true
			nth[i] = flats[between(e)]
			flats[between(e)]++
			crossed[between(e).col+1] = true
		case a.row < b.row:
			p.exit, p.enter = a.row+1, b.row
		case a.row > b.row:
			p.exit, p.enter, p.up = a.row, b.row+1, true
		default:
			p.exit, p.enter = a.row+1, a.row+1
		}
		if !p.flat {
			lane(p.exit, netOf(e))
			if p.exit != p.enter {
				p.side = b.col
				if a.col > b.col {
					p.side = b.col + 1
				}
				lane(-1-p.side, netOf(e))
				lane(p.enter, netOf(e))
			}
		}
		plans[i] = p
	}

	// Lines that differ in style or direction touch a card at different points.
	type side struct {
		n   *model.Node
		top bool
	}
	type touch struct {
		out  bool
		line model.Line
		end  string
	}
	touches := map[side][]touch{}
	ends := func(e *model.Edge, p plan) (s, t side, u, v touch) {
		same := at[e.From].row == at[e.To].row
		return side{e.From, p.up}, side{e.To, !p.up && !same}, touch{true, e.Line, e.Tail}, touch{false, e.Line, e.Head}
	}
	for i, e := range links {
		if plans[i].flat {
			continue
		}
		a, b, u, v := ends(e, plans[i])
		for _, x := range []struct {
			s side
			t touch
		}{{a, u}, {b, v}} {
			if !slices.Contains(touches[x.s], x.t) {
				touches[x.s] = append(touches[x.s], x.t)
			}
		}
	}
	type spot struct {
		s side
		t touch
	}
	nudge := map[spot]float64{}
	offset := func(s side, t touch) float64 {
		return g.cardW*float64(slices.Index(touches[s], t)+1)/float64(len(touches[s])+1) + nudge[spot{s, t}]
	}

	// Order the tracks in each gap. Where one net comes down and another goes
	// down at the same place, the first must turn off before the second joins.
	type stub struct {
		x   float64
		col int
	}
	above, below := map[track]map[stub]bool{}, map[track]map[stub]bool{}
	type arrival struct {
		t track
		s stub
	}
	spots := map[arrival][]spot{}
	mark := func(m map[track]map[stub]bool, t track, s stub) {
		if m[t] == nil {
			m[t] = map[stub]bool{}
		}
		m[t][s] = true
	}
	for i, e := range links {
		p := plans[i]
		if p.flat {
			continue
		}
		a, b, u, v := ends(e, p)
		from, to := stub{offset(a, u), at[e.From].col}, stub{offset(b, v), at[e.To].col}
		out, in := track{p.exit, netOf(e)}, track{p.enter, netOf(e)}
		if a.top {
			mark(below, out, from)
			spots[arrival{out, from}] = append(spots[arrival{out, from}], spot{a, u})
		} else {
			mark(above, out, from)
		}
		if b.top {
			mark(below, in, to)
			spots[arrival{in, to}] = append(spots[arrival{in, to}], spot{b, v})
		} else {
			mark(above, in, to)
		}
	}
	for gap := 0; gap <= rows; gap++ {
		list := make([]track, used[gap])
		for t, i := range tracks {
			if t.gap == gap {
				list[i] = t
			}
		}
		var order []track
		for len(list) > 0 {
			pick, stuck := 0, true
			for i, t := range list {
				free := true
				for j, o := range list {
					if i != j {
						for s := range above[o] {
							free = free && !below[t][s]
						}
					}
				}
				if free {
					pick, stuck = i, false
					break
				}
			}
			if stuck {
				// Every order puts one line on another, so this one moves over.
				for j, o := range list {
					for s := range above[o] {
						if j != pick && below[list[pick]][s] {
							for _, sp := range spots[arrival{list[pick], s}] {
								nudge[sp] = 6
							}
						}
					}
				}
			}
			order = append(order, list[pick])
			list = slices.Delete(list, pick, pick+1)
		}
		for i, t := range order {
			tracks[t] = i
		}
	}

	const step = 6.0
	left := 0.0
	for _, b := range bands {
		l := model.Layers[b.layer]
		left = max(left, m("head", l.Label), m("small", l.Asks))
	}
	left = snap(left + 2*Pad)
	colX := make([]float64, cols+1)
	x := left
	for c := range cols + 1 {
		x += 24 + step*float64(max(0, used[-1-c]-2))
		if crossed[c] && used[-1-c] > 0 {
			x += 24 // keeps the crossing clear of the arrowhead
		}
		colX[c] = x
		x += g.cardW
	}
	right := colX[cols]
	heights := make([]float64, rows)
	for _, n := range leaves {
		b := &Box{Node: n, Small: d.Compact}
		g.box[n] = b
		g.fill(b, g.cardW)
		heights[at[n].row] = max(heights[at[n].row], b.Rect.H)
	}
	res := &Result{W: right, Numbered: false}
	rowY := make([]float64, rows+1)
	gapY := make([]float64, rows+1) // first track in each gap
	starts := map[int]bool{}
	for _, b := range bands {
		starts[b.from] = true
	}
	y := 34.0
	for r := range rows + 1 {
		need := step * float64(max(0, used[r]-1))
		gapY[r] = y + 14
		if starts[r] || r == rows {
			gapY[r] += 6
			y += 6
		}
		y += 28 + need
		rowY[r] = y
		if r < rows {
			y += heights[r]
		}
	}
	for i, b := range bands {
		top, bottom := rowY[b.from]-14, 0.0
		if i == 0 {
			top = 34
		} else {
			top = rowY[b.from-1] + heights[b.from-1] + 4
		}
		if i+1 < len(bands) {
			bottom = rowY[b.to-1] + heights[b.to-1] + 2
		} else {
			bottom = rowY[rows]
		}
		l := model.Layers[b.layer]
		res.Bands = append(res.Bands, Band{Rect: Rect{0, top, right, bottom - top}, Layer: l.ID, Label: l.Label, Note: l.Asks, LabelX: Pad, TopY: rowY[b.from]})
	}
	for i, dn := range doms {
		res.Titles = append(res.Titles, Title{X: colX[first[dn]], Y: 22, Text: dn, Index: i})
	}
	for _, n := range leaves {
		b, s := g.box[n], at[n]
		b.Rect.X, b.Rect.Y, b.Rect.H = colX[s.col], rowY[s.row], heights[s.row]
		res.Boxes = append(res.Boxes, b)
	}
	for i, e := range links {
		a, b, p := g.box[e.From].Rect, g.box[e.To].Rect, plans[i]
		rt := &Route{Edge: plain(e)}
		if p.flat {
			fy := a.Y + a.H/2 + 12*(float64(nth[i])-float64(flats[between(e)]-1)/2)
			if a.X < b.X {
				rt.Points = []Point{{a.X + a.W, fy}, {b.X, fy}}
			} else {
				rt.Points = []Point{{a.X, fy}, {b.X + b.W, fy}}
			}
			res.Routes = append(res.Routes, rt)
			continue
		}
		ay, by := a.Y+a.H, b.Y
		if p.up {
			ay, by = a.Y, b.Y+b.H
		} else if at[e.From].row == at[e.To].row {
			by = b.Y + b.H
		}
		sa, sb, u, v := ends(e, p)
		ax, bx := a.X+offset(sa, u), b.X+offset(sb, v)
		y1 := gapY[p.exit] + step*float64(lane(p.exit, netOf(e)))
		pts := []Point{{ax, ay}, {ax, y1}}
		if p.side >= 0 {
			gx := colX[p.side] - 12
			if crossed[p.side] {
				gx -= 12
			}
			gx -= step * float64(lane(-1-p.side, netOf(e)))
			y2 := gapY[p.enter] + step*float64(lane(p.enter, netOf(e)))
			pts = append(pts, Point{gx, y1}, Point{gx, y2}, Point{bx, y2})
		} else {
			pts = append(pts, Point{bx, y1})
		}
		rt.Points = simplify(append(pts, Point{bx, by}))
		res.Routes = append(res.Routes, rt)
	}
	res.H = rowY[rows] + 4
	return res
}

// territory draws each domain as a landmass of hexagons. A layer keeps the same
// latitude everywhere, so north to south always reads from need to platform.
func territory(d *model.Diagram, m Measure) *Result {
	const r = 58.0
	leaves := d.Root.Leaves()
	doms := domains(leaves)
	cells := map[[2]string][]*model.Node{}
	total := map[string]int{}
	for _, n := range leaves {
		k := [2]string{n.Layer, domain(n)}
		cells[k] = append(cells[k], n)
		total[domain(n)]++
	}
	width := map[string]int{}
	for _, dn := range doms {
		widest := 1
		for _, l := range model.Layers {
			widest = max(widest, len(cells[[2]string{l.ID, dn}]))
		}
		width[dn] = min(widest, max(2, int(math.Ceil(math.Sqrt(float64(total[dn]))))))
	}
	res := &Result{}
	hexW := r * math.Sqrt(3)
	left := 0.0
	for _, l := range model.Layers {
		left = max(left, m("head", l.Label), m("small", l.Asks))
	}
	left += 2*Pad + 12
	where := map[*model.Node]Point{}
	row := 0
	const top = 44.0
	for _, l := range model.Layers {
		tall := 0
		for _, dn := range doms {
			tall = max(tall, (len(cells[[2]string{l.ID, dn}])+width[dn]-1)/width[dn])
		}
		if tall == 0 {
			continue
		}
		col := 0
		for i, dn := range doms {
			list := cells[[2]string{l.ID, dn}]
			w := width[dn]
			for k, n := range list {
				rr := row + k/w
				inRow := min(w, len(list)-k/w*w)
				cx := left + hexW*(float64(col+(w-inRow)/2+k%w)+.5+.5*float64(rr%2))
				cy := top + r + 1.5*r*float64(rr)
				where[n] = Point{cx, cy}
				b := &Box{Node: n, Hex: r, Region: i, Rect: Rect{cx - hexW/2, cy - r, hexW, 2 * r}}
				b.Title = wrap(m, "small", n.Label, hexW-16, 2)
				res.Boxes = append(res.Boxes, b)
				res.W = max(res.W, cx+hexW/2+16)
			}
			col += w + 1
		}
		cy := top + r + 1.5*r*float64(row)
		res.Bands = append(res.Bands, Band{Rect: Rect{0, cy - .75*r, 0, 1.5 * r * float64(tall)}, Layer: l.ID, Label: l.Label, Note: l.Asks, LabelX: Pad, TopY: cy - 14})
		row += tall
	}
	res.H = top + r*(1.5*float64(row-1)+2) + 16
	for i := range res.Bands {
		res.Bands[i].Rect.W = res.W
	}
	for i, dn := range doms {
		reg := Region{Name: dn, Index: i}
		seen := map[[4]int][][2]Point{}
		var keys [][4]int
		x0, x1 := math.Inf(1), math.Inf(-1)
		for _, b := range res.Boxes {
			if b.Region != i {
				continue
			}
			x0, x1 = min(x0, b.Rect.X), max(x1, b.Rect.X+b.Rect.W)
			c := Hexagon(where[b.Node], r)
			for k := range 6 {
				p, q := c[k], c[(k+1)%6]
				u, v := [2]int{int(math.Round(p.X)), int(math.Round(p.Y))}, [2]int{int(math.Round(q.X)), int(math.Round(q.Y))}
				if u[0] > v[0] || (u[0] == v[0] && u[1] > v[1]) {
					u, v = v, u
				}
				key := [4]int{u[0], u[1], v[0], v[1]}
				if seen[key] == nil {
					keys = append(keys, key)
				}
				seen[key] = append(seen[key], [2]Point{p, q})
			}
		}
		for _, k := range keys {
			if len(seen[k]) == 1 {
				reg.Coast = append(reg.Coast, seen[k][0])
			}
		}
		res.Regions = append(res.Regions, reg)
		res.Titles = append(res.Titles, Title{X: (x0+x1)/2 - m("head", dn)/2, Y: 26, Text: dn, Index: i})
	}
	for _, e := range d.Links() {
		a, b := where[e.From], where[e.To]
		a.Y += 14
		b.Y += 14
		l := math.Hypot(b.X-a.X, b.Y-a.Y)
		// Bow the line until it clears every town it doesn't visit.
		var pts []Point
		best := math.MaxInt
		for _, bow := range []float64{0, .16, -.16, .28, -.28, .4, -.4} {
			h := Point{(a.X+b.X)/2 - (b.Y-a.Y)*bow, (a.Y+b.Y)/2 + (b.X-a.X)*bow}
			hits := 0
			for n, t := range where {
				if n == e.From || n == e.To {
					continue
				}
				for k := 1; k < 40; k++ {
					q := along(a, h, b, float64(k)/40)
					if math.Hypot(q.X-t.X, q.Y-t.Y-14) < 14 {
						hits++
						break
					}
				}
			}
			if hits < best {
				best, pts = hits, []Point{a, h, b}
			}
		}
		u, v := along(pts[0], pts[1], pts[2], min(.4, 8/l)), along(pts[0], pts[1], pts[2], 1-min(.4, 8/l))
		res.Routes = append(res.Routes, &Route{Edge: plain(e),
			Points: []Point{u, pts[1], v}, Plain: true, Curved: true})
	}
	if len(doms) == 1 && doms[0] == "Shared" {
		res.Warnings = append(res.Warnings, "the map has one region, set `domain` on elements to split it")
	}
	return res
}

// Hexagon returns the corners of a cell with its point at the top.
func Hexagon(c Point, r float64) [6]Point {
	var out [6]Point
	for k := range out {
		a := math.Pi / 180 * (60*float64(k) - 90)
		out[k] = Point{c.X + r*math.Cos(a), c.Y + r*math.Sin(a)}
	}
	return out
}

// along finds the point at t on a quadratic curve.
func along(a, h, b Point, t float64) Point {
	u := 1 - t
	return Point{u*u*a.X + 2*u*t*h.X + t*t*b.X, u*u*a.Y + 2*u*t*h.Y + t*t*b.Y}
}

// plain copies a relation without its label, which these views leave out.
func plain(e *model.Edge) *model.Edge {
	c := *e
	c.Label = ""
	return &c
}
