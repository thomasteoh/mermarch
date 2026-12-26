package render

import (
	"cmp"
	"fmt"
	"math"
	"regexp"
	"slices"
	"strings"

	"mermarch/internal/layout"
	"mermarch/internal/model"
)

const hopR = 5.0

// span is a stretch of a horizontal run that lifts over other lines.
type span struct {
	from, to float64
	over     []string // line styles underneath
}

// crossings finds where lines cross. The horizontal line hops over the vertical
// one, everywhere, so a hop always means "these aren't connected".
func crossings(r *layout.Result) []map[int][]span {
	out := make([]map[int][]span, len(r.Routes))
	for i, a := range r.Routes {
		out[i] = map[int][]span{}
		if a.Curved {
			continue
		}
		for k := 1; k < len(a.Points); k++ {
			p, q := a.Points[k-1], a.Points[k]
			if math.Abs(p.Y-q.Y) > .5 {
				continue
			}
			lo, hi := min(p.X, q.X)+hopR, max(p.X, q.X)-hopR
			type cross struct {
				x    float64
				line string
			}
			var xs []cross
			for j, b := range r.Routes {
				if i == j || b.Curved {
					continue
				}
				for m := 1; m < len(b.Points); m++ {
					u, v := b.Points[m-1], b.Points[m]
					if math.Abs(u.X-v.X) > .5 || u.X <= lo || u.X >= hi {
						continue
					}
					if min(u.Y, v.Y) < p.Y-2 && max(u.Y, v.Y) > p.Y+2 {
						xs = append(xs, cross{u.X, string(b.Edge.Line)})
					}
				}
			}
			slices.SortStableFunc(xs, func(a, b cross) int { return cmp.Compare(a.x, b.x) })
			// Lines packed close together share one longer bridge.
			for _, x := range xs {
				if s := out[i][k]; len(s) > 0 && x.x-s[len(s)-1].to < 2*hopR+2 {
					s[len(s)-1].to = x.x
					s[len(s)-1].over = append(s[len(s)-1].over, x.line)
				} else {
					out[i][k] = append(s, span{x.x, x.x, []string{x.line}})
				}
			}
		}
	}
	return out
}

var bridge = regexp.MustCompile(`\{[^:}]*:([^}]*)\}`)

func (c *canvas) route(r *layout.Route, hops map[int][]span) {
	p := r.Points
	if len(p) < 2 {
		return
	}
	wide := c.width(r.Edge)
	p = trim(p, wide, r.Edge, r.Plain)
	var d strings.Builder
	fmt.Fprintf(&d, "M%s %s", n(p[0].X), n(p[0].Y))
	if r.Curved {
		fmt.Fprintf(&d, "Q%s %s %s %s", n(p[1].X), n(p[1].Y), n(p[2].X), n(p[2].Y))
	} else {
		for i := 1; i < len(p); i++ {
			a, b := p[i-1], p[i]
			bridges := slices.Clone(hops[i])
			dir, sweep := 1.0, 1
			if b.X < a.X {
				dir, sweep = -1, 0
				slices.Reverse(bridges)
			}
			for _, s := range bridges {
				// No room for a hop beside a wide arrowhead.
				if (i == 1 || i == len(p)-1) && (s.from-hopR < min(a.X, b.X) || s.to+hopR > max(a.X, b.X)) {
					continue
				}
				x, y := s.from, s.to
				if dir < 0 {
					x, y = y, x
				}
				if c.o.Bare {
					slices.Sort(s.over)
					fmt.Fprintf(&d, "{%s:", strings.Join(slices.Compact(s.over), ","))
				}
				fmt.Fprintf(&d, "L%s %sA5 5 0 0 %d %s %sL%s %sA5 5 0 0 %d %s %s", n(x-dir*hopR), n(a.Y), sweep, n(x), n(a.Y-hopR),
					n(y), n(a.Y-hopR), sweep, n(y+dir*hopR), n(a.Y))
				if c.o.Bare {
					d.WriteString("}")
				}
			}
			if i == len(p)-1 {
				fmt.Fprintf(&d, "L%s %s", n(b.X), n(b.Y))
				break
			}
			e := p[i+1]
			la, le := math.Hypot(b.X-a.X, b.Y-a.Y), math.Hypot(e.X-b.X, e.Y-b.Y)
			q := min(6, la/2, le/2)
			if q == 0 {
				continue
			}
			// A hop close to the corner leaves less room to turn.
			for _, s := range hops[i] {
				q = min(q, max(0, min(math.Abs(b.X-s.from), math.Abs(b.X-s.to))-hopR))
			}
			for _, s := range hops[i+1] {
				q = min(q, max(0, min(math.Abs(b.X-s.from), math.Abs(b.X-s.to))-hopR))
			}
			fmt.Fprintf(&d, "L%s %sQ%s %s %s %s", n(b.X-(b.X-a.X)/la*q), n(b.Y-(b.Y-a.Y)/la*q), n(b.X), n(b.Y), n(b.X+(e.X-b.X)/le*q), n(b.Y+(e.Y-b.Y)/le*q))
		}
	}
	marks := ""
	if !r.Plain {
		if id := markerID(c.o.Prefix, r.Edge.Line, r.Edge.Head, wide); id != "" {
			marks += ` marker-end="url(#` + id + `)"`
		}
		if id := markerID(c.o.Prefix, r.Edge.Line, r.Edge.Tail, wide); id != "" {
			marks += ` marker-start="url(#` + id + `)"`
		}
	}
	path, tagged := d.String(), ""
	way, tip := "", ""
	if r.Edge.Head == "none" && r.Edge.Tail == "none" {
		way = ` data-way="none"`
	} else if r.Edge.Both {
		way = ` data-way="both"`
	}
	if !c.o.Bare {
		if tip = model.Plain(r.Edge.Tip); r.Edge.Volume > 0 {
			tip = strings.TrimSpace(model.Amount(r.Edge.Volume, r.Edge.Unit) + " " + tip)
		}
		if tip != "" {
			tip = "<title>" + esc.Replace(tip) + "</title>"
		}
	}
	if strings.Contains(path, "{") {
		tagged = ` data-d="` + path + `"`
		path = bridge.ReplaceAllString(path, "$1")
	}
	c.f(`<g class="ln" data-line="%s" data-from="%s" data-to="%s"%s>%s<path%s d="%s" %s%s/></g>`+"\n", r.Edge.Line, esc.Replace(r.Edge.From.ID), esc.Replace(r.Edge.To.ID), way, tip, tagged, path, strokeAt(c.o.Theme, r.Edge.Line, wide), marks)
}

