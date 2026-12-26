// Package model evaluates statements into one graph of elements and relations.
package model

import (
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"

	"mermarch/internal/syntax"
)

type Node struct {
	ID, Name, Kind      string
	Label, Detail, Meta string
	Icon, Tone, Status  string
	Tip                 string // shown on hover
	Fields              []Field
	Grain               []string
	Formula, Term, Unit string // what a metric calculates, means and is measured in
	termPos             syntax.Pos
	grainPos            syntax.Pos
	Layout              string // "", grid or flow
	Domain, Owner       string // inherited by everything inside
	Layer               string
	Tags                []string
	At                  []string // names of a board column, a band or both
	Column, Band        int      // places on a board, -1 for a column left open
	AtPos               syntax.Pos
	Cols                int
	Parent              *Node
	Children            []*Node
	Pos                 syntax.Pos
	Hidden              int  // elements folded away by depth
	Root                bool // the element a focus view is built around
	Group               bool // an unseen container that holds a row or column
	Ruled               syntax.Pos
	refs                []string // names of references, marked after the label
	Style               Style    // settled by Dress
	own                 Style    // look and shape set on the element itself
}

func (n *Node) Find(name string) *Node {
	for _, c := range n.Children {
		if c.Name == name {
			return c
		}
	}
	return nil
}

// Within reports whether n is a or sits inside it.
func (n *Node) Within(a *Node) bool {
	for ; n != nil; n = n.Parent {
		if n == a {
			return true
		}
	}
	return false
}

func (n *Node) Walk(f func(*Node)) {
	for _, c := range n.Children {
		f(c)
		c.Walk(f)
	}
}

type Edge struct {
	From, To *Node
	Line     Line
	Label    string
	Pos      syntax.Pos
	Count    int
	Head     string // shape at the far end, see Shapes
	Tail     string
	Both     bool // traces run either way
	Tip      string
	Weight   int     // 1 to 5, how much it matters. 0 when not given
	Volume   float64 // how much moves along it. 0 when not given
	Unit     string
}

// Shapes are the line endings on offer.
var Shapes = []string{"none", "arrow", "open", "hollow", "diamond", "circle", "bar", "many"}

// Heads is the usual ending for each line style.
var Heads = map[Line]string{Request: "arrow", Data: "arrow", Access: "open", Operations: "hollow"}

// Rule keeps siblings in a row or a column, in order.
type Rule struct {
	Row   bool
	Nodes []*Node
	Pos   syntax.Pos
}

type Diagram struct {
	Rules     []Rule
	Root      *Node
	Edges     []*Edge
	Title     string
	Direction string // "", right or down
	Theme     string
	ThemeDir  string
	Labels    string // "", inline or numbered
	View      string // "", flow, layers, map or board
	Columns   []string
	Bands     []string
	Screen    bool    // sized for a wide screen, not a page
	Lines     []Line  // line styles to show, all when empty
	MinText   float64 // smallest title on paper that check accepts, in points
	Warnings  []string
	Notes     []string // what a view leaves out on purpose

	Terms    []Term
	Entities []Entity

	Compact bool
	Show    []string // what cards list: columns, keys, formulas
	Refs    []Ref    // sources, in the order of their letters
	Keys    []Key    // styles the legend explains

	settings []setting
	themePos syntax.Pos
	root     string

	only  []syntax.Ref
	depth int
	focus *syntax.Ref
	hops  int

	FocusID string
}

type setting struct {
	s   *syntax.Setting
	env env
	dir string
}

type value struct {
	s    string
	list []value
	rec  map[string]value
}

type env map[string]value

type pending struct {
	e     *syntax.Edge
	scope *Node
	env   env
}

type placing struct {
	r     *syntax.Rule
	scope *Node
	env   env
}

type evaluator struct {
	refs     refs
	rules    []placing
	d        *Diagram
	edges    []pending
	loaded   map[string]bool
	root     string
	elements int
}

const maxElements = 20000

// Load evaluates source and applies the depth it asks for.
func Load(name, src, dir string) (*Diagram, error) { return LoadDepth(name, src, dir, -1) }

