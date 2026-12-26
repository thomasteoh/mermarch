// Package layout turns a diagram into boxes, routes and labels on an 8px grid.
//
// Containers whose children aren't connected are packed into aligned rows.
// Everything else goes through ELK. A container packed as a grid looks like one
// solid box to ELK, and lines into it travel along the gaps between cards.
package layout

import (
	"fmt"
	"math"
	"slices"
	"strings"

	elk "github.com/d2lang/elk-go"

	"mermarch/internal/model"
)

type Point struct{ X, Y float64 }

type Rect struct{ X, Y, W, H float64 }

type Box struct {
	Node      *model.Node
	Rect      Rect
	Container bool
	Depth     int
	Title     []string
	Detail    []string
	Meta      []string
	Rows      []Row   // columns or a formula, under the words
	Head      float64 // height of the words above the rows
	Small     bool    // a compact card
	Hex       float64 // radius, when drawn as a map cell
	Region    int
}

// Row is one line of a card's list.
type Row struct {
	Left, Right string
	Key, Code   bool
}

type Route struct {
	Edge   *model.Edge
	Points []Point
	Label  *Rect
	Number int  // position in the key, when labels are numbered
	Plain  bool // no arrowhead
	Curved bool // the middle point is a curve handle, not a corner
	at     anchor
	shift  float64 // sideways, for one of several lines between neighbours
}

type Result struct {
	W, H     float64
	Boxes    []*Box
	Routes   []*Route
	Numbered bool
	Warnings []string
	broken   []string

	Bands   []Band  // layers, behind everything
	Titles  []Title // column and region names
	Regions []Region
}

type Band struct {
	Rect         Rect
	Layer        string
	Label, Note  string
	LabelX, TopY float64
	Panel        bool // a plain panel, not a coloured layer
}

type Title struct {
	X, Y  float64
	W     float64 // centred in this width, when set
	Text  string
	Index int
}

// Region is a landmass on the map. Coast holds its outside edges.
type Region struct {
	Name  string
	Index int
	Coast [][2]Point
}

// Measure reports the width of text in one of the three type styles.
type Measure func(style, s string) float64

const (
	Pad     = 16.0 // inside a container
	Gap     = 16.0 // between cards in a grid
	Header  = 40.0 // container title row
	CardPad = 12.0
	IconW   = 24.0
	IconGap = 10.0
	TitleH  = 17.0
	DetailH = 15.0
	RowH    = 16.0
	RowGap  = 8.0 // each side of the rule above the rows
	MaxRow  = 236.0
	MinCard = 128.0
	MaxText = 156.0
	BadgeR  = 9.0
)

// Page is the space a figure has on A4 with 2.5cm margins, leaving room for a
// caption, in CSS pixels.
const PageW, PageH = 604.0, 820.0

type engine struct {
	d        *model.Diagram
	measure  Measure
	dir      string
	box      map[*model.Node]*Box
	grid     map[*model.Node]bool
	cardW    float64
	listW    float64 // shared by the cards that hold a list
	numbered bool
	nums     map[*model.Edge]int
	warnings []string
	gap      map[*model.Node]float64
	slots    map[berth][]lineEnd
	around   map[*model.Node]bool // grids with lines that go around a card
}

// Run lays the diagram out. With no direction set it tries both and keeps the
// one that stays more readable once scaled to the page.
func Run(d *model.Diagram, m Measure) (*Result, error) {
	switch d.View {
	case "layers":
		return section(d, m), nil
	case "map":
		return territory(d, m), nil
	case "board":
		return board(d, m), nil
	}
	defer group(d)()
	run := func(d *model.Diagram, m Measure, dir string) (*Result, error) {
		r, err := run(d, m, dir)
		if err == nil {
			r.broken = broken(d, r)
			r.Warnings = append(r.Warnings, r.broken...)
		}
		return r, err
	}
	if d.Direction != "" {
		return run(d, m, d.Direction)
	}
	right, err := run(d, m, "right")
	if err != nil {
		return nil, err
	}
	down, err := run(d, m, "down")
	if err != nil {
		return nil, err
	}
	if a, b := len(right.broken), len(down.broken); a != b {
		if b < a {
			return down, nil
		}
		return right, nil
	}
	if fit(down) > fit(right)*1.02 {
		return down, nil
	}
	return right, nil
}

func fit(r *Result) float64 { return min(1, PageW/r.W, PageH/r.H) }

func snap(v float64) float64 { return math.Ceil(v/8) * 8 }

