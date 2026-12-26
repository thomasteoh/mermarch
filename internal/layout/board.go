package layout

import (
	"cmp"
	"math"
	"slices"

	"mermarch/internal/model"
)

const (
	boardStep = 6.0  // between lines that run side by side
	portStep  = 8.0  // between lines touching one side of a card
	SmallPad  = 8.0  // inside a compact card
	SmallIcon = 20.0 // icon on a compact card
	SmallGap  = 7.0
)

// strand is one line, or several that share a trunk, inside a gutter or
// channel. Before and after hold where it leaves towards either side.
type strand struct {
	lo, hi        float64
	before, after []float64
	level         int
}

func (s *strand) reach(v float64) { s.lo, s.hi = min(s.lo, v), max(s.hi, v) }

// arrange orders strands to cross as little as possible, then lets strands
// that never meet share a level. It returns the number of levels.
func arrange(list []*strand) int {
	k := len(list)
	cost := make([][]int, k)
	within := func(vs []float64, s *strand) (c int) {
		for _, v := range vs {
			if v > s.lo+.1 && v < s.hi-.1 {
				c++
			}
		}
		return c
	}
	for i := range k {
		cost[i] = make([]int, k)
		for j := range k {
			if i != j {
				cost[i][j] = within(list[i].after, list[j]) + within(list[j].before, list[i])
			}
		}
	}
	order := make([]int, k)
	for i := range order {
		order[i] = i
	}
	for pass, moved := 0, true; moved && pass < 20; pass++ {
		moved = false
		for x := range k {
			at := slices.Index(order, x)
			rest := slices.Delete(slices.Clone(order), at, at+1)
			sum := 0
			for _, o := range rest {
				sum += cost[x][o]
			}
			best, where, here := math.MaxInt, at, 0
			for p := 0; p <= len(rest); p++ {
				if p == at {
					here = sum
				}
				if sum < best {
					best, where = sum, p
				}
				if p < len(rest) {
					sum += cost[rest[p]][x] - cost[x][rest[p]]
				}
			}
			if best < here {
				order, moved = slices.Insert(rest, where, x), true
			}
		}
	}
	levels := 0
	for i, x := range order {
		s := list[x]
		s.level = 0
		for _, y := range order[:i] {
			if o := list[y]; o.lo < s.hi+10 && s.lo < o.hi+10 {
				s.level = max(s.level, o.level+1)
			}
		}
		levels = max(levels, s.level+1)
	}
	return levels
}

