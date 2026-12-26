package render

import (
	"fmt"
	"strings"

	"mermarch/internal/layout"
	"mermarch/internal/model"
)

// Mermaid writes the diagram as a flowchart. Vendor icons and grid layout have
// no equivalent there. Structure, labels, line styles and colours carry over.
func Mermaid(d *model.Diagram, dir string, t Theme) string {
	var b strings.Builder
	q := func(s string) string {
		s = strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "#quot;", "`", "#96;").Replace(s)
		// Mermaid reads a leading "1." or "-" as a Markdown list.
		if len(s) > 1 && (strings.HasPrefix(s, "- ") || strings.HasPrefix(s, "* ")) {
			s = "#" + fmt.Sprint(int(s[0])) + ";" + s[1:]
		} else if i := strings.Index(s, ". "); i > 0 && strings.Trim(s[:i], "0123456789") == "" {
			s = s[:i] + "#46; " + s[i+2:]
		}
		return s
	}
	flow := "LR"
	if dir == "down" {
		flow = "TB"
	}
	fmt.Fprintf(&b, "%%%%{init: {\"theme\": \"base\", \"themeVariables\": {\"primaryColor\": \"%s\", \"primaryTextColor\": \"%s\", \"primaryBorderColor\": \"%s\", \"lineColor\": \"%s\", \"clusterBkg\": \"%s\", \"clusterBorder\": \"%s\", \"edgeLabelBackground\": \"%s\"}}}%%%%\n",
		t.Card, t.Ink, t.Border, t.Request, t.Surfaces[0], t.Border, t.Paper)
	fmt.Fprintf(&b, "flowchart %s\n", flow)
	if d.Title != "" {
		fmt.Fprintf(&b, "  accTitle: %s\n", strings.Join(strings.Fields(d.Title), " "))
	}
	ids := map[*model.Node]string{}
	d.Root.Walk(func(n *model.Node) { ids[n] = fmt.Sprintf("n%d", len(ids)+1) })
	var write func(p *model.Node, pad string)
	write = func(p *model.Node, pad string) {
		for _, n := range p.Children {
			label := q(noted(n.Label))
			for _, s := range []string{n.Meta, n.Detail} {
				if s != "" && !(s == n.Meta && n.Hides("meta")) && !(s == n.Detail && n.Hides("detail")) {
					label += "<br/>" + q(noted(s))
				}
			}
			for _, r := range layout.List(d, n) {
				label += "<br/>" + q(strings.TrimSuffix(r.Left+": "+r.Right, ": "))
			}
			if len(n.Children) > 0 {
				fmt.Fprintf(&b, "%ssubgraph %s[\"%s\"]\n", pad, ids[n], label)
				write(n, pad+"  ")
				fmt.Fprintf(&b, "%send\n", pad)
				continue
			}
			l, r := "[", "]"
			switch model.Kinds[n.Kind].Glyph {
			case "database", "storage":
				l, r = "[(", ")]"
			case "person":
				l, r = "([", "])"
			case "queue":
				l, r = "[[", "]]"
			}
			switch n.Style.Shape {
			case "cylinder":
				l, r = "[(", ")]"
			case "round":
				l, r = "([", "])"
			case "cut":
				l, r = "{{", "}}"
			case "box", "fold":
				l, r = "[", "]"
			}
			fmt.Fprintf(&b, "%s%s%s\"%s\"%s\n", pad, ids[n], l, label, r)
		}
	}
	write(d.Root, "  ")
	// An invisible link is the nearest Mermaid has to a row or column.
	joined, unseen := map[[2]*model.Node]bool{}, 0
	for _, e := range d.Edges {
		joined[[2]*model.Node{e.From, e.To}], joined[[2]*model.Node{e.To, e.From}] = true, true
	}
	for _, r := range d.Rules {
		for i := 1; i < len(r.Nodes) && r.Row == (flow == "LR"); i++ {
			p, q := r.Nodes[i-1], r.Nodes[i]
			if ids[p] != "" && ids[q] != "" && !joined[[2]*model.Node{p, q}] {
				fmt.Fprintf(&b, "  %s ~~~ %s\n", ids[p], ids[q])
				unseen++
			}
		}
	}
	d.Root.Walk(func(n *model.Node) {
		s := n.Style
		if s.Ink == "" || len(n.Children) > 0 && s.Fill == "" || (s.Fill == t.Card && s.Border == t.Border && s.Ink == t.Ink) {
			return
		}
		fill := s.Fill
		if fill == "" {
			fill = "transparent"
		}
		fmt.Fprintf(&b, "  style %s fill:%s,stroke:%s,color:%s\n", ids[n], fill, s.Border, s.Ink)
	})
	urls := map[string]string{}
	for _, r := range d.Cited() {
		urls[r.Mark] = r.URL
		fmt.Fprintf(&b, "  %%%% %s: %s\n", r.Mark, strings.TrimSpace(model.Plain(r.Text)+" "+r.URL))
	}
	d.Root.Walk(func(n *model.Node) {
		for _, m := range model.Marks(n.Label) { // Mermaid allows one link each
			if urls[m] != "" {
				fmt.Fprintf(&b, "  click %s \"%s\"\n", ids[n], urls[m])
				break
			}
		}
	})
	styles := map[model.Line][]string{}
	for i, e := range d.Edges {
		// Mermaid has arrow, circle and cross endings. Others become arrows.
		end := func(shape, arrow string) string {
			switch shape {
			case "none", "":
				return ""
			case "circle":
				return "o"
			case "bar":
				return "x"
			}
			return arrow
		}
		head, tail := end(e.Head, ">"), end(e.Tail, "<")
		body := "--"
		switch e.Line {
		case model.Data:
			body = "=="
		case model.Access, model.Operations:
			body = "-.-"
		}
		if head == "" && body != "-.-" {
			head = body[:1]
		}
		if head == "" {
			tail = "" // a line can't have a tail alone
		}
		arrow := tail + body + head
		label := ""
		if e.Label != "" {
			label = `|"` + q(noted(e.Label)) + `"|`
		}
		fmt.Fprintf(&b, "  %s %s%s %s\n", ids[e.From], arrow, label, ids[e.To])
		styles[e.Line] = append(styles[e.Line], fmt.Sprint(i+unseen))
	}
	for _, l := range allLines {
		if len(styles[l]) > 0 && l != model.Request {
			fmt.Fprintf(&b, "  linkStyle %s stroke:%s\n", strings.Join(styles[l], ","), lineColour(t, l))
		}
	}
	return b.String()
}

// noted is a label's plain text, with reference letters in brackets.
func noted(s string) string {
	if m := model.Marks(s); len(m) > 0 {
		return model.Plain(s) + " [" + strings.Join(m, ", ") + "]"
	}
	return model.Plain(s)
}
