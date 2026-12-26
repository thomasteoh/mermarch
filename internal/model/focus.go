package model

import "fmt"

// Focus redraws the system from one element's point of view. What leads to it
// sits on one side and what follows from it on the other, up to a number of
// steps. Containers can be the focus too, and are treated as one element.
func (d *Diagram) Focus(root *Node, hops int) *Diagram {
	if hops < 1 {
		hops = 3
	}
	inside := map[*Node]bool{}
	for _, n := range root.Leaves() {
		inside[n] = true
	}
	stand := func(n *Node) *Node {
		if inside[n] {
			return root
		}
		return n
	}
	links := d.Links()
	next, prev := map[*Node][]*Node{}, map[*Node][]*Node{}
	join := func(a, b *Node) {
		next[a] = append(next[a], b)
		prev[b] = append(prev[b], a)
	}
	for _, e := range links {
		a, b := stand(e.From), stand(e.To)
		if a == b {
			continue
		}
		join(a, b)
		if e.Both {
			join(b, a)
		}
	}
	walk := func(m map[*Node][]*Node) map[*Node]int {
		dist, queue := map[*Node]int{root: 0}, []*Node{root}
		for len(queue) > 0 {
			n := queue[0]
			queue = queue[1:]
			if dist[n] == hops {
				continue
			}
			for _, x := range m[n] {
				if _, ok := dist[x]; !ok {
					dist[x] = dist[n] + 1
					queue = append(queue, x)
				}
			}
		}
		return dist
	}
	up, down := walk(prev), walk(next)

	out := &Diagram{Root: &Node{}, Title: d.Title, Direction: d.Direction, Theme: d.Theme, ThemeDir: d.ThemeDir, themePos: d.themePos, settings: d.settings, root: d.root, Refs: d.Refs, Labels: d.Labels, Show: d.Show, Terms: d.Terms, Entities: d.Entities,
		View: "focus", FocusID: root.ID, Warnings: d.Warnings}
	if out.Direction == "" {
		out.Direction = "right"
	}
	made := map[*Node]*Node{}
	add := func(n *Node) {
		_, u := up[n]
		_, w := down[n]
		if made[n] != nil || (!u && !w) {
			return
		}
		c := *n
		c.Parent, c.Children, c.Layout, c.Root = out.Root, nil, "", n == root
		if n == root && len(n.Children) > 0 && c.Detail == "" {
			c.Detail = fmt.Sprintf("%d elements inside", len(inside))
		}
		// Say how much is out of sight, so the edge of the view isn't
		// mistaken for the edge of the system.
		more := map[*Node]bool{}
		if u {
			for _, x := range prev[n] {
				if _, ok := up[x]; !ok {
					more[x] = true
				}
			}
		}
		if w {
			for _, x := range next[n] {
				if _, ok := down[x]; !ok {
					more[x] = true
				}
			}
		}
		if len(more) > 0 {
			c.Detail = fmt.Sprintf("+%d further on", len(more))
		}
		made[n] = &c
		out.Root.Children = append(out.Root.Children, &c)
	}
	d.Root.Walk(func(n *Node) {
		if n == root || (len(n.Children) == 0 && !inside[n]) {
			add(n)
		}
	})
	type key struct {
		a, b *Node
		l    Line
	}
	seen := map[key]bool{}
	for _, e := range links {
		a, b := stand(e.From), stand(e.To)
		if a == b || made[a] == nil || made[b] == nil || seen[key{a, b, e.Line}] {
			continue
		}
		// Keep lines that lie on a path to or from the focus.
		on := func(m map[*Node]int) bool { _, x := m[a]; _, y := m[b]; return x && y }
		if !on(up) && !on(down) {
			continue
		}
		seen[key{a, b, e.Line}] = true
		c := *e
		c.From, c.To = made[a], made[b]
		out.Edges = append(out.Edges, &c)
	}
	return out
}