// LoadDepth is Load with a chosen depth, where 0 shows everything and -1 keeps
// what the source says. Includes are resolved against dir and can't leave it.
func LoadDepth(name, src, dir string, depth int) (*Diagram, error) {
	stmts, err := syntax.Parse(name, src)
	if err != nil {
		return nil, err
	}
	root, err := filepath.Abs(dir)
	if err != nil {
		return nil, err
	}
	if root, err = filepath.EvalSymlinks(root); err != nil {
		return nil, err
	}
	ev := &evaluator{d: &Diagram{Root: &Node{}, root: root}, loaded: map[string]bool{}, root: root}
	if err := ev.run(stmts, ev.d.Root, env{}, root); err != nil {
		return nil, err
	}
	for _, p := range ev.edges {
		if err := ev.connect(p); err != nil {
			return nil, err
		}
	}
	if ev.d.Refs, err = ev.refs.settle(); err != nil {
		return nil, err
	}
	for _, p := range ev.rules {
		if err := ev.place(p); err != nil {
			return nil, err
		}
	}
	if err := ev.d.checkVolumes(); err != nil {
		return nil, err
	}
	if err := ev.d.checkNames(); err != nil {
		return nil, err
	}
	if len(ev.d.Root.Children) == 0 && len(ev.d.Terms) == 0 {
		return nil, fmt.Errorf("%s: nothing to draw", name)
	}
	if depth >= 0 {
		ev.d.depth = depth
	}
	inherit(ev.d.Root)
	ev.d.Root.Walk(func(n *Node) {
		for _, k := range n.refs {
			n.Label += ev.refs.cite(k, n.Pos)
		}
	})
	if err := ev.d.seat(); err != nil {
		return nil, err
	}
	if depth < 0 {
		ev.d.keepLines()
	}
	if ev.d.focus != nil {
		n, err := ev.resolve(*ev.d.focus, ev.d.Root, env{}, false)
		if err != nil {
			return nil, err
		}
		if ev.d.FocusID = n.ID; ev.d.View == "" {
			ev.d.View = "focus"
		}
		if ev.d.View == "focus" && depth < 0 {
			return ev.d.Focus(n, ev.d.hops), nil
		}
	} else if ev.d.View == "focus" {
		return nil, fmt.Errorf("%s: `view focus` needs `focus` and the name of an element", name)
	}
	if err := ev.view(); err != nil {
		return nil, err
	}
	return ev.d, nil
}

// inherit passes domain and owner down. With no domain set, the outermost
// container stands in for one.
func inherit(p *Node) {
	for _, n := range p.Children {
		if n.Domain == "" {
			n.Domain = p.Domain
		}
		if n.Domain == "" && p.Parent == nil && len(n.Children) > 0 {
			n.Domain = Plain(n.Label)
		}
		if n.Owner == "" {
			n.Owner = p.Owner
		}
		if len(n.At) == 0 {
			n.At, n.AtPos = p.At, p.AtPos
		}
		if n.Layer == "" {
			n.Layer = LayerOf(n.Kind)
		}
		inherit(n)
	}
}

// Depth is how many levels the source asks to show, 0 for all.
func (d *Diagram) Depth() int { return d.depth }

// Leaves lists the elements with nothing inside them, n included.
func (n *Node) Leaves() []*Node {
	if len(n.Children) == 0 {
		return []*Node{n}
	}
	var out []*Node
	for _, c := range n.Children {
		out = append(out, c.Leaves()...)
	}
	return out
}

// Links spreads relations on a container across everything inside it.
func (d *Diagram) Links() []*Edge {
	type key struct {
		a, b *Node
		l    Line
	}
	seen := map[key]bool{}
	var out []*Edge
	for _, e := range d.Edges {
		for _, a := range e.From.Leaves() {
			for _, b := range e.To.Leaves() {
				if k := (key{a, b, e.Line}); !seen[k] {
					seen[k] = true
					out = append(out, &Edge{From: a, To: b, Line: e.Line, Label: e.Label, Pos: e.Pos, Count: 1, Head: e.Head, Tail: e.Tail, Both: e.Both, Tip: e.Tip, Weight: e.Weight, Volume: e.Volume, Unit: e.Unit})
				}
			}
		}
	}
	return out
}

