package model

import (
	"fmt"
	"slices"
	"strings"

	"mermarch/internal/syntax"
)

// Field is a column of a dataset, with what its values mean.
type Field struct {
	Name, Type string
	Unit       string // such as AUD or kWh
	Term       string // the business term it holds
	Entity     string // the entity it identifies
	Null       string // what an empty value means
	Values     []string
	Key        bool
	Balance    bool // a level at a point in time, so it can't be added up over time
	pos        syntax.Pos
}

// Term is an agreed business word.
type Term struct {
	Name, Label, Means, Owner string
	Also                      []string
	pos                       syntax.Pos
}

// Entity is a thing the business counts, whichever tables hold it.
type Entity struct {
	Name, Label, Means, Owner string
	Key                       []string
	pos                       syntax.Pos
}

// Finding is something wrong with the meaning of a model. Only certain faults
// are fatal. The rest are gaps.
type Finding struct {
	Text  string
	Fatal bool
}

// meaning reads term, entity, grain and what a metric sets. It reports whether the
// setting was one of them.
func (ev *evaluator) meaning(s *syntax.Setting, n *Node, w []string, vars env, dir string) (bool, error) {
	d := ev.d
	switch s.Name {
	case "grain":
		if n.Parent == nil || s.Body != nil || len(w) == 0 {
			return true, syntax.Errorf(s.Pos, "`grain` goes inside a dataset and lists what makes a row unique, such as `grain customer, invoice_date`")
		}
		n.Grain, n.grainPos = w, s.Pos
		return true, nil
	case "formula", "means", "unit":
		if n.Parent == nil || s.Body != nil || len(w) != 1 || w[0] == "" {
			return true, syntax.Errorf(s.Pos, "`%s` goes inside an element and takes one value, such as `%s`", s.Name,
				map[string]string{"formula": "formula \"sum(net_amount)\"", "means": "means net_revenue", "unit": "unit AUD"}[s.Name])
		}
		switch s.Name {
		case "formula":
			n.Formula = strings.Join(strings.Fields(w[0]), " ")
		case "means":
			n.Term, n.termPos = w[0], s.Pos
		case "unit":
			n.Unit = w[0]
		}
		return true, nil
	case "term", "entity":
		if n.Parent != nil {
			return true, syntax.Errorf(s.Pos, "`%s` belongs at the top level", s.Name)
		}
	default:
		return false, nil
	}
	if len(w) == 0 || len(w) > 2 {
		return true, syntax.Errorf(s.Pos, "write `%s name \"Label\" { ... }`", s.Name)
	}
	label := w[0]
	if len(w) == 2 {
		label = w[1]
	}
	allowed := map[string][]string{"term": {"means", "owner", "also"}, "entity": {"means", "owner", "key"}}[s.Name]
	got := map[string][]string{}
	for _, b := range s.Body {
		x, ok := b.(*syntax.Setting)
		if !ok || !slices.Contains(allowed, x.Name) {
			return true, syntax.Errorf(s.Pos, "`%s` can set %s", s.Name, strings.Join(allowed, ", "))
		}
		v, err := words(x, vars)
		if err != nil {
			return true, err
		}
		if x.Name != "also" && x.Name != "key" && len(v) != 1 {
			return true, syntax.Errorf(x.Pos, "`%s` takes one value, put it in quotes", x.Name)
		}
		got[x.Name] = v
	}
	first := func(k string) string { return strings.Join(got[k], " ") }
	if s.Name == "term" {
		for _, t := range d.Terms {
			if t.Name == w[0] {
				return true, syntax.Errorf(s.Pos, "the term `%s` is already defined at %s", w[0], t.pos)
			}
		}
		d.Terms = append(d.Terms, Term{w[0], label, first("means"), first("owner"), got["also"], s.Pos})
		return true, nil
	}
	for _, e := range d.Entities {
		if e.Name == w[0] {
			return true, syntax.Errorf(s.Pos, "the entity `%s` is already defined at %s", w[0], e.pos)
		}
	}
	d.Entities = append(d.Entities, Entity{w[0], label, first("means"), first("owner"), got["key"], s.Pos})
	return true, nil
}

func (ev *evaluator) field(s *syntax.Field, n *Node, vars env) error {
	if n.Parent == nil {
		return syntax.Errorf(s.Pos, "the column `%s` needs to be inside a dataset", s.Name)
	}
	if old := n.Field(s.Name); old != nil {
		return syntax.Errorf(s.Pos, "`%s` already has a column called `%s`", n.ID, s.Name)
	}
	f := Field{Name: s.Name, Type: s.Type, Key: s.Key, Entity: s.Entity, pos: s.Pos}
	for _, b := range s.Body {
		x, ok := b.(*syntax.Setting)
		if !ok {
			return syntax.Errorf(s.Pos, "a column holds only settings such as `unit AUD`")
		}
		v, err := words(x, vars)
		if err != nil {
			return err
		}
		if x.Name != "values" && len(v) != 1 {
			return syntax.Errorf(x.Pos, "`%s` takes one value", x.Name)
		}
		switch x.Name {
		case "unit":
			f.Unit = v[0]
		case "means":
			f.Term = v[0]
		case "null":
			f.Null = v[0]
		case "values":
			f.Values = v
		case "balance":
			if v[0] != "yes" && v[0] != "no" {
				return syntax.Errorf(x.Pos, "`balance` can be yes or no")
			}
			f.Balance = v[0] == "yes"
		default:
			return syntax.Errorf(x.Pos, "a column can set unit, means, null, values, balance, not `%s`", x.Name)
		}
	}
	n.Fields = append(n.Fields, f)
	return nil
}