func wrap(m Measure, style, s string, width float64, lines int) []string {
	if s == "" {
		return nil
	}
	var out []string
	line := ""
	for _, w := range model.Words(s) {
		if strings.Contains(w, model.Break) {
			if line != "" {
				out = append(out, line)
				line = ""
			}
			continue
		}
		// A long identifier breaks after its separators.
		for m(style, w) > width {
			cut := 0
			for i, r := range w {
				if i > 0 && m(style, w[:i]) > width {
					break
				}
				if strings.ContainsRune("-_./", r) && m(style, w[:i+1]) <= width {
					cut = i + 1
				}
			}
			if cut == 0 {
				for i := range w {
					if i > 0 && m(style, w[:i]) > width {
						break
					}
					cut = i
				}
			}
			if cut <= 0 || cut >= len(w) {
				break
			}
			if line != "" {
				out = append(out, line)
				line = ""
			}
			parts := model.Closed([]string{w[:cut], w[cut:]})
			out = append(out, parts[0])
			w = parts[1]
		}
		if line != "" && m(style, line+" "+w) > width {
			out = append(out, line)
			line = w
		} else if line == "" {
			line = w
		} else {
			line += " " + w
		}
	}
	if line != "" || len(out) == 0 {
		out = append(out, line)
	}
	if len(out) > lines {
		out = out[:lines]
		last := out[lines-1]
		for last != "" && m(style, last+"...") > width {
			r := []rune(last)
			last = string(r[:len(r)-1])
		}
		out[lines-1] = strings.TrimRight(model.Closed([]string{last, ""})[0], " ") + "..."
	}
	return out
}

// Frame is the room around the words on a card.
type Frame struct {
	Pad, Top, Icon, Gap float64
	Tile                bool // icon above centred words
}

// FrameOf works out a card's frame from its look and shape.
func FrameOf(n *model.Node, small bool) Frame {
	f := Frame{Pad: CardPad, Icon: IconW, Gap: IconGap}
	if small {
		f = Frame{Pad: SmallPad, Icon: SmallIcon, Gap: SmallGap}
	}
	if n.Style.Look == "bar" && small {
		f.Pad += 2
	}
	f.Top = f.Pad
	if n.Style.Shape == "cylinder" {
		f.Top += 6
	}
	if n.Style.Look == "tile" {
		f.Tile, f.Icon, f.Gap = true, f.Icon+6, 6
	}
	if !n.HasIcon() {
		f.Icon, f.Gap = 0, 0
	}
	return f
}

// beside is the width a card needs next to its words.
func beside(n *model.Node, small bool) float64 {
	f := FrameOf(n, small)
	if f.Tile {
		return 2 * f.Pad
	}
	return 2*f.Pad + f.Icon + f.Gap
}

// List gives the columns or the formula a card shows.
func List(d *model.Diagram, n *model.Node) []Row {
	var out []Row
	columns := slices.Contains(d.Show, "columns")
	if len(n.Children) == 0 && (columns || slices.Contains(d.Show, "keys")) {
		for _, f := range n.Fields {
			if !columns && !f.Key && f.Entity == "" {
				continue
			}
			kind, _, _ := strings.Cut(f.Type, "(")
			right := strings.TrimSpace(kind)
			switch {
			case f.Key:
				right += ", key"
			case f.Entity != "":
				right += " → " + d.EntityLabel(f.Entity)
			case f.Unit != "":
				right += ", " + f.Unit
			}
			out = append(out, Row{Left: f.Name, Right: right, Key: f.Key})
		}
	}
	if n.IsMetric() && len(n.Children) == 0 && slices.Contains(d.Show, "formulas") {
		out = append(out, Row{Left: n.Formula, Code: true})
		if n.Unit != "" {
			out = append(out, Row{Left: "Unit", Right: n.Unit})
		}
	}
	return out
}

func rowStyle(r Row) string {
	switch {
	case r.Code:
		return "mono"
	case r.Key:
		return "head"
	}
	return "text"
}

// listWidth is how wide a card has to be for its rows.
func listWidth(d *model.Diagram, n *model.Node, m Measure, small bool) float64 {
	w := 0.0
	for _, r := range List(d, n) {
		x := m(rowStyle(r), r.Left)
		if r.Right != "" {
			x += 14 + m("text", r.Right)
		}
		w = max(w, min(x, MaxRow))
	}
	if w == 0 {
		return 0
	}
	return math.Ceil(w) + 2*FrameOf(n, small).Pad
}

// list breaks rows that are too wide. What a column holds moves to a line of
// its own when it doesn't fit beside the name.
func (g *engine) list(n *model.Node, w float64) []Row {
	var out []Row
	for _, r := range List(g.d, n) {
		left := wrap(g.measure, rowStyle(r), r.Left, w, 12)
		for _, s := range left {
			out = append(out, Row{Left: s, Key: r.Key, Code: r.Code})
		}
		if r.Right == "" {
			continue
		}
		if len(left) == 1 && g.measure(rowStyle(r), left[0])+14+g.measure("text", r.Right) <= w {
			out[len(out)-1].Right = r.Right
			continue
		}
		for _, s := range wrap(g.measure, "text", r.Right, w, 2) {
			out = append(out, Row{Right: s})
		}
	}
	return out
}