var hole = regexp.MustCompile(`\{([A-Za-z_][\w.]*)\}`)

func eval(e syntax.Expr, vars env) (value, error) {
	switch {
	case e.Str != nil:
		var bad error
		s := outsideMaths(*e.Str, func(part string) string {
			return hole.ReplaceAllStringFunc(part, func(m string) string {
				v, ok := lookup(strings.Split(m[1:len(m)-1], "."), vars)
				if !ok {
					bad = syntax.Errorf(e.Pos, "`%s` isn't defined here", m[1:len(m)-1])
				}
				return v.s
			})
		})
		return value{s: s}, bad
	case e.IsList:
		v := value{list: []value{}}
		for _, x := range e.List {
			i, err := eval(x, vars)
			if err != nil {
				return v, err
			}
			v.list = append(v.list, i)
		}
		return v, nil
	case e.Record != nil:
		v := value{rec: map[string]value{}}
		for k, x := range e.Record {
			i, err := eval(x, vars)
			if err != nil {
				return v, err
			}
			v.rec[k] = i
		}
		return v, nil
	}
	if v, ok := lookup(e.Path, vars); ok {
		return v, nil
	}
	if _, ok := vars[e.Path[0]]; ok {
		return value{}, syntax.Errorf(e.Pos, "`%s` has no field `%s`", e.Path[0], strings.Join(e.Path[1:], "."))
	}
	return value{s: strings.Join(e.Path, ".")}, nil
}

// rich reads a label, with its Markdown and maths.
func (ev *evaluator) rich(e syntax.Expr, vars env) (string, error) {
	s, err := text(e, vars)
	if err != nil {
		return "", err
	}
	if s, err = richText(s, func(k string) string { return ev.refs.cite(k, e.Pos) }); err != nil {
		return "", syntax.Errorf(e.Pos, "%s", err)
	}
	return s, nil
}

func lookup(path []string, vars env) (value, bool) {
	v, ok := vars[path[0]]
	for _, p := range path[1:] {
		if !ok {
			break
		}
		v, ok = v.rec[p]
	}
	return v, ok
}

func text(e syntax.Expr, vars env) (string, error) {
	v, err := eval(e, vars)
	if err == nil && (v.list != nil || v.rec != nil) {
		err = syntax.Errorf(e.Pos, "expected text here, found a list or record")
	}
	return v.s, err
}

func segName(s syntax.Seg, vars env) (string, error) {
	if len(s.Index) == 0 {
		return s.Name, nil
	}
	var keys []string
	for _, e := range s.Index {
		k, err := text(e, vars)
		if err != nil {
			return "", err
		}
		keys = append(keys, k)
	}
	return s.Name + "[" + strings.Join(keys, ",") + "]", nil
}

func (ev *evaluator) run(stmts []syntax.Stmt, scope *Node, vars env, dir string) error {
	vars = maps.Clone(vars)
	for _, s := range stmts {
		if l, ok := s.(*syntax.Let); ok {
			if _, dup := vars[l.Name]; dup {
				return syntax.Errorf(l.Pos, "`%s` already has a value", l.Name)
			}
			v, err := eval(l.Val, vars)
			if err != nil {
				return err
			}
			vars[l.Name] = v
		}
	}
	for _, s := range stmts {
		switch s := s.(type) {
		case *syntax.Decl:
			if err := ev.declare(s, scope, vars, dir); err != nil {
				return err
			}
		case *syntax.Edge:
			ev.edges = append(ev.edges, pending{s, scope, vars})
		case *syntax.Rule:
			ev.rules = append(ev.rules, placing{s, scope, vars})
		case *syntax.Prop:
			if err := ev.prop(s, scope, vars); err != nil {
				return err
			}
		case *syntax.Setting:
			if err := ev.setting(s, scope, vars, dir); err != nil {
				return err
			}
		case *syntax.Field:
			if err := ev.field(s, scope, vars); err != nil {
				return err
			}
		case *syntax.For:
			v, err := eval(s.In, vars)
			if err != nil {
				return err
			}
			if v.list == nil {
				return syntax.Errorf(s.Pos, "`for` needs a list to loop over")
			}
			if _, dup := vars[s.Var]; dup {
				return syntax.Errorf(s.Pos, "`%s` already has a value", s.Var)
			}
			for _, item := range v.list {
				inner := maps.Clone(vars)
				inner[s.Var] = item
				if err := ev.run(s.Body, scope, inner, dir); err != nil {
					return err
				}
			}
		case *syntax.If:
			l, err := text(s.L, vars)
			if err != nil {
				return err
			}
			r, err := text(s.R, vars)
			if err != nil {
				return err
			}
			if (l == r) != s.Not {
				if err := ev.run(s.Body, scope, vars, dir); err != nil {
					return err
				}
			}
		case *syntax.Include:
			if err := ev.include(s, scope, dir); err != nil {
				return err
			}
		}
	}
	return nil
}