// Field finds a column by name, ignoring case as databases do.
func (n *Node) Field(name string) *Field {
	for i := range n.Fields {
		if strings.EqualFold(n.Fields[i].Name, name) {
			return &n.Fields[i]
		}
	}
	return nil
}

func (d *Diagram) Term(name string) *Term {
	for i := range d.Terms {
		if d.Terms[i].Name == name {
			return &d.Terms[i]
		}
	}
	return nil
}

func (d *Diagram) entity(name string) *Entity {
	for i := range d.Entities {
		if d.Entities[i].Name == name {
			return &d.Entities[i]
		}
	}
	return nil
}

// checkNames makes sure columns and grains point at things that exist.
func (d *Diagram) checkNames() error {
	var terms, entities []string
	for _, t := range d.Terms {
		terms = append(terms, t.Name)
	}
	for _, e := range d.Entities {
		entities = append(entities, e.Name)
	}
	hint := func(name string, all []string) string {
		if h := closest(name, all); h != "" {
			return ", did you mean `" + h + "`?"
		}
		return ""
	}
	var bad error
	d.Root.Walk(func(n *Node) {
		if bad != nil {
			return
		}
		if n.Term != "" && d.Term(n.Term) == nil {
			bad = syntax.Errorf(n.termPos, "there's no term called `%s`%s", n.Term, hint(n.Term, terms))
			return
		}
		var names []string
		for _, f := range n.Fields {
			names = append(names, f.Name)
			if f.Term != "" && d.Term(f.Term) == nil {
				bad = syntax.Errorf(f.pos, "there's no term called `%s`%s", f.Term, hint(f.Term, terms))
			} else if f.Entity != "" && d.entity(f.Entity) == nil {
				bad = syntax.Errorf(f.pos, "there's no entity called `%s`%s", f.Entity, hint(f.Entity, entities))
			}
		}
		for _, g := range n.Grain {
			if bad == nil && len(n.Fields) > 0 && len(n.grainFields(g)) == 0 {
				bad = syntax.Errorf(n.grainPos, "`%s` has no column or entity called `%s`%s", n.ID, g, hint(g, names))
			}
		}
	})
	return bad
}

// grainFields turns part of a grain into columns. An entity stands for the
// column that identifies it.
func (n *Node) grainFields(g string) []string {
	if f := n.Field(g); f != nil {
		return []string{strings.ToLower(f.Name)}
	}
	for _, f := range n.Fields {
		if f.Entity == g {
			return []string{strings.ToLower(f.Name)}
		}
	}
	return nil
}

// Review looks for metrics and columns whose meanings clash. It says nothing
// about a formula it can't follow.
func (d *Diagram) Review() []Finding {
	var out []Finding
	say := func(fatal bool, f string, a ...any) { out = append(out, Finding{fmt.Sprintf(f, a...), fatal}) }
	for _, t := range d.Terms {
		if t.Owner == "" {
			say(false, "%s: the term `%s` has no owner", t.pos, t.Name)
		}
		if t.Means == "" {
			say(false, "%s: the term `%s` has no definition", t.pos, t.Name)
		}
	}
	type claim struct {
		n *Node
		f *formula
	}
	first, feeds := map[string]claim{}, d.feeds()
	for _, m := range d.Metrics() {
		f := d.read(m, feeds[m])
		for _, x := range f.missing {
			say(false, "%s: `%s` uses `%s`, which nothing feeding it has", m.Pos, m.ID, x)
		}
		for _, x := range f.mixed {
			say(true, "%s: `%s` adds %s", m.Pos, m.ID, x)
		}
		for _, x := range f.balances {
			say(true, "%s: `%s` sums `%s`, which is a balance, so it's wrong over more than one date", m.Pos, m.ID, x)
		}
		if f.unit != "" && m.Unit != "" && len(f.mixed) == 0 && !strings.EqualFold(f.unit, m.Unit) {
			say(true, "%s: `%s` is in %s, but its formula gives %s", m.Pos, m.ID, m.Unit, f.unit)
		}
		if m.Term == "" {
			if len(d.Terms) > 0 {
				say(false, "%s: the metric `%s` has no term, add one with `means`", m.Pos, m.ID)
			}
			continue
		}
		if a, ok := first[m.Term]; !ok {
			first[m.Term] = claim{m, f}
		} else if a.f.text != f.text {
			say(true, "%s: `%s` and `%s` both mean `%s` but use different formulas: %s | %s", m.Pos, a.n.ID, m.ID, m.Term, a.n.Formula, m.Formula)
		}
	}
	return out
}

// EntityLabel is an entity's readable name.
func (d *Diagram) EntityLabel(name string) string {
	if e := d.entity(name); e != nil {
		return e.Label
	}
	return name
}