// chevrons repeat the direction partway along long lines, and on every line of
// the map, where there's no room for arrowheads.
func (c *canvas) chevrons(r *layout.Result, hops []map[int][]span) {
	type spot struct{ x, y float64 }
	var done []spot
	put := func(rt *layout.Route, x, y, angle float64) {
		for _, s := range done {
			if math.Hypot(s.x-x, s.y-y) < 40 {
				return
			}
		}
		if rt.Label != nil && math.Hypot(rt.Label.X+rt.Label.W/2-x, rt.Label.Y+rt.Label.H/2-y) < rt.Label.W/2+14 {
			return
		}
		done = append(done, spot{x, y})
		c.f(`<g class="ln" data-line="%s" data-from="%s" data-to="%s"><path transform="translate(%s %s) rotate(%s)" d="M-4 -4.5L4 0L-4 4.5Z" fill="%s"/></g>`+"\n",
			rt.Edge.Line, esc.Replace(rt.Edge.From.ID), esc.Replace(rt.Edge.To.ID), n(x), n(y), n(angle), lineColour(c.o.Theme, rt.Edge.Line))
	}
	for i, rt := range r.Routes {
		p := rt.Points
		if rt.Edge.Both || rt.Edge.Head == "none" || len(p) < 2 {
			continue
		}
		if rt.Curved {
			a := math.Atan2(p[2].Y-p[0].Y, p[2].X-p[0].X) * 180 / math.Pi
			put(rt, (p[0].X+2*p[1].X+p[2].X)/4, (p[0].Y+2*p[1].Y+p[2].Y)/4, a)
			continue
		}
		for k := 1; k < len(p); k++ {
			a, b := p[k-1], p[k]
			if math.Abs(a.X-b.X)+math.Abs(a.Y-b.Y) < 200 {
				continue
			}
			x, y := (a.X+b.X)/2, (a.Y+b.Y)/2
			clear := true
			for _, s := range hops[i][k] {
				clear = clear && (x < s.from-14 || x > s.to+14)
			}
			for _, bx := range r.Boxes {
				q := bx.Rect
				clear = clear && !(bx.Container && x > q.X && x < q.X+q.W && math.Abs(y-q.Y-20) < 16)
			}
			if clear {
				put(rt, x, y, math.Atan2(b.Y-a.Y, b.X-a.X)*180/math.Pi)
			}
		}
	}
}