// setting keeps theme and style lines for Dress. Inside an element, `style`
// names the styles it uses.
func (ev *evaluator) setting(s *syntax.Setting, n *Node, vars env, dir string) error {
	w, err := words(s, vars)
	if err != nil {
		return err
	}
	if s.Name == "ref" {
		if n.Parent == nil {
			return ev.refs.define(s, w)
		}
		if s.Body != nil {
			return syntax.Errorf(s.Pos, "`ref` in an element takes names, such as `ref runbook, policy`")
		}
		for _, k := range w {
			if strings.ContainsAny(k, " /") {
				return syntax.Errorf(s.Pos, "define the source once at the top level with `ref name \"...\"`, then use its name here")
			}
			ev.refs.cite(k, s.Pos)
			n.refs = append(n.refs, k)
		}
		return nil
	}
	if meant, err := ev.meaning(s, n, w, vars, dir); meant || err != nil {
		return err
	}
	if n.Parent != nil {
		if s.Name != "style" || s.Body != nil {
			return syntax.Errorf(s.Pos, "`%s` with a block belongs at the top level", s.Name)
		}
		n.Style.names = append(n.Style.names, w...)
		return nil
	}
	if s.Name == "theme" {
		if len(w) > 1 {
			return syntax.Errorf(s.Pos, "`theme` takes one name")
		}
		if len(w) == 1 {
			ev.d.Theme, ev.d.ThemeDir, ev.d.themePos = w[0], dir, s.Pos
		}
		for _, b := range s.Body {
			switch x := b.(type) {
			case *syntax.Let, *syntax.For, *syntax.If:
				return syntax.Errorf(s.Pos, "put `let`, `for` and `if` outside the theme block, or in a theme file")
			case *syntax.Setting:
				if x.Name == "extends" {
					return syntax.Errorf(x.Pos, "write the base after `theme`, such as `theme dark { ... }`")
				}
				ev.d.settings = append(ev.d.settings, setting{x, vars, dir})
			}
		}
		return nil
	}
	if s.Body == nil && s.Name == "style" {
		return syntax.Errorf(s.Pos, "`style` needs a block here, such as `style dataset { look bar }`")
	}
	ev.d.settings = append(ev.d.settings, setting{s, vars, dir})
	return nil
}

func (ev *evaluator) include(s *syntax.Include, scope *Node, dir string) error {
	path, err := filepath.EvalSymlinks(filepath.Join(dir, s.Path))
	if err != nil {
		return syntax.Errorf(s.Pos, "can't find `%s`", s.Path)
	}
	if rel, err := filepath.Rel(ev.root, path); err != nil || rel == ".." || strings.HasPrefix(rel, "../") {
		return syntax.Errorf(s.Pos, "`%s` is outside the project folder", s.Path)
	}
	if ev.loaded[path] {
		return nil
	}
	ev.loaded[path] = true
	src, err := os.ReadFile(path)
	if err != nil {
		return syntax.Errorf(s.Pos, "can't read `%s`", s.Path)
	}
	stmts, err := syntax.Parse(s.Path, string(src))
	if err != nil {
		return err
	}
	return ev.run(stmts, scope, env{}, filepath.Dir(path))
}