func (g *engine) fill(b *Box, w float64) {
	f := FrameOf(b.Node, b.Small)
	tw := w - beside(b.Node, b.Small)
	b.Title = wrap(g.measure, "title", b.Node.Label, tw, 3)
	b.Meta, b.Detail = nil, nil
	if !b.Node.Hides("meta") {
		b.Meta = wrap(g.measure, "mono", b.Node.Meta, tw, 2)
	}
	if !b.Node.Hides("detail") {
		b.Detail = wrap(g.measure, "text", b.Node.Detail, tw, 4)
	}
	b.Rect.W = w
	h := float64(len(b.Title))*TitleH + float64(len(b.Detail)+len(b.Meta))*DetailH
	if f.Tile {
		h += f.Icon + f.Gap
	}
	h = max(h, f.Icon)
	b.Head = h
	if b.Rows = g.list(b.Node, w-2*f.Pad); len(b.Rows) > 0 {
		h += 2*RowGap + float64(len(b.Rows))*RowH
	}
	b.Rect.H = snap(h + f.Top + f.Pad)
}

func run(d *model.Diagram, m Measure, dir string) (*Result, error) {
	g := &engine{d: d, measure: m, dir: dir, box: map[*model.Node]*Box{}, grid: map[*model.Node]bool{}, nums: map[*model.Edge]int{}, gap: map[*model.Node]float64{}, slots: map[berth][]lineEnd{}, around: map[*model.Node]bool{}}
	g.cardW = MinCard
	d.Root.Walk(func(n *model.Node) {
		b := &Box{Node: n, Container: len(n.Children) > 0}
		for p := n.Parent; p != nil && p.Parent != nil; p = p.Parent {
			if !p.Group {
				b.Depth++
			}
		}
		g.box[n] = b
		if !b.Container {
			// Cards share one width, so rows and columns line up.
			b.Small = d.Compact
			extra := beside(n, b.Small)
			want := max(m("title", n.Label), m("mono", n.Meta), min(m("text", n.Detail), MaxText*0.85))
			g.cardW = max(g.cardW, snap(min(want, MaxText)+extra))
			g.listW = max(g.listW, snap(listWidth(d, n, m, b.Small)))
		}
	})
	g.box[d.Root] = &Box{Node: d.Root, Container: true}
	g.chooseGrids()
	for _, e := range d.Edges {
		for k, n := range []*model.Node{e.From, e.To} {
			if p := n.Parent; g.grid[p] && lca(e.From, e.To) != p && g.slot(n, k == 0).card == nil {
				g.around[p] = true
			}
		}
	}

	labels, long := 0, false
	for _, e := range d.Edges {
		if e.Label != "" {
			labels++
			long = long || m("small", e.Label) > 96
		}
	}
	g.numbered = d.Labels == "numbered" || (d.Labels == "" && labels > 0 && (long || labels > 6))
	if g.numbered {
		i := 0
		for _, e := range d.Edges {
			if e.Label != "" {
				i++
				g.nums[e] = i
			}
		}
	}

	res := &Result{Numbered: g.numbered}
	if err := g.size(d.Root, 0, res); err != nil {
		return nil, err
	}
	res.W, res.H = g.box[d.Root].Rect.W, g.box[d.Root].Rect.H
	// Children are stored relative to their parent until this point.
	var place func(n *model.Node, x, y float64)
	place = func(n *model.Node, x, y float64) {
		for _, c := range n.Children {
			b := g.box[c]
			b.Rect.X += x
			b.Rect.Y += y
			if !c.Group {
				res.Boxes = append(res.Boxes, b)
			}
			place(c, b.Rect.X, b.Rect.Y)
		}
	}
	place(d.Root, 0, 0)
	for _, r := range res.Routes {
		g.finish(r)
	}
	g.bounds(res)
	res.Warnings = g.warnings
	return res, nil
}

func lca(a, b *model.Node) *model.Node {
	for p := a; p != nil; p = p.Parent {
		if b.Within(p) {
			return p
		}
	}
	return nil
}

