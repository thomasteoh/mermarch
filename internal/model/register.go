package model

import (
	"fmt"
	"slices"
	"strings"
)

// Tables lists what Register can write.
var Tables = []string{"glossary", "entities", "columns", "metrics"}

// Register writes the model's meaning as Markdown tables, for a document.
func (d *Diagram) Register(table string) string {
	var b strings.Builder
	cell := func(s string) string {
		if s = strings.Join(strings.Fields(s), " "); s == "" {
			return "-"
		}
		return strings.NewReplacer("|", "\\|", "<", "\\<", "*", "\\*", "_", "\\_", "`", "\\`", "[", "\\[", "$", "\\$", "@", "\\@").Replace(s)
	}
	code := func(s string) string {
		if s == "" {
			return "-"
		}
		fence := "`"
		for strings.Contains(s, fence) {
			fence += "`"
		}
		pad := ""
		if len(fence) > 1 {
			pad = " "
		}
		return fence + pad + strings.ReplaceAll(s, "|", "\\|") + pad + fence
	}
	rows := func(head ...string) func(...string) {
		fmt.Fprintf(&b, "| %s |\n|%s\n", strings.Join(head, " | "), strings.Repeat("---|", len(head)))
		return func(c ...string) { fmt.Fprintf(&b, "| %s |\n", strings.Join(c, " | ")) }
	}
	label := func(name string) string {
		if t := d.Term(name); t != nil {
			return t.Label
		}
		return ""
	}
	switch table {
	case "glossary":
		row := rows("Term", "Meaning", "Owner", "Also called", "Held in", "Metrics")
		for _, t := range d.Terms {
			var held, metrics []string
			d.Root.Walk(func(n *Node) {
				for _, f := range n.Fields {
					if f.Term == t.Name {
						held = append(held, code(n.Name+"."+f.Name))
					}
				}
			})
			for _, m := range d.Metrics() {
				if x := cell(Plain(m.Label)); m.Term == t.Name && !slices.Contains(metrics, x) {
					metrics = append(metrics, x)
				}
			}
			dash := func(s []string) string {
				if len(s) == 0 {
					return "-"
				}
				return strings.Join(s, ", ")
			}
			row(cell(t.Label), cell(t.Means), cell(t.Owner), cell(strings.Join(t.Also, ", ")), dash(held), dash(metrics))
		}
	case "entities":
		row := rows("Entity", "Meaning", "Key", "Owner")
		for _, e := range d.Entities {
			row(cell(e.Label), cell(e.Means), code(strings.Join(e.Key, ", ")), cell(e.Owner))
		}
	case "columns":
		row := rows("Dataset", "Column", "Type", "Unit", "Meaning")
		d.Root.Walk(func(n *Node) {
			for _, f := range n.Fields {
				means := label(f.Term)
				if e := d.entity(f.Entity); e != nil {
					means = "Identifies " + e.Label
				}
				if len(f.Values) > 0 {
					means = strings.TrimPrefix(means+". One of "+strings.Join(f.Values, ", "), ". ")
				}
				if f.Null != "" {
					means = strings.TrimPrefix(means+". Empty means "+f.Null, ". ")
				}
				row(cell(Plain(n.Label)), code(f.Name), code(f.Type), cell(f.Unit), cell(means))
			}
		})
	case "metrics":
		row := rows("Metric", "Term", "Formula", "Unit", "Built from")
		feeds := d.feeds()
		for _, m := range d.Metrics() {
			var from []string
			for _, n := range feeds[m] {
				from = append(from, Plain(n.Label))
			}
			row(cell(Plain(m.Label)), cell(label(m.Term)), code(m.Formula), cell(m.Unit), cell(strings.Join(from, ", ")))
		}
	}
	return b.String()
}