func (ev *evaluator) declare(s *syntax.Decl, scope *Node, vars env, dir string) error {
	_, ok := Kinds[s.Kind]
	if !ok {
		hint := closest(s.Kind, slices.Sorted(maps.Keys(Kinds)))
		if hint != "" {
			hint = ", did you mean `" + hint + "`?"
		}
		return syntax.Errorf(s.Pos, "there's no kind called `%s`%s", s.Kind, hint)
	}
	name, err := segName(s.Name, vars)
	if err != nil {
		return err
	}
	if old := scope.Find(name); old != nil {
		return syntax.Errorf(s.Pos, "`%s` is already declared at %s", name, old.Pos)
	}
	n, err := ev.add(scope, name, s.Kind, s.Pos)
	if err != nil {
		return err
	}
	for i, f := range []struct {
		e   *syntax.Expr
		dst *string
	}{{s.Label, &n.Label}, {s.Detail, &n.Detail}} {
		for _, b := range s.Body { // marks on the title come before the detail's
			if x, ok := b.(*syntax.Setting); ok && i == 1 && x.Name == "ref" {
				w, err := words(x, vars)
				if err != nil {
					return err
				}
				for _, k := range w {
					ev.refs.cite(k, x.Pos)
				}
			}
		}
		if f.e != nil {
			if *f.dst, err = ev.rich(*f.e, vars); err != nil {
				return err
			}
		}
	}
	return ev.run(s.Body, n, vars, dir)
}

func (ev *evaluator) add(scope *Node, name, kind string, pos syntax.Pos) (*Node, error) {
	if ev.elements++; ev.elements > maxElements {
		return nil, syntax.Errorf(pos, "this model has more than %d elements", maxElements)
	}
	n := &Node{Name: name, ID: name, Kind: kind, Label: name, Parent: scope, Pos: pos}
	if scope.ID != "" {
		n.ID = scope.ID + "." + name
	}
	scope.Children = append(scope.Children, n)
	return n, nil
}

func oneOf(p *syntax.Prop, v string, allowed ...string) error {
	if slices.Contains(allowed, v) {
		return nil
	}
	return syntax.Errorf(p.Pos, "`%s` can be %s, not `%s`", p.Name, strings.Join(allowed, ", "), v)
}