// chooseGrids decides which containers are packed. A grid can take lines to its
// direct children only, so anything deeper turns it back into a flow.
func (g *engine) chooseGrids() {
	touched := map[*model.Node]bool{}
	for _, e := range g.d.Edges {
		top := lca(e.From, e.To)
		touched[top] = true
		for _, end := range []*model.Node{e.From, e.To} {
			for p := end.Parent; p != top; p = p.Parent {
				touched[p] = true
			}
		}
	}
	all := []*model.Node{g.d.Root}
	g.d.Root.Walk(func(n *model.Node) { all = append(all, n) })
	for _, n := range all {
		if len(n.Children) > 0 {
			g.grid[n] = n.Layout == "grid" || (n.Layout == "" && !touched[n])
		}
	}
	drop := func(n *model.Node) {
		if g.grid[n] {
			g.grid[n] = false
			if n.Layout == "grid" && !n.Group {
				name := n.ID
				if name == "" {
					name = "the diagram"
				}
				g.warnings = append(g.warnings, fmt.Sprintf("%s uses flow layout, because lines reach inside its grid", name))
			}
		}
	}
	for _, e := range g.d.Edges {
		top := lca(e.From, e.To)
		for _, end := range []*model.Node{e.From, e.To} {
			for p := end.Parent; p != top; p = p.Parent {
				if p != end.Parent {
					drop(p)
				}
			}
			if end.Parent != top {
				drop(top)
			}
		}
		if g.grid[top] && (e.Label != "" && !top.Group || !g.adjacent(top, e.From, e.To)) {
			drop(top)
		}
	}
}

func index(n *model.Node) int {
	for i, c := range n.Parent.Children {
		if c == n {
			return i
		}
	}
	return -1
}

func (g *engine) adjacent(p, a, b *model.Node) bool {
	c := g.columns(p)
	i, j := index(a), index(b)
	return (i/c == j/c && abs(i-j) == 1) || abs(i-j) == c
}

func abs(i int) int { return max(i, -i) }

func (g *engine) columns(n *model.Node) int {
	k := len(n.Children)
	if n.Cols > 0 {
		return min(n.Cols, k)
	}
	leaves := true
	for _, c := range n.Children {
		leaves = leaves && len(c.Children) == 0
	}
	if !leaves {
		return 1
	}
	switch {
	case k <= 3:
		return k
	case k == 4:
		if g.cardW > 160 {
			return 2
		}
		return 4
	case k <= 6 || k == 9:
		return 3
	}
	return 4
}

// headerWidth keeps a container at least as wide as its own title row.
func (g *engine) headerWidth(n *model.Node) float64 {
	if n.Parent == nil || n.Group {
		return 0
	}
	w := 2*Pad + g.measure("head", n.Label)
	if n.HasIcon() {
		w += 16 + 8
	}
	if n.Meta != "" {
		w += 12 + g.measure("mono", n.Meta)
	}
	if n.Detail != "" {
		w += 16 + g.measure("text", n.Detail)
	}
	return snap(w)
}

func (g *engine) insets(n *model.Node) (top, side float64) {
	if n.Parent == nil {
		return 0, 0
	}
	if n.Group {
		// Lines from outside may need to run around the first card.
		for _, e := range g.d.Edges {
			if e.From.Within(n) != e.To.Within(n) {
				return g.lane(n), g.lane(n)
			}
		}
		return 0, 0
	}
	// Lines enter through the top when the flow runs down. The extra room shows
	// the line again between the title and the first card.
	if g.dir == "down" && !g.grid[n] {
		return Header + 16, Pad
	}
	if g.around[n] {
		return Header + g.lane(n) - Gap, Pad + 8
	}
	return Header, Pad
}

// lane is the room beside a card for lines that go around it, arrowheads
// included.
func (g *engine) lane(n *model.Node) float64 {
	if g.around[n] {
		return 28
	}
	return Gap
}

func (g *engine) size(n *model.Node, want float64, res *Result) error {
	b := g.box[n]
	switch {
	case len(n.Children) == 0:
		w := max(g.cardW, want)
		if len(List(g.d, n)) > 0 {
			w = max(w, g.listW)
		}
		g.fill(b, w)
		return nil
	case g.grid[n]:
		return g.pack(n, want, res)
	}
	return g.flow(n, want, res)
}

