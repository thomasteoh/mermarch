package model

import (
	"slices"
	"strings"
	"unicode"
)

// IsMetric reports whether an element is a calculation, not a store of data.
func (n *Node) IsMetric() bool { return n.Formula != "" }

// Metrics lists the elements that hold a formula.
func (d *Diagram) Metrics() []*Node {
	var out []*Node
	d.Root.Walk(func(n *Node) {
		if n.IsMetric() {
			out = append(out, n)
		}
	})
	return out
}

// feeds lists what each element is drawn from.
func (d *Diagram) feeds() map[*Node][]*Node {
	out := map[*Node][]*Node{}
	add := func(to, from *Node) {
		if !slices.Contains(out[to], from) {
			out[to] = append(out[to], from)
		}
	}
	for _, e := range d.Links() {
		add(e.To, e.From)
		if e.Both {
			add(e.From, e.To)
		}
	}
	return out
}

// formula is what could be worked out from a metric's expression.
type formula struct {
	text     string // canonical, so two spellings of one formula match
	unit     string // empty when it can't be worked out
	missing  []string
	mixed    []string
	balances []string
}

type bit struct {
	kind string // word, col, num, str or a sign
	text string
	unit string // of another metric
	set  *Node
	col  *Field
}

var sqlWords = strings.Fields(`all and any array as asc between bigint boolean by case cast coalesce current_date current_timestamp date day decimal
desc distinct double else end exists extract false filter first float following from hour if in int integer interval is last like long minute month not null
nullif nulls or order over partition preceding quarter range row rows second string then timestamp true try_cast unbounded week when where within year`)

var sums = map[string]string{"sum": "sum", "avg": "avg", "average": "avg", "mean": "avg", "min": "min", "max": "max", "count": "count"}

// read breaks a metric's formula into parts and finds the columns it uses. A
// name is a column of something that feeds the metric, or another metric.
func (d *Diagram) read(m *Node, from []*Node) *formula {
	f, simple := &formula{}, true
	var bits []bit
	rs := []rune(m.Formula)
	name := func(table, name string) {
		full := strings.ToLower(strings.TrimPrefix(table+"."+name, "."))
		b := bit{kind: "col", text: full}
		described, found := false, 0
		for _, n := range from {
			if table != "" && !strings.EqualFold(n.Name, table) {
				continue
			}
			described = described || len(n.Fields) > 0
			if c := n.Field(name); c != nil {
				found++
				b.set, b.col, b.text = n, c, strings.ToLower(n.ID+"."+c.Name)
			} else if table == "" && n.IsMetric() && strings.EqualFold(n.Name, name) {
				found++
				b.unit, b.text, b.set, b.col = n.Unit, strings.ToLower(n.ID), nil, nil
			}
		}
		if found > 1 { // could be either, so nothing is assumed
			b = bit{kind: "col", text: full}
		} else if found == 0 && described && !slices.Contains(f.missing, full) {
			f.missing = append(f.missing, full)
		}
		bits = append(bits, b)
	}
	letter := func(r rune) bool { return unicode.IsLetter(r) || r == '_' }
	word := func(i int) (string, int) {
		j := i
		for j < len(rs) && (letter(rs[j]) || unicode.IsDigit(rs[j])) {
			j++
		}
		return string(rs[i:j]), j
	}
	for i := 0; i < len(rs); {
		c := rs[i]
		switch {
		case unicode.IsSpace(c):
			i++
		case c == '\'':
			j := i + 1
			for j < len(rs) && rs[j] != c {
				j++
			}
			bits, simple = append(bits, bit{kind: "str", text: string(rs[i:min(j+1, len(rs))])}), false
			i = j + 1
		case unicode.IsDigit(c):
			j := i
			for j < len(rs) && (unicode.IsDigit(rs[j]) || rs[j] == '.') {
				j++
			}
			bits = append(bits, bit{kind: "num", text: string(rs[i:j])})
			i = j
		case letter(c):
			var w, table string
			w, i = word(i)
			for i+1 < len(rs) && rs[i] == '.' && letter(rs[i+1]) {
				table = w
				w, i = word(i + 1)
			}
			next := i
			for next < len(rs) && unicode.IsSpace(rs[next]) {
				next++
			}
			low := strings.ToLower(w)
			switch call := next < len(rs) && rs[next] == '('; {
			case table == "" && (call || slices.Contains(sqlWords, low)):
				if sums[low] == "" && low != "distinct" {
					simple = false
				}
				bits = append(bits, bit{kind: "word", text: low})
			default:
				name(table, w)
			}
		default:
			if !strings.ContainsRune("+-*/()", c) {
				simple = false
			}
			bits = append(bits, bit{kind: string(c), text: string(c)})
			i++
		}
	}
	var text []string
	for _, b := range bits {
		if s := sums[b.text]; b.kind == "word" && s != "" {
			b.text = s
		}
		text = append(text, b.text)
	}
	f.text = strings.Join(text, " ")
	if simple {
		f.unit = (&units{f: f, b: bits}).sum("")
	}
	return f
}

// units follows a simple formula and notes sums that mix units. An empty unit
// means unknown, and is never reported.
type units struct {
	f *formula
	b []bit
	i int
}

func (u *units) at() string {
	if u.i < len(u.b) {
		return u.b[u.i].kind
	}
	return ""
}

func (u *units) sum(inside string) string {
	unit := u.product(inside)
	for u.at() == "+" || u.at() == "-" {
		u.i++
		next := u.product(inside)
		if unit != "" && next != "" && !strings.EqualFold(unit, next) {
			u.f.mixed = append(u.f.mixed, unit+" to "+next)
		}
		if unit == "" {
			unit = next
		}
	}
	return unit
}

func (u *units) product(inside string) string {
	unit := u.part(inside)
	for u.at() == "*" || u.at() == "/" {
		u.i++
		u.part(inside)
		unit = ""
	}
	return unit
}

func (u *units) part(inside string) string {
	if u.i >= len(u.b) {
		return ""
	}
	b := u.b[u.i]
	u.i++
	switch b.kind {
	case "-", "+":
		return u.part(inside)
	case "(":
		unit := u.sum(inside)
		if u.at() == ")" {
			u.i++
		}
		return unit
	case "word":
		if b.text == "distinct" {
			return u.part(inside)
		}
		if u.at() != "(" {
			return ""
		}
		unit := u.part(sums[b.text])
		if strings.HasPrefix(sums[b.text], "count") {
			return ""
		}
		return unit
	case "col":
		if b.set != nil && b.col == nil {
			return ""
		}
		if b.set == nil {
			return b.unit
		}
		if name := b.set.ID + "." + b.col.Name; b.col.Balance && inside == "sum" && !slices.Contains(u.f.balances, name) {
			u.f.balances = append(u.f.balances, name)
		}
		return b.col.Unit
	}
	return ""
}