func (ev *evaluator) prop(p *syntax.Prop, n *Node, vars env) error {
	d, top := ev.d, n.Parent == nil
	if p.Name == "head" || p.Name == "tail" {
		return syntax.Errorf(p.Pos, "`%s` goes in braces after a connection", p.Name)
	}
	if p.Name == "only" || p.Name == "focus" {
		if !top {
			return syntax.Errorf(p.Pos, "`%s` belongs at the top level", p.Name)
		}
		for _, a := range p.Args {
			r := syntax.Ref{Pos: a.Pos}
			if a.Path == nil {
				return syntax.Errorf(a.Pos, "`%s` takes element names without quotes", p.Name)
			}
			for _, s := range a.Path {
				r.Segs = append(r.Segs, syntax.Seg{Name: s})
			}
			if p.Name == "focus" {
				d.focus = &r
				continue
			}
			d.only = append(d.only, r)
		}
		return nil
	}
	v, err := text(p.Args[0], vars)
	if err != nil {
		return err
	}
	if p.Name == "tag" && !top {
		for _, a := range p.Args {
			if v, err = text(a, vars); err != nil {
				return err
			}
			if !slices.Contains(n.Tags, v) {
				n.Tags = append(n.Tags, v)
			}
		}
		return nil
	}
	if p.Name == "columns" || p.Name == "bands" || p.Name == "lines" || p.Name == "at" || p.Name == "show" {
		if top == (p.Name == "at") {
			where := map[bool]string{true: "inside an element", false: "at the top level"}[top]
			return syntax.Errorf(p.Pos, "`%s` belongs %s", p.Name, where)
		}
		var list []string
		for _, a := range p.Args {
			if v, err = text(a, vars); err != nil {
				return err
			}
			if slices.Contains(list, v) {
				return syntax.Errorf(a.Pos, "`%s` is listed twice", v)
			}
			list = append(list, v)
		}
		switch p.Name {
		case "columns":
			d.Columns = list
		case "bands":
			d.Bands = list
		case "show":
			for i, v := range list {
				if err := oneOf(p, v, "columns", "keys", "formulas"); err != nil {
					return err
				}
				if v != "formulas" && slices.Contains(list[:i], map[string]string{"columns": "keys", "keys": "columns"}[v]) {
					return syntax.Errorf(p.Pos, "`show columns` already includes the keys, so use one or the other")
				}
			}
			d.Show = list
		case "at":
			n.At, n.AtPos = list, p.Pos
		case "lines":
			d.Lines = nil
			for _, v := range list {
				l, ok := lineNames[strings.ToLower(v)]
				if !ok {
					return syntax.Errorf(p.Pos, "`lines` can be requests, data, access, operations, not `%s`", v)
				}
				d.Lines = append(d.Lines, l)
			}
		}
		return nil
	}
	if len(p.Args) > 1 && !(p.Name == "layout" && len(p.Args) == 2) {
		return syntax.Errorf(p.Pos, "`%s` takes one value", p.Name)
	}
	if topOnly := slices.Contains([]string{"title", "direction", "depth", "labels", "view", "hops", "min_text"}, p.Name); topOnly && !top {
		return syntax.Errorf(p.Pos, "`%s` belongs at the top level", p.Name)
	} else if !topOnly && top && p.Name != "layout" {
		return syntax.Errorf(p.Pos, "`%s` belongs inside an element", p.Name)
	}
	switch p.Name {
	case "title":
		d.Title = v
	case "direction":
		// Mermaid's own names work too.
		if long := map[string]string{"LR": "right", "TB": "down", "TD": "down"}[v]; long != "" {
			v = long
		}
		d.Direction, err = v, oneOf(p, v, "right", "down")
	case "view":
		d.View, err = v, oneOf(p, v, "flow", "layers", "map", "board", "focus")
	case "domain":
		n.Domain = v
	case "owner":
		n.Owner = v
	case "layer":
		var ids []string
		for _, l := range Layers {
			ids = append(ids, l.ID)
		}
		n.Layer, err = v, oneOf(p, v, ids...)
	case "labels":
		d.Labels, err = v, oneOf(p, v, "inline", "numbered")
	case "depth":
		if d.depth, err = strconv.Atoi(v); err != nil || d.depth < 1 {
			return syntax.Errorf(p.Pos, "`depth` needs a whole number, 1 or more")
		}
	case "hops":
		if d.hops, err = strconv.Atoi(v); err != nil || d.hops < 1 {
			return syntax.Errorf(p.Pos, "`hops` needs a whole number, 1 or more")
		}
	case "min_text":
		if d.MinText, err = strconv.ParseFloat(v, 64); err != nil || d.MinText <= 0 {
			return syntax.Errorf(p.Pos, "`min_text` needs a size in points, such as `min_text 5`")
		}
	case "label":
		n.Label, err = ev.rich(p.Args[0], vars)
	case "detail":
		n.Detail, err = ev.rich(p.Args[0], vars)
	case "tip":
		n.Tip, err = ev.rich(p.Args[0], vars)
	case "meta":
		n.Meta = v
	case "icon":
		n.Icon = v
	case "look":
		n.own.Look, err = v, oneOf(p, v, Looks...)
	case "shape":
		n.own.Shape, err = v, oneOf(p, v, NodeForms...)
	case "tone":
		n.Tone, err = v, oneOf(p, v, "bronze", "silver", "gold", "good", "warn", "bad")
	case "status":
		n.Status, err = v, oneOf(p, v, "live", "planned")
	case "layout":
		n.Layout, err = v, oneOf(p, v, "grid", "flow")
		if err == nil && len(p.Args) == 2 {
			c, _ := text(p.Args[1], vars)
			if n.Cols, err = strconv.Atoi(c); err != nil || n.Cols < 1 || v != "grid" {
				return syntax.Errorf(p.Pos, "write the number of columns after grid, such as `layout grid 3`")
			}
		}
	}
	return err
}