func (g *engine) pack(n *model.Node, want float64, res *Result) error {
	b, cols := g.box[n], g.columns(n)
	top, side := g.insets(n)
	gap := Gap
	if n.Parent == nil {
		gap = 24
	}
	gap = max(gap, g.lane(n))
	between := map[[2]*model.Node]int{}
	pair := func(e *model.Edge) [2]*model.Node {
		if index(e.From) < index(e.To) {
			return [2]*model.Node{e.From, e.To}
		}
		return [2]*model.Node{e.To, e.From}
	}
	for _, e := range g.d.Edges {
		if lca(e.From, e.To) != n {
			continue
		}
		between[pair(e)]++
		if n.Group {
			gap = max(gap, 40)
			if e.Label != "" && cols > 1 && !g.numbered {
				gap = max(gap, snap(g.measure("small", e.Label)+12+40))
			} else if e.Label != "" {
				gap = max(gap, 56)
			}
		}
	}
	g.gap[n] = gap
	widths := make([]float64, cols)
	for i, c := range n.Children {
		// A throwaway pass finds natural widths before rows are stretched.
		if err := g.size(c, 0, &Result{}); err != nil {
			return err
		}
		widths[i%cols] = max(widths[i%cols], g.box[c].Rect.W)
	}
	total := 2*side + gap*float64(cols-1)
	for _, w := range widths {
		total += w
	}
	if spare := max(want, g.headerWidth(n)) - total; spare > 0 {
		for i := range widths {
			widths[i] += spare / float64(cols)
		}
		total += spare
	}
	y := top
	for i := 0; i < len(n.Children); i += cols {
		row := n.Children[i:min(i+cols, len(n.Children))]
		h, x := 0.0, side
		for j, c := range row {
			if err := g.size(c, widths[j], res); err != nil {
				return err
			}
			cb := g.box[c]
			cb.Rect.X, cb.Rect.Y = x, y
			x += widths[j] + gap
			h = max(h, cb.Rect.H)
		}
		for _, c := range row {
			g.box[c].Rect.H = h
		}
		y += h + gap
	}
	b.Rect.W, b.Rect.H = total, y-gap+side
	nth := map[[2]*model.Node]int{}
	for _, e := range g.d.Edges {
		if lca(e.From, e.To) == n {
			step := 12.0
			if e.Label != "" {
				step = 20
			}
			k := pair(e)
			res.Routes = append(res.Routes, &Route{Edge: e, Number: g.nums[e], shift: step * (float64(nth[k]) - float64(between[k]-1)/2)})
			nth[k]++
		}
	}
	return nil
}

type end struct {
	port  string
	inner []Point // from the grid's edge to the card, relative to the grid
	grid  *model.Node
}

