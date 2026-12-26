package layout

import (
	"fmt"
	"slices"

	"mermarch/internal/model"
)

// group puts each row and column rule in an unseen container, which the grid
// packer lines up. The returned function puts the tree back.
func group(d *model.Diagram) func() {
	var undo []func()
	for i, r := range d.Rules {
		var in []*model.Node
		up := r.Nodes[0].Parent
		for _, n := range r.Nodes {
			if slices.Contains(up.Children, n) { // `only` or `depth` may hide some
				in = append(in, n)
			}
		}
		if len(in) < 2 {
			continue
		}
		g := &model.Node{ID: fmt.Sprintf("%s#%d", up.ID, i), Parent: up, Group: true, Children: in, Layout: "grid", Cols: 1, Pos: r.Pos}
		if r.Row {
			g.Cols = len(in)
		}
		before := up.Children
		var kids []*model.Node
		for _, c := range before {
			if c == in[0] {
				kids = append(kids, g)
			} else if !slices.Contains(in, c) {
				kids = append(kids, c)
			}
		}
		up.Children = kids
		for _, n := range in {
			n.Parent = g
		}
		undo = append(undo, func() {
			up.Children = before
			for _, n := range in {
				n.Parent = up
			}
		})
	}
	return func() {
		for _, f := range slices.Backward(undo) {
			f()
		}
	}
}

// broken lists the rules a finished drawing doesn't follow.
func broken(d *model.Diagram, res *Result) []string {
	at := map[*model.Node]Rect{}
	for _, b := range res.Boxes {
		at[b.Node] = b.Rect
	}
	var out []string
	for _, r := range d.Rules {
		var prev *Rect
		for _, n := range r.Nodes {
			c, ok := at[n]
			if !ok {
				continue
			}
			if p := prev; p != nil {
				good := p.X+p.W <= c.X && p.Y < c.Y+c.H && c.Y < p.Y+p.H
				word := "row"
				if !r.Row {
					word, good = "column", p.Y+p.H <= c.Y && p.X < c.X+c.W && c.X < p.X+p.W
				}
				if !good {
					out = append(out, fmt.Sprintf("%s: this %s couldn't be kept, because lines join elements that aren't neighbours in it or reach inside them", r.Pos, word))
					break
				}
			}
			prev = &c
		}
	}
	return out
}