func markerID(prefix string, l model.Line, shape string, wide float64) string {
	if shape == "" || shape == "none" {
		return ""
	}
	id := prefix + shape + "-" + strings.ToLower(string(l))
	if wide > broad {
		id += fmt.Sprintf("-%d", int(wide*100))
	}
	return id
}

// A wide line would stick out either side of its arrow's tip. So it stops
// short, and a bigger head covers the gap.
const (
	broad    = 2.5
	headBack = 8.0
)

func headScale(wide float64) float64 { return max(1, wide/2.6) }

func trim(p []layout.Point, wide float64, e *model.Edge, plain bool) []layout.Point {
	if wide <= broad || plain {
		return p
	}
	p = slices.Clone(p)
	pull := func(end, next int) {
		a, b := p[end], p[next]
		long := math.Hypot(b.X-a.X, b.Y-a.Y)
		if by := min(headBack*headScale(wide), long-1); by > 0 {
			p[end] = layout.Point{X: a.X + (b.X-a.X)/long*by, Y: a.Y + (b.Y-a.Y)/long*by}
		}
	}
	if e.Head != "none" && e.Head != "" {
		pull(len(p)-1, len(p)-2)
	}
	if e.Tail != "none" && e.Tail != "" {
		pull(0, 1)
	}
	return p
}

// width turns importance or volume into a line width, or 0 for the usual one.
// Volumes use a square root, so a hundredfold difference stays on the page.
func (c *canvas) width(e *model.Edge) float64 {
	base, w := c.o.Theme.Strokes[e.Line].Width, 0.0
	const most = 5.0
	switch {
	case e.Volume > 0 && c.most > 0:
		w = 1.25 + (most-1.25)*math.Sqrt(e.Volume/c.most)
	case e.Weight == 1:
		w = max(.75, base*.6)
	case e.Weight > 2:
		w = base + (most-base)*float64(e.Weight-2)/3
	default:
		return 0
	}
	return math.Round(w*4) / 4
}

// volumes finds the smallest and largest amounts, for the legend.
func volumes(d *model.Diagram) (least, most *model.Edge) {
	for _, e := range d.Edges {
		if e.Volume > 0 && (least == nil || e.Volume < least.Volume) {
			least = e
		}
		if e.Volume > 0 && (most == nil || e.Volume > most.Volume) {
			most = e
		}
	}
	return
}

// marker draws one line ending. The tip sits where the line stops.
func marker(id, shape, colour, paper string, wide float64) string {
	solid := fmt.Sprintf(`fill="%s"`, colour)
	hollow := fmt.Sprintf(`fill="%s" stroke="%s" stroke-width="1.4" stroke-linejoin="round"`, paper, colour)
	line := fmt.Sprintf(`fill="none" stroke="%s" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"`, colour)
	body, tip := "", 11.0
	switch shape {
	case "arrow":
		body = `<path d="M2 2L11 6L2 10Z" ` + solid + `/>`
	case "open":
		body = `<path d="M4 1.500L11 6L4 10.5" ` + line + `/>`
	case "hollow":
		body = `<path d="M2 2L11 6L2 10Z" ` + hollow + `/>`
	case "diamond":
		body = `<path d="M0 6L5.5 2.500L11 6L5.5 9.500Z" ` + solid + `/>`
	case "circle":
		body = `<circle cx="7.5" cy="6" r="3.5" ` + hollow + `/>`
	case "bar":
		body, tip = `<path d="M7 1.500V10.5" `+line+`/>`, 11
	case "many": // crow's foot
		body = `<path d="M3 6L11 1.500M3 6L11 10.5" ` + line + `/>`
	}
	size := 12.0
	if wide > broad {
		size, tip = 12*headScale(wide), tip-headBack
	}
	return fmt.Sprintf(`<marker id="%s" viewBox="0 0 12 12" refX="%s" refY="6" markerWidth="%[3]s" markerHeight="%[3]s" markerUnits="userSpaceOnUse" orient="auto-start-reverse">%[4]s</marker>`+"\n", id, n(tip), n(size), body)
}

// sample gives the legend the ending most used with a line style.
func sample(r *layout.Result, prefix string, l model.Line) string {
	for _, rt := range r.Routes {
		if rt.Edge.Line == l && rt.Edge.Head == model.Heads[l] {
			return ` marker-end="url(#` + markerID(prefix, l, rt.Edge.Head, 0) + `)"`
		}
	}
	return ""
}