func (g *engine) flow(n *model.Node, want float64, res *Result) error {
	ids := map[string]*model.Node{}
	elkDir := "RIGHT"
	if g.dir == "down" {
		elkDir = "DOWN"
	}
	top, side := g.insets(n)
	between := 48.0
	for _, e := range g.d.Edges {
		if e.Label != "" {
			between = 30 // a label takes a layer of its own, so space counts twice
		}
	}
	opts := func(top, side float64) elk.LayoutOptions {
		return elk.LayoutOptions{
			"elk.algorithm":         "layered",
			"elk.direction":         elkDir,
			"elk.hierarchyHandling": "INCLUDE_CHILDREN",
			"elk.edgeRouting":       "ORTHOGONAL",
			"elk.padding":           fmt.Sprintf("[top=%g,left=%g,bottom=%g,right=%g]", top, side, side, side),
			"elk.spacing.nodeNode":  24.0,
			"elk.layered.spacing.nodeNodeBetweenLayers":                        between,
			"elk.spacing.edgeNode":                                             16.0,
			"elk.layered.spacing.edgeNodeBetweenLayers":                        16.0,
			"elk.spacing.edgeEdge":                                             12.0,
			"elk.layered.spacing.edgeEdgeBetweenLayers":                        12.0,
			"elk.layered.considerModelOrder.strategy":                          "NODES_AND_EDGES",
			"elk.layered.nodePlacement.strategy":                               "NETWORK_SIMPLEX",
			"elk.layered.nodePlacement.networkSimplex.nodeFlexibility.default": "NONE",
			"elk.json.edgeCoords":                                              "ROOT",
			"elk.json.shapeCoords":                                             "PARENT",
		}
	}
	root := &elk.Graph{ID: elk.StringID("root"), LayoutOptions: opts(top, side)}
	nodes := map[*model.Node]*elk.Node{}
	var build func(p *model.Node) ([]*elk.Node, error)
	build = func(p *model.Node) ([]*elk.Node, error) {
		var out []*elk.Node
		tallest := 0.0
		for _, c := range p.Children {
			id := fmt.Sprintf("n%d", len(ids))
			ids[id] = c
			e := &elk.Node{ID: elk.StringID(id)}
			nodes[c] = e
			out = append(out, e)
			if len(c.Children) > 0 && !g.grid[c] {
				kids, err := build(c)
				if err != nil {
					return nil, err
				}
				e.Children = kids
				e.LayoutOptions = opts(g.insets(c))
				e.LayoutOptions["elk.nodeSize.constraints"] = "MINIMUM_SIZE"
				e.LayoutOptions["elk.nodeSize.minimum"] = fmt.Sprintf("(%g,%g)", g.headerWidth(c), 80.0)
				continue
			}
			if err := g.size(c, 0, res); err != nil {
				return nil, err
			}
			if len(c.Children) == 0 && len(g.box[c].Rows) == 0 {
				tallest = max(tallest, g.box[c].Rect.H)
			}
		}
		for _, c := range p.Children {
			b := g.box[c]
			if len(c.Children) == 0 && len(b.Rows) == 0 {
				b.Rect.H = tallest
			}
			if len(c.Children) == 0 || g.grid[c] {
				nodes[c].Width, nodes[c].Height = elk.Float64(b.Rect.W), elk.Float64(b.Rect.H)
			}
		}
		return out, nil
	}
	kids, err := build(n)
	if err != nil {
		return err
	}
	root.Children = kids

	type link struct {
		e        *model.Edge
		from, to end
	}
	links := map[string]*link{}
	ports := map[string]bool{}
	// Lines join up where they leave one card or arrive at one card, never both.
	// Joining both would draw A to C when only A to B, D to B and D to C exist.
	type fan struct {
		n    *model.Node
		line model.Line
		end  string
		k    int
	}
	fans := map[fan]int{}
	fansOf := func(e *model.Edge) (out, in fan) {
		return fan{e.From, e.Line, e.Tail, 0}, fan{e.To, e.Line, e.Head, 1}
	}
	for _, e := range g.d.Edges {
		out, in := fansOf(e)
		fans[out]++
		fans[in]++
	}
	for _, e := range g.d.Edges {
		if top := lca(e.From, e.To); (top == n || nodes[top] != nil) && !g.grid[top] {
			for k, node := range []*model.Node{e.From, e.To} {
				if nodes[node] == nil {
					key, v := g.slot(node, k == 0), endOf(e, k)
					if !slices.Contains(g.slots[key], v) {
						g.slots[key] = append(g.slots[key], v)
					}
				}
			}
		}
	}
	for _, list := range g.slots {
		slices.SortStableFunc(list, func(a, b lineEnd) int {
			if a.out != b.out {
				if a.out {
					return -1
				}
				return 1
			}
			return index(b.card) - index(a.card)
		})
	}
	for i, e := range g.d.Edges {
		top := lca(e.From, e.To)
		if top != n && nodes[top] == nil || (top != n && g.grid[top]) {
			continue
		}
		l := &link{e: e}
		id := fmt.Sprintf("e%d", i)
		ends := [2]string{}
		for k, node := range []*model.Node{e.From, e.To} {
			host, out := node, &l.from
			if k == 1 {
				out = &l.to
			}
			if en := nodes[node]; en != nil {
				// One port per group of joined lines. Lines of different kinds
				// are never in one group, so they never share a stretch.
				hub, in := fansOf(e)
				if fans[in] > fans[hub] {
					hub = in
				}
				port := fmt.Sprintf("%s-%s-%s-%d-%s-%d", en.ID.String(), e.Line, []string{e.Tail, e.Head}[k], k, hub.n.ID, hub.k)
				if !ports[port] {
					ports[port] = true
					if en.LayoutOptions == nil {
						en.LayoutOptions = elk.LayoutOptions{}
					}
					en.LayoutOptions["elk.portConstraints"] = "FIXED_SIDE"
					en.Ports = append(en.Ports, &elk.Port{ID: elk.StringID(port), Width: elk.Float64(0), Height: elk.Float64(0),
						LayoutOptions: elk.LayoutOptions{"elk.port.side": g.side(k == 0)}})
				}
				ends[k] = port
				continue
			}
			host = node.Parent
			pt, inner := g.gridPort(host, node, k == 0, endOf(e, k))
			out.port, out.inner, out.grid = fmt.Sprintf("%s-%d", id, k), inner, host
			en := nodes[host]
			en.LayoutOptions = elk.LayoutOptions{"elk.portConstraints": "FIXED_POS"}
			en.Ports = append(en.Ports, &elk.Port{ID: elk.StringID(out.port), X: elk.Float64(pt.X), Y: elk.Float64(pt.Y),
				Width: elk.Float64(0), Height: elk.Float64(0),
				LayoutOptions: elk.LayoutOptions{"elk.port.side": g.side(k == 0)}})
			ends[k] = out.port
		}
		ee := &elk.Edge{ID: elk.StringID(id), Sources: []elk.ID{elk.StringID(ends[0])}, Targets: []elk.ID{elk.StringID(ends[1])}}
		if e.Label != "" {
			w, h := 2*BadgeR+4, 2*BadgeR+4
			if !g.numbered {
				w, h = math.Ceil(g.measure("small", e.Label))+12, 18
			}
			ee.Labels = []*elk.Label{{Text: elk.String(e.Label), Width: elk.Float64(w), Height: elk.Float64(h),
				LayoutOptions: elk.LayoutOptions{"elk.edgeLabels.inline": true, "elk.edgeLabels.placement": "CENTER"}}}
		}
		root.Edges = append(root.Edges, ee)
		links[id] = l
	}
	if err := elk.Layout(root); err != nil {
		return fmt.Errorf("layout failed: %w", err)
	}
	b := g.box[n]
	b.Rect.W = max(elk.Number(root.Width), g.headerWidth(n), want)
	b.Rect.H = elk.Number(root.Height)
	shift := (b.Rect.W - elk.Number(root.Width)) / 2
	var read func(ns []*elk.Node, dx float64)
	read = func(ns []*elk.Node, dx float64) {
		for _, en := range ns {
			r := &g.box[ids[en.ID.String()]].Rect
			r.X, r.Y, r.W, r.H = elk.Number(en.X)+dx, elk.Number(en.Y), elk.Number(en.Width), elk.Number(en.Height)
			read(en.Children, 0)
		}
	}
	read(root.Children, shift)
	for _, ee := range root.Edges {
		l := links[ee.ID.String()]
		r := &Route{Edge: l.e, Number: g.nums[l.e]}
		for _, s := range ee.Sections {
			r.Points = append(r.Points, Point{s.StartPoint.X + shift, s.StartPoint.Y})
			for _, p := range s.BendPoints {
				r.Points = append(r.Points, Point{p.X + shift, p.Y})
			}
			r.Points = append(r.Points, Point{s.EndPoint.X + shift, s.EndPoint.Y})
		}
		if len(ee.Labels) > 0 && ee.Labels[0].X != nil {
			la := ee.Labels[0]
			r.Label = &Rect{elk.Number(la.X) + shift, elk.Number(la.Y), elk.Number(la.Width), elk.Number(la.Height)}
		}
		r.at = anchor{n, l.from, l.to}
		res.Routes = append(res.Routes, r)
	}
	return nil
}