// resolve looks for the first name in this scope, then outwards.
func (ev *evaluator) resolve(r syntax.Ref, scope *Node, vars env, create bool) (*Node, error) {
	var names []string
	for _, s := range r.Segs {
		n, err := segName(s, vars)
		if err != nil {
			return nil, err
		}
		names = append(names, n)
	}
	for s := scope; s != nil; s = s.Parent {
		n := s.Find(names[0])
		if n == nil {
			continue
		}
		for _, name := range names[1:] {
			c := n.Find(name)
			if c == nil {
				return nil, syntax.Errorf(r.Pos, "`%s` has nothing inside it called `%s`", n.ID, name)
			}
			n = c
		}
		return n, nil
	}
	var known []string
	ev.d.Root.Walk(func(n *Node) { known = append(known, n.Name) })
	hint := closest(names[0], known)
	if create && len(names) == 1 && len(r.Segs[0].Index) == 0 {
		if hint != "" && len(names[0]) > 3 {
			ev.d.Warnings = append(ev.d.Warnings, fmt.Sprintf("%s: `%s` is new here, did you mean `%s`?", r.Pos, names[0], hint))
		}
		return ev.add(scope, names[0], "box", r.Pos)
	}
	if hint != "" {
		hint = ", did you mean `" + hint + "`?"
	}
	return nil, syntax.Errorf(r.Pos, "nothing here is called `%s`%s", strings.Join(names, "."), hint)
}

// place records a rule and moves its elements next to each other, because
// every view reads order from the order of declaration.
func (ev *evaluator) place(p placing) error {
	word := "column"
	if p.r.Row {
		word = "row"
	}
	rule := Rule{Row: p.r.Row, Pos: p.r.Pos}
	for _, ref := range p.r.Refs {
		n, err := ev.resolve(ref, p.scope, p.env, false)
		if err != nil {
			return err
		}
		if slices.Contains(rule.Nodes, n) {
			return syntax.Errorf(ref.Pos, "`%s` is in this %s twice", n.ID, word)
		}
		if n.Ruled.Line > 0 {
			return syntax.Errorf(ref.Pos, "`%s` already has a place, set at %s", n.ID, n.Ruled)
		}
		if len(rule.Nodes) > 0 && n.Parent != rule.Nodes[0].Parent {
			return syntax.Errorf(ref.Pos, "`%s` and `%s` are in different containers, so they can't share a %s", rule.Nodes[0].ID, n.ID, word)
		}
		rule.Nodes = append(rule.Nodes, n)
	}
	for _, n := range rule.Nodes {
		n.Ruled = p.r.Pos
	}
	up := rule.Nodes[0].Parent
	var kids []*Node
	for _, c := range up.Children {
		if !slices.Contains(rule.Nodes, c) {
			kids = append(kids, c)
		} else if !slices.Contains(kids, c) {
			kids = append(kids, rule.Nodes...)
		}
	}
	up.Children = kids
	ev.d.Rules = append(ev.d.Rules, rule)
	return nil
}

func (ev *evaluator) connect(p pending) error {
	label := ""
	if p.e.Label != nil {
		var err error
		if label, err = ev.rich(*p.e.Label, p.env); err != nil {
			return err
		}
	}
	from, err := ev.resolve(p.e.Refs[0], p.scope, p.env, true)
	if err != nil {
		return err
	}
	for i, k := range p.e.Kinds {
		to, err := ev.resolve(p.e.Refs[i+1], p.scope, p.env, true)
		if err != nil {
			return err
		}
		line, ok := Relations[k]
		if !ok {
			hint := closest(k, slices.Sorted(maps.Keys(Relations)))
			if hint != "" {
				hint = ", did you mean `" + hint + "`?"
			}
			return syntax.Errorf(p.e.Pos, "there's no relation called `%s`%s", k, hint)
		}
		if from.Within(to) || to.Within(from) {
			return syntax.Errorf(p.e.Pos, "`%s` can't connect to `%s`, because one is inside the other", from.ID, to.ID)
		}
		e := &Edge{From: from, To: to, Line: line, Pos: p.e.Pos, Count: 1, Head: Heads[line], Tail: "none"}
		switch p.e.Arrow[i] {
		case "<-":
			e.From, e.To = to, from
		case "<->":
			e.Tail, e.Both = e.Head, true
		case "--":
			e.Head, e.Both = "none", true
		}
		for _, end := range p.e.Ends {
			if end.Name == "tip" {
				if e.Tip, err = ev.rich(end.Args[0], p.env); err != nil {
					return err
				}
				continue
			}
			v, err := text(end.Args[0], p.env)
			if err != nil {
				return err
			}
			if end.Name == "weight" {
				if e.Weight, err = strconv.Atoi(v); err != nil || e.Weight < 1 || e.Weight > 5 {
					return syntax.Errorf(end.Pos, "`weight` needs a whole number from 1 to 5")
				}
				continue
			}
			if end.Name == "volume" {
				if e.Volume, e.Unit, err = volume(v); err != nil {
					return syntax.Errorf(end.Pos, "%s", err)
				}
				continue
			}
			if err := oneOf(end, v, Shapes...); err != nil {
				return err
			}
			if end.Name == "head" {
				e.Head = v
			} else {
				e.Tail = v
			}
		}
		if i == len(p.e.Kinds)-1 {
			e.Label = label
		}
		ev.d.Edges = append(ev.d.Edges, e)
		from = to
	}
	return nil
}

