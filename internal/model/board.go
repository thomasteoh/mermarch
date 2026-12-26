package model

import (
	"fmt"
	"slices"
	"strings"

	"mermarch/internal/syntax"
)

var lineNames = map[string]Line{"request": Request, "requests": Request, "data": Data, "access": Access, "operations": Operations}

// seat finds the column and band each element belongs in. A name says which of
// the two it is, so no name can be both.
func (d *Diagram) seat() error {
	for _, c := range d.Columns {
		if slices.Contains(d.Bands, c) {
			return fmt.Errorf("`%s` is both a column and a band", c)
		}
	}
	if d.View == "board" && len(d.Columns) == 0 {
		return fmt.Errorf("`view board` needs `columns`, such as `columns \"Sources\", \"Storage\", \"Reports\"`")
	}
	all := append(slices.Clone(d.Columns), d.Bands...)
	var err error
	lost := 0
	d.Root.Walk(func(n *Node) {
		n.Column, n.Band = -1, -1
		// Whatever an element doesn't say comes from its container.
		if p := n.Parent; p != nil && p.Parent != nil {
			n.Column, n.Band = p.Column, p.Band
		}
		cols, bands := 0, 0
		for _, a := range n.At {
			if i := slices.Index(d.Columns, a); i >= 0 {
				n.Column = i
				cols++
			} else if i := slices.Index(d.Bands, a); i >= 0 {
				n.Band = i
				bands++
			} else if err == nil {
				hint := closest(a, all)
				if hint != "" {
					hint = ", did you mean `" + hint + "`?"
				}
				err = syntax.Errorf(n.AtPos, "there's no column or band called `%s`%s", a, hint)
			}
		}
		if err == nil && (cols > 1 || bands > 1) {
			err = syntax.Errorf(n.AtPos, "`%s` can be in one column and one band", n.ID)
		}
		if len(n.Children) == 0 && n.Band < 0 {
			lost++
		}
	})
	if err != nil {
		return err
	}
	if len(d.Bands) == 0 {
		d.Root.Walk(func(n *Node) { n.Band = 0 })
	} else if lost > 0 && len(d.Columns) > 0 {
		other := len(d.Bands)
		d.Bands = append(d.Bands, "Other")
		d.Root.Walk(func(n *Node) {
			if n.Band < 0 {
				n.Band = other
			}
		})
		d.Warnings = append(d.Warnings, fmt.Sprintf("%d elements have no band, so they're under Other", lost))
	}
	return nil
}

// keepLines drops the line styles that aren't asked for, and any element whose
// every line went with them. Elements that never had a line stay.
func (d *Diagram) keepLines() {
	if len(d.Lines) == 0 {
		return
	}
	had, has := map[*Node]bool{}, map[*Node]bool{}
	mark := func(m map[*Node]bool, e *Edge) {
		for _, end := range []*Node{e.From, e.To} {
			for p := end; p != nil; p = p.Parent {
				m[p] = true
			}
			end.Walk(func(n *Node) { m[n] = true })
		}
	}
	var kept []*Edge
	for _, e := range d.Edges {
		mark(had, e)
		if slices.Contains(d.Lines, e.Line) {
			mark(has, e)
			kept = append(kept, e)
		}
	}
	d.Edges = kept
	var names []string
	var prune func(n *Node)
	prune = func(n *Node) {
		var kids []*Node
		for _, c := range n.Children {
			leaf := len(c.Children) == 0
			prune(c)
			if (leaf && had[c] && !has[c]) || (!leaf && len(c.Children) == 0) {
				if leaf {
					names = append(names, Plain(c.Label))
				}
				continue
			}
			kids = append(kids, c)
		}
		n.Children = kids
	}
	prune(d.Root)
	left := map[*Node]bool{}
	d.Root.Walk(func(n *Node) { left[n] = true })
	for i := range d.Rules {
		d.Rules[i].Nodes = slices.DeleteFunc(slices.Clone(d.Rules[i].Nodes), func(n *Node) bool { return !left[n] })
	}
	d.Rules = slices.DeleteFunc(d.Rules, func(r Rule) bool { return len(r.Nodes) < 2 })
	if len(names) > 0 {
		d.Notes = append(d.Notes, "`lines` leaves out "+strings.Join(names, ", "))
	}
}