func (g *engine) side(out bool) string {
	switch {
	case g.dir == "down" && out:
		return "SOUTH"
	case g.dir == "down":
		return "NORTH"
	case out:
		return "EAST"
	}
	return "WEST"
}

// lineEnd is one look a line can have where it meets a card. Lines that look
// different, or go to different cards, get their own track.
type lineEnd struct {
	card *model.Node
	line model.Line
	end  string
	out  bool
}

// berth is a place lines have to share: one face of a card, or the gap beside a
// row or column of cards.
type berth struct {
	grid *model.Node
	card *model.Node
	gap  int
	out  bool
}

func endOf(e *model.Edge, k int) lineEnd {
	if k == 0 {
		return lineEnd{e.From, e.Line, e.Tail, true}
	}
	return lineEnd{e.To, e.Line, e.Head, false}
}

func (g *engine) slot(card *model.Node, out bool) berth {
	grid := card.Parent
	cols, i := g.columns(grid), index(card)
	near, gap := i%cols == 0, i/cols
	if out {
		near = i%cols == cols-1 || i == len(grid.Children)-1
	}
	if g.dir == "down" {
		near, gap = i < cols, i%cols
		if out {
			near = i+cols >= len(grid.Children)
		}
	}
	if near {
		return berth{grid, card, 0, out}
	}
	if out {
		gap++ // arrivals come past one side of a card, departures leave past the other
	}
	return berth{grid, nil, gap, false}
}

// gridPort finds where a line meets the outside of a grid, and the path from
// there to the card. Cards on the near side connect straight across. Others are
// reached along the gap beside them, so lines never cross a card.
func (g *engine) gridPort(grid, card *model.Node, out bool, line lineEnd) (Point, []Point) {
	key := g.slot(card, out)
	list := g.slots[key]
	i0, half := float64(slices.Index(list, line))-float64(len(list)-1)/2, g.lane(grid)/2
	shift := i0 * min(10, (g.box[card].Rect.H-12)/float64(len(list)))
	track := i0 * min(6, 14/float64(len(list)))
	// The outermost line turns off last, so lines sharing a gap don't cross.
	turn := -shift
	gr, c := g.box[grid].Rect, g.box[card].Rect
	cols, i := g.columns(grid), index(card)
	col, row := i%cols, i/cols
	lastCol := col == cols-1 || i == len(grid.Children)-1
	lastRow := i+cols >= len(grid.Children)
	cx, cy := c.X+c.W/2, c.Y+c.H/2
	if g.dir == "down" {
		edge, near, face := 0.0, row == 0, c.Y
		if out {
			edge, near, face = gr.H, lastRow, c.Y+c.H
		}
		if near {
			return Point{cx + shift, edge}, []Point{{cx + shift, face}}
		}
		x, side := c.X-half+track, c.X
		if out {
			x, side = c.X+c.W+half+track, c.X+c.W
		}
		return Point{x, edge}, []Point{{x, cy + turn}, {side, cy + turn}}
	}
	edge, near, face := 0.0, col == 0, c.X
	if out {
		edge, near, face = gr.W, lastCol, c.X+c.W
	}
	if near {
		return Point{edge, cy + shift}, []Point{{face, cy + shift}}
	}
	y, side := c.Y-half+track, c.Y
	if out {
		y, side = c.Y+c.H+half+track, c.Y+c.H
	}
	return Point{edge, y}, []Point{{cx + 2*turn, y}, {cx + 2*turn, side}}
}

// anchor records what finish needs once absolute positions are known.
type anchor struct {
	in       *model.Node
	from, to end
}