// board places elements in the columns and bands the author named. Lines leave
// a card sideways, run up or down the gutter between two columns, and cross
// other columns in the channels between rows or through empty cells.
func board(d *model.Diagram, m Measure) *Result {
	leaves := d.Root.Leaves()
	cols := max(1, len(d.Columns))
	bands := max(1, len(d.Bands))
	g := &engine{d: d, measure: m, box: map[*model.Node]*Box{}}

	// Elements with a column are spread evenly down it. The rest of a band
	// fills the columns from the left, in the order declared.
	at := map[*model.Node]slot{}
	first, headed := make([]int, bands+1), -1
	rows := 0
	for b := range bands {
		first[b] = rows
		var free []*model.Node
		lists := make([][]*model.Node, cols)
		tall := 0
		for _, n := range leaves {
			if n.Band != b {
				continue
			}
			if n.Column < 0 {
				free = append(free, n)
				continue
			}
			lists[n.Column] = append(lists[n.Column], n)
			tall = max(tall, len(lists[n.Column]))
		}
		for c, l := range lists {
			for i, n := range l {
				at[n] = slot{rows + int((float64(i)+.5)*float64(tall)/float64(len(l))), c}
			}
		}
		if tall > 0 && headed < 0 {
			headed = b
		}
		rows += tall
		for i, n := range free {
			at[n] = slot{rows + i/cols, i % cols}
		}
		rows += (len(free) + cols - 1) / cols
	}
	first[bands] = rows
	bandOf := make([]int, rows)
	for b := range bands {
		for r := first[b]; r < first[b+1]; r++ {
			bandOf[r] = b
		}
	}
	cell := map[slot]*model.Node{}
	for n, s := range at {
		cell[s] = n
	}
	empty := func(row, a, b int) bool { // strictly between two columns
		for c := min(a, b) + 1; c < max(a, b); c++ {
			if cell[slot{row, c}] != nil {
				return false
			}
		}
		return true
	}

	links := d.Links()
	type net struct {
		from *model.Node
		line model.Line
		tail string
	}
	netOf := func(e *model.Edge) net { return net{e.From, e.Line, e.Tail} }
	targets := map[net]map[*model.Node]bool{}
	for _, e := range links {
		if targets[netOf(e)] == nil {
			targets[netOf(e)] = map[*model.Node]bool{}
		}
		targets[netOf(e)][e.To] = true
	}

	// How each line travels. Gutter g is left of column g.
	const (
		direct  = iota // one gutter
		ahead          // along the source's own row, then one gutter
		late           // one gutter, then along the target's row
		channel        // gutter, channel, gutter
		upright        // straight between neighbours in a column
	)
	type plan struct {
		how, g1, g2, gap int
		right1, right2   bool // which side of the card
	}
	plans := make([]plan, len(links))
	busy, taken := map[int]int{}, map[[2]any]bool{}
	for i, e := range links {
		a, b := at[e.From], at[e.To]
		p := plan{}
		if a.col == b.col {
			clear := bandOf[a.row] == bandOf[b.row]
			for r := min(a.row, b.row) + 1; r < max(a.row, b.row); r++ {
				clear = clear && cell[slot{r, a.col}] == nil
			}
			if clear {
				plans[i] = plan{how: upright}
				continue
			}
			p.right1 = a.col < cols-1 || cols == 1
			p.right2 = p.right1
			p.g1 = a.col
			if p.right1 {
				p.g1++
			}
			p.g2 = p.g1
			plans[i] = p
			continue
		}
		if a.col < b.col {
			p.right1, p.g1, p.g2 = true, a.col+1, b.col
		} else {
			p.right2, p.g1, p.g2 = true, a.col, b.col+1
		}
		switch {
		case p.g1 == p.g2:
		case empty(b.row, a.col, b.col) && cell[slot{b.row, a.col}] != e.From:
			p.how = late
		case empty(a.row, a.col, b.col):
			p.how = ahead
		default:
			p.how = channel
			lo, hi := min(a.row, b.row)+1, max(a.row, b.row)
			if a.row == b.row {
				lo, hi = a.row, a.row+1
			}
			best := math.Inf(1)
			for gap := lo; gap <= hi; gap++ {
				c := float64(busy[gap]) + .1*math.Abs(float64(gap)-float64(a.row+b.row+1)/2)
				if taken[[2]any{gap, netOf(e)}] {
					c = -1
				}
				if c < best {
					best, p.gap = c, gap
				}
			}
			if !taken[[2]any{p.gap, netOf(e)}] {
				taken[[2]any{p.gap, netOf(e)}] = true
				busy[p.gap]++
			}
		}
		plans[i] = p
	}

	// Ports. Lines join before a card only when each of them goes nowhere
	// else, so a shared arrowhead never suggests a connection that isn't there.
	type port struct {
		n     *model.Node
		right bool
		out   bool
		key   net
		end   string
	}
	type portInfo struct {
		pull    float64 // average row of the far ends
		k       float64
		gutters map[int]bool
		mates   []port
		y       float64
		seq     int
	}
	ports := map[port]*portInfo{}
	var portList []port
	ends := make([][2]port, len(links))
	touch := func(p port, far int) *portInfo {
		q := ports[p]
		if q == nil {
			q = &portInfo{gutters: map[int]bool{}, seq: len(portList)}
			ports[p] = q
			portList = append(portList, p)
		}
		q.pull += float64(far)
		q.k++
		return q
	}
	for i, e := range links {
		p := plans[i]
		if p.how == upright {
			continue
		}
		in := port{n: e.To, right: p.right2, key: net{line: e.Line}, end: e.Head}
		if len(targets[netOf(e)]) > 1 || e.Tail != "none" {
			in.key = netOf(e)
		}
		out := port{n: e.From, right: p.right1, out: true, key: netOf(e)}
		ends[i] = [2]port{out, in}
		a, b := touch(out, at[e.To].row), touch(in, at[e.From].row)
		a.gutters[p.g1], b.gutters[p.g2] = true, true
		a.mates, b.mates = append(a.mates, in), append(b.mates, out)
		for g := min(p.g1, p.g2); g <= max(p.g1, p.g2); g++ {
			if p.how == ahead {
				a.gutters[g] = true
			}
			if p.how == late {
				b.gutters[g] = true
			}
		}
	}

	// Widths come first, so text wraps and rows get their heights.
	crowd := map[[2]int]int{} // ports by gutter and row
	for _, p := range portList {
		for g := range ports[p].gutters {
			crowd[[2]int{g, at[p.n].row}]++
		}
	}
	natural, narrow := 112.0, 112.0
	for _, n := range leaves {
		extra := beside(n, true)
		for _, w := range model.Words(n.Label) { // whole words where possible
			narrow = max(narrow, math.Ceil(min(m("title", w), 120)+extra))
		}
		natural = max(natural, min(max(m("title", n.Label), m("mono", n.Meta), min(m("text", n.Detail), 120)), 150)+extra, listWidth(d, n, m, true))
	}
	taller := make([]float64, rows) // where ports didn't fit at first
	sized := func(cardW float64) []float64 {
		heights := make([]float64, rows)
		for _, n := range leaves {
			b := &Box{Node: n, Small: true}
			g.box[n] = b
			g.fill(b, cardW)
			heights[at[n].row] = max(heights[at[n].row], b.Rect.H)
		}
		for r := range rows {
			for gt := range cols + 1 {
				if c := crowd[[2]int{gt, r}]; c > 1 {
					heights[r] = max(heights[r], portStep*float64(c-1)+20)
				}
			}
			heights[r] += taller[r]
		}
		return heights
	}

	var res *Result
	roomL, roomR := make([]float64, cols+1), make([]float64, cols+1) // for numbers beside a card
	var draw func(cardW float64) *Result
	draw = func(cardW float64) *Result {
		heights := sized(cardW)
		// Ports, as offsets from the top of the row.
		type claim struct {
			y     float64
			owner port
		}
		claims := map[[2]int][]claim{}
		order := slices.Clone(portList)
		lean := func(p port) float64 { q := ports[p]; return q.pull/q.k - float64(at[p.n].row) }
		slices.SortStableFunc(order, func(a, b port) int {
			if a.out != b.out {
				if a.out {
					return -1
				}
				return 1
			}
			return cmp.Compare(lean(a), lean(b))
		})
		side := map[port][]port{}
		for _, p := range order {
			k := port{n: p.n, right: p.right}
			side[k] = append(side[k], p)
		}
		for _, l := range side {
			slices.SortStableFunc(l, func(a, b port) int {
				return cmp.Or(cmp.Compare(lean(a), lean(b)), cmp.Compare(ports[a].seq, ports[b].seq))
			})
		}
		placed := map[port]bool{}
		for _, p := range order {
			q, row := ports[p], at[p.n].row
			l := side[port{n: p.n, right: p.right}]
			H := heights[row]
			want := H * float64(slices.Index(l, p)+1) / float64(len(l)+1)
			fits := func(y float64) bool {
				if y < 9 || y > H-9 {
					return false
				}
				for g := range q.gutters {
					for _, c := range claims[[2]int{g, row}] {
						if math.Abs(c.y-y) < portStep-.01 && !(c.y == y && c.owner.out != p.out && slices.Contains(q.mates, c.owner)) {
							return false
						}
					}
				}
				return true
			}
			y, ok := want, false
			for _, t := range q.mates {
				if placed[t] && at[t.n].row == row && !ok && fits(ports[t].y) {
					y, ok = ports[t].y, true
				}
			}
			for s := 0.0; !ok && s < H; s++ {
				for _, v := range []float64{want + s, want - s} {
					if !ok && fits(v) {
						y, ok = v, true
					}
				}
			}
			if !ok {
				taller[row] += 2 * portStep
				return draw(cardW)
			}
			q.y, placed[p] = y, true
			for g := range q.gutters {
				claims[[2]int{g, row}] = append(claims[[2]int{g, row}], claim{y, p})
			}
		}

		// Channels, measured in gutters until the gutters have widths.
		type chanKey struct {
			gap int
			n   net
		}
		type gutKey struct {
			g   int
			n   net
			gap int // -1 where it starts from the card, or the channel it left
			row int
		}
		chans, chanList := map[chanKey]*strand{}, make([][]*strand, rows+1)
		for i, e := range links {
			p := plans[i]
			if p.how != channel {
				continue
			}
			k := chanKey{p.gap, netOf(e)}
			s := chans[k]
			if s == nil {
				s = &strand{lo: math.Inf(1), hi: math.Inf(-1)}
				chans[k] = s
				chanList[p.gap] = append(chanList[p.gap], s)
			}
			for _, x := range []struct{ g, row int }{{p.g1, at[e.From].row}, {p.g2, at[e.To].row}} {
				s.reach(float64(x.g))
				if x.row < p.gap {
					s.before = append(s.before, float64(x.g))
				} else {
					s.after = append(s.after, float64(x.g))
				}
			}
		}
		rowY, gapY := make([]float64, rows), make([]float64, rows+1)
		type head struct{ y float64 }
		heads := make([]head, bands)
		bottoms := make([]float64, bands)
		const bandTitle, columnTitle = 28.0, 20.0
		y := 0.0
		for gap := 0; gap <= rows; gap++ {
			for _, s := range chanList[gap] {
				s.lo, s.hi = s.lo-.4, s.hi+.4
			}
			room := boardStep * float64(max(0, arrange(chanList[gap])-1))
			if gap > 0 {
				gapY[gap] = y + 9
				y += 18 + room
			}
			if gap == rows {
				bottoms[bandOf[rows-1]] = y
				break
			}
			if b := bandOf[gap]; first[b] == gap {
				if gap > 0 {
					bottoms[bandOf[gap-1]] = y
					y += 8
				}
				heads[b].y = y
				if len(d.Bands) > 0 {
					y += bandTitle
				}
				if b == headed && len(d.Columns) > 0 {
					y += columnTitle
				}
				if len(d.Bands) == 0 && len(d.Columns) == 0 {
					y += 10
				}
			}
			if gap == 0 {
				gapY[0] = y + 4
				if len(chanList[0]) > 0 {
					y += 14 + room
				}
			}
			rowY[gap] = y
			y += heights[gap]
		}

		// Gutters.
		guts, gutList := map[gutKey]*strand{}, make([][]*strand, cols+1)
		gut := func(k gutKey) *strand {
			s := guts[k]
			if s == nil {
				s = &strand{lo: math.Inf(1), hi: math.Inf(-1)}
				guts[k] = s
				gutList[k.g] = append(gutList[k.g], s)
			}
			return s
		}
		py := func(p port) float64 { return rowY[at[p.n].row] + ports[p].y }
		join := func(s *strand, y float64, left bool) {
			s.reach(y)
			if left {
				s.before = append(s.before, y)
			} else {
				s.after = append(s.after, y)
			}
		}
		keys := func(i int) (k1, k2 gutKey) {
			p, k := plans[i], netOf(links[i])
			row := at[links[i].From].row
			switch p.how {
			case ahead:
				return gutKey{}, gutKey{p.g2, k, -1, row}
			case channel:
				return gutKey{p.g1, k, -1, row}, gutKey{p.g2, k, p.gap, row}
			}
			return gutKey{p.g1, k, -1, row}, gutKey{}
		}
		lane := func(i int) float64 {
			s := chans[chanKey{plans[i].gap, netOf(links[i])}]
			return gapY[plans[i].gap] + boardStep*float64(s.level)
		}
		for i := range links {
			p := plans[i]
			if p.how == upright {
				continue
			}
			k1, k2 := keys(i)
			y1, y2 := py(ends[i][0]), py(ends[i][1])
			toRight := p.g1 <= p.g2
			switch p.how {
			case direct:
				if y1 != y2 || p.right1 == p.right2 {
					s := gut(k1)
					join(s, y1, p.right1)
					join(s, y2, p.right2)
				}
			case ahead:
				s := gut(k2)
				join(s, y1, toRight)
				join(s, y2, p.right2)
			case late:
				s := gut(k1)
				join(s, y1, p.right1)
				join(s, y2, !toRight)
			case channel:
				s, t := gut(k1), gut(k2)
				join(s, y1, p.right1)
				join(s, lane(i), !toRight)
				join(t, lane(i), toRight)
				join(t, y2, p.right2)
			}
		}
		x := 10.0
		gutX, colX := make([]float64, cols+1), make([]float64, cols)
		for c := range cols + 1 {
			levels := arrange(gutList[c])
			x += roomL[c]
			gutX[c] = x + 17
			switch {
			case levels > 0:
				x += 34 + boardStep*float64(levels-1)
			case c > 0 && c < cols:
				x += 28
			}
			x += roomR[c]
			if c < cols {
				colX[c] = x
				x += cardW
			}
		}
		res := &Result{W: x + 10, H: y}

		for b := range bands {
			if first[b] == first[b+1] {
				continue
			}
			label := ""
			if len(d.Bands) > 0 {
				label = d.Bands[b]
			}
			res.Bands = append(res.Bands, Band{Rect: Rect{0, heads[b].y, res.W, bottoms[b] - heads[b].y}, Label: label, LabelX: 12, TopY: heads[b].y + 5, Panel: true})
			if b == headed {
				ty := heads[b].y + 14
				if label != "" {
					ty += bandTitle - 2
				}
				for c, t := range d.Columns {
					res.Titles = append(res.Titles, Title{X: colX[c], Y: ty, Text: t, Index: c, W: cardW})
				}
			}
		}
		for _, n := range leaves {
			b, s := g.box[n], at[n]
			b.Rect = Rect{colX[s.col], rowY[s.row], cardW, heights[s.row]}
			res.Boxes = append(res.Boxes, b)
		}

		type pair struct{ a, b *model.Node }
		pairOf := func(e *model.Edge) pair {
			if at[e.From].row < at[e.To].row {
				return pair{e.From, e.To}
			}
			return pair{e.To, e.From}
		}
		between, nth := map[pair]int{}, map[pair]int{}
		for i, e := range links {
			if plans[i].how == upright {
				between[pairOf(e)]++
			}
		}
		for i, e := range links {
			p := plans[i]
			c := *e
			rt := &Route{Edge: &c}
			res.Routes = append(res.Routes, rt)
			a, b := g.box[e.From].Rect, g.box[e.To].Rect
			if p.how == upright {
				k := pairOf(e)
				nth[k]++
				px := a.X + a.W/2 + 22*(float64(nth[k])-float64(between[k]+1)/2)
				if a.Y < b.Y {
					rt.Points = []Point{{px, a.Y + a.H}, {px, b.Y}}
				} else {
					rt.Points = []Point{{px, a.Y}, {px, b.Y + b.H}}
				}
				continue
			}
			x1, x2 := a.X, b.X
			if p.right1 {
				x1 += a.W
			}
			if p.right2 {
				x2 += b.W
			}
			y1, y2 := py(ends[i][0]), py(ends[i][1])
			k1, k2 := keys(i)
			tx := func(k gutKey) float64 { return gutX[k.g] + boardStep*float64(guts[k].level) }
			pts := []Point{{x1, y1}}
			switch p.how {
			case direct, late:
				if guts[k1] != nil && (y1 != y2 || p.right1 == p.right2) {
					pts = append(pts, Point{tx(k1), y1}, Point{tx(k1), y2})
				}
			case ahead:
				pts = append(pts, Point{tx(k2), y1}, Point{tx(k2), y2})
			case channel:
				pts = append(pts, Point{tx(k1), y1}, Point{tx(k1), lane(i)}, Point{tx(k2), lane(i)}, Point{tx(k2), y2})
			}
			rt.Points = simplify(append(pts, Point{x2, y2}))
		}
		return res
	}
	// Widen the cards as far as the page allows at a readable size.
	widest := PageW * 14 / 8.2
	if d.Screen {
		widest = math.Inf(1)
	}
	fitted := func() *Result {
		r := draw(narrow)
		if spare := (widest - r.W) / float64(cols); spare > 4 && natural > narrow {
			r = draw(min(math.Ceil(natural), narrow+math.Floor(min(spare, 200))))
		}
		return r
	}
	res = fitted()
	// A number that has no stretch of line to itself gets room beside the card.
	more := false
	for _, i := range number(d, res, m) {
		p := plans[i]
		if p.how == upright {
			continue
		}
		more = true
		if p.right2 {
			roomL[p.g2] = 20
		} else {
			roomR[p.g2] = 20
		}
	}
	if more {
		res = fitted()
		number(d, res, m)
	}
	return res
}