// view applies `only` and `depth`. Relations to folded elements move up to the
// nearest element still showing, so a summary view never loses a connection.
func (ev *evaluator) view() error {
	d := ev.d
	keep := map[*Node]bool{}
	d.Root.Walk(func(n *Node) { keep[n] = len(d.only) == 0 })
	for _, r := range d.only {
		t, err := ev.resolve(r, d.Root, env{}, false)
		if err != nil {
			return err
		}
		for p := t; p != nil; p = p.Parent {
			keep[p] = true
		}
		t.Walk(func(n *Node) { keep[n] = true })
	}
	stand := map[*Node]*Node{}
	var prune func(n *Node, level int, rep *Node)
	prune = func(n *Node, level int, rep *Node) {
		var kids []*Node
		for _, c := range n.Children {
			if !keep[c] {
				continue
			}
			if d.depth > 0 && level >= d.depth {
				stand[c] = rep
				rep.Hidden++
				prune(c, level+1, rep)
				continue
			}
			stand[c] = c
			kids = append(kids, c)
			prune(c, level+1, c)
		}
		n.Children = kids
	}
	prune(d.Root, 0, d.Root)
	d.Root.Walk(func(n *Node) {
		if n.Hidden == 1 && n.Detail == "" {
			n.Detail = "1 element inside"
		} else if n.Hidden > 1 && n.Detail == "" {
			n.Detail = fmt.Sprintf("%d elements inside", n.Hidden)
		}
	})

	type key struct {
		a, b *Node
		l    Line
		t    string
		h, u string
	}
	seen := map[key]*Edge{}
	var out []*Edge
	for _, e := range d.Edges {
		a, b := stand[e.From], stand[e.To]
		if a == nil || b == nil || a.Within(b) || b.Within(a) {
			continue
		}
		e.From, e.To = a, b
		k := key{a, b, e.Line, e.Label, e.Head, e.Tail}
		// Between closed groups, one line stands for everything of its style.
		if closed := a.Hidden > 0 || b.Hidden > 0; closed {
			k = key{a, b, e.Line, "", "", ""}
		}
		if old := seen[k]; old != nil {
			old.Count++
			old.Both = old.Both || e.Both
			old.Weight, old.Volume = max(old.Weight, e.Weight), old.Volume+e.Volume
			if old.Unit == "" {
				old.Unit = e.Unit
			}
			if old.Tip != e.Tip {
				old.Tip = ""
			}
			if old.Head != e.Head {
				old.Head = Heads[e.Line]
			}
			if old.Tail != e.Tail {
				old.Tail = "none"
			}
			if k.t == "" && old.Label != e.Label {
				old.Label = "\x00"
			}
			continue
		}
		seen[k] = e
		out = append(out, e)
	}
	for _, e := range out {
		if e.Label == "\x00" {
			e.Label = fmt.Sprintf("%d connections", e.Count)
		}
	}
	d.Edges = out
	return nil
}