// finish moves a route to absolute coordinates and joins on the part of the
// path that runs inside a grid.
func (g *engine) finish(r *Route) {
	if r.at.in == nil {
		a, b := g.box[r.Edge.From].Rect, g.box[r.Edge.To].Rect
		// Neighbours can differ in size, so the line takes the middle they share.
		ay := (max(a.Y, b.Y)+min(a.Y+a.H, b.Y+b.H))/2 + r.shift
		ax := (max(a.X, b.X)+min(a.X+a.W, b.X+b.W))/2 + r.shift
		switch {
		case a.X+a.W <= b.X:
			r.Points = []Point{{a.X + a.W, ay}, {b.X, ay}}
		case b.X+b.W <= a.X:
			r.Points = []Point{{a.X, ay}, {b.X + b.W, ay}}
		case a.Y < b.Y:
			r.Points = []Point{{ax, a.Y + a.H}, {ax, b.Y}}
		default:
			r.Points = []Point{{ax, a.Y}, {ax, b.Y + b.H}}
		}
	} else {
		o := g.box[r.at.in].Rect
		var pts []Point
		for i := len(r.at.from.inner) - 1; i >= 0; i-- {
			p, gr := r.at.from.inner[i], g.box[r.at.from.grid].Rect
			pts = append(pts, Point{p.X + gr.X, p.Y + gr.Y})
		}
		for _, p := range r.Points {
			pts = append(pts, Point{p.X + o.X, p.Y + o.Y})
		}
		for _, p := range r.at.to.inner {
			gr := g.box[r.at.to.grid].Rect
			pts = append(pts, Point{p.X + gr.X, p.Y + gr.Y})
		}
		r.Points = pts
		if r.Label != nil {
			r.Label.X += o.X
			r.Label.Y += o.Y
		}
	}
	// The engine rounds positions, which can leave a joint a pixel out.
	for i := 1; i < len(r.Points); i++ {
		p, q := r.Points[i-1], &r.Points[i]
		if math.Abs(p.X-q.X) < 2 {
			q.X = p.X
		}
		if math.Abs(p.Y-q.Y) < 2 {
			q.Y = p.Y
		}
	}
	r.Points = simplify(r.Points)
	if r.Edge.Label != "" && r.Label == nil {
		best, at := -1.0, Point{}
		for i := 1; i < len(r.Points); i++ {
			p, q := r.Points[i-1], r.Points[i]
			if l := math.Abs(p.X-q.X) + math.Abs(p.Y-q.Y); l > best {
				best, at = l, Point{(p.X + q.X) / 2, (p.Y + q.Y) / 2}
			}
		}
		w := 2 * BadgeR
		if !g.numbered {
			w = math.Ceil(g.measure("small", r.Edge.Label)) + 12
		}
		r.Label = &Rect{at.X - w/2, at.Y - 9, w, 18}
	}
}

func simplify(in []Point) []Point {
	var out []Point
	same := func(a, b float64) bool { return math.Abs(a-b) < 0.5 }
	for _, p := range in {
		if n := len(out); n > 0 && same(out[n-1].X, p.X) && same(out[n-1].Y, p.Y) {
			continue
		}
		if n := len(out); n > 1 {
			a, b := out[n-2], out[n-1]
			if (same(a.X, b.X) && same(b.X, p.X)) || (same(a.Y, b.Y) && same(b.Y, p.Y)) {
				out[n-1] = p
				continue
			}
		}
		out = append(out, p)
	}
	return out
}

// bounds shifts everything so the drawing starts at the margin.
func (g *engine) bounds(res *Result) {
	const margin = 4.0
	x0, y0, x1, y1 := math.Inf(1), math.Inf(1), math.Inf(-1), math.Inf(-1)
	see := func(x, y float64) { x0, y0, x1, y1 = min(x0, x), min(y0, y), max(x1, x), max(y1, y) }
	for _, b := range res.Boxes {
		see(b.Rect.X, b.Rect.Y)
		see(b.Rect.X+b.Rect.W, b.Rect.Y+b.Rect.H)
	}
	for _, r := range res.Routes {
		for _, p := range r.Points {
			see(p.X, p.Y)
		}
		if r.Label != nil {
			see(r.Label.X, r.Label.Y)
			see(r.Label.X+r.Label.W, r.Label.Y+r.Label.H)
		}
	}
	dx, dy := margin-x0, margin-y0
	for _, b := range res.Boxes {
		b.Rect.X += dx
		b.Rect.Y += dy
	}
	for _, r := range res.Routes {
		for i := range r.Points {
			r.Points[i].X += dx
			r.Points[i].Y += dy
		}
		if r.Label != nil {
			r.Label.X += dx
			r.Label.Y += dy
		}
	}
	res.W, res.H = math.Ceil(x1-x0+2*margin), math.Ceil(y1-y0+2*margin)
}