// number marks labelled lines. Lines with the same words share a number, so
// the key stays short. It returns the lines whose number found no good place.
func number(d *model.Diagram, res *Result, m Measure) []int {
	var tight []int
	nums, next := map[string]int{}, 0
	var done []Rect
	for ri, rt := range res.Routes {
		if rt.Edge.Label == "" {
			continue
		}
		w, h := 2*BadgeR, 2*BadgeR
		if d.Labels == "inline" {
			w, h = m("small", rt.Edge.Label)+8, 16
		} else {
			if nums[rt.Edge.Label] == 0 {
				next++
				nums[rt.Edge.Label] = next
			}
			rt.Number = nums[rt.Edge.Label]
			res.Numbered = true
		}
		best, spot := math.Inf(1), Rect{}
		for k := 1; k < len(rt.Points); k++ {
			a, b := rt.Points[k-1], rt.Points[k]
			l := math.Abs(a.X-b.X) + math.Abs(a.Y-b.Y)
			for s := 10.0; s <= l-10; s += 5 {
				x, y := a.X+(b.X-a.X)*s/l, a.Y+(b.Y-a.Y)*s/l
				q := Rect{x - w/2, y - h/2, w, h}
				c := .02 * math.Abs(s-l/2)
				if k == len(rt.Points)-1 && l-s < 22 {
					c += 25 // leaves the arrowhead showing
				}
				for _, o := range done {
					if meets(q, o, 2) {
						c += 30
					}
				}
				for _, o := range res.Boxes {
					if meets(q, o.Rect, 1) {
						c += 40
					}
				}
				for _, o := range res.Routes {
					if o == rt {
						continue
					}
					for j := 1; j < len(o.Points); j++ {
						u, v := o.Points[j-1], o.Points[j]
						if meets(q, Rect{min(u.X, v.X), min(u.Y, v.Y), math.Abs(u.X - v.X), math.Abs(u.Y - v.Y)}, 0) {
							c += 6
							// On a shared stretch the number would be anybody's.
							if (u.X == v.X && u.X == x && min(u.Y, v.Y) <= y && y <= max(u.Y, v.Y)) || (u.Y == v.Y && u.Y == y && min(u.X, v.X) <= x && x <= max(u.X, v.X)) {
								if o.Edge.Label != rt.Edge.Label {
									c += 60
								}
							}
						}
					}
				}
				if c < best {
					best, spot = c, q
				}
			}
		}
		if !math.IsInf(best, 1) {
			rt.Label = &spot
			done = append(done, spot)
		}
		if best >= 25 {
			tight = append(tight, ri)
		}
	}
	return tight
}

func meets(a, b Rect, by float64) bool {
	return a.X < b.X+b.W+by && b.X < a.X+a.W+by && a.Y < b.Y+b.H+by && b.Y < a.Y+a.H+by
}
