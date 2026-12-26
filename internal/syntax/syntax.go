// Package syntax turns mermarch source text into a list of statements.
package syntax

import (
	"fmt"
	"strings"
	"unicode"
)

type Pos struct {
	File string
	Line int
}

func (p Pos) String() string { return fmt.Sprintf("%s:%d", p.File, p.Line) }

type Error struct {
	Pos Pos
	Msg string
}

func (e *Error) Error() string { return e.Pos.String() + ": " + e.Msg }

func Errorf(p Pos, f string, a ...any) error { return &Error{p, fmt.Sprintf(f, a...)} }

// Expr is a literal, a variable reference, a list or a record.
type Expr struct {
	Pos    Pos
	Str    *string // quoted string, may contain {name} interpolation
	Path   []string
	List   []Expr
	IsList bool
	Record map[string]Expr
}

type Seg struct {
	Name  string
	Index []Expr
}

type Ref struct {
	Pos  Pos
	Segs []Seg
}

type Stmt interface{ stmt() }

type (
	Decl struct {
		Pos    Pos
		Name   Seg
		Kind   string
		Label  *Expr
		Detail *Expr
		Body   []Stmt
	}
	Edge struct {
		Pos   Pos
		Refs  []Ref
		Kinds []string
		Arrow []string // ->, <-, <-> or --
		Label *Expr
		Ends  []*Prop // head and tail
	}
	Prop struct {
		Pos  Pos
		Name string
		Args []Expr
	}
	Let struct {
		Pos  Pos
		Name string
		Val  Expr
	}
	For struct {
		Pos  Pos
		Var  string
		In   Expr
		Body []Stmt
	}
	If struct {
		Pos  Pos
		L, R Expr
		Not  bool
		Body []Stmt
	}
	// Rule places elements side by side or one above the other.
	Rule struct {
		Pos  Pos
		Row  bool
		Refs []Ref
	}
	// Setting is a line of a theme. Some take a block of further settings.
	Setting struct {
		Pos  Pos
		Name string
		Args []Expr
		Body []Stmt // nil without a block
	}
	// Field is a column of a dataset, `name: type -> entity { ... }`.
	Field struct {
		Pos    Pos
		Name   string
		Type   string
		Key    bool
		Entity string
		Body   []Stmt
	}
	Include struct {
		Pos  Pos
		Path string
	}
)

func (*Decl) stmt()    {}
func (*Edge) stmt()    {}
func (*Prop) stmt()    {}
func (*Let) stmt()     {}
func (*For) stmt()     {}
func (*If) stmt()      {}
func (*Include) stmt() {}
func (*Rule) stmt()    {}
func (*Setting) stmt() {}
func (*Field) stmt()   {}

type tok struct {
	kind string // id, str, nl, eof, or the punctuation itself
	text string
	line int
}

func lex(file, src string) ([]tok, error) {
	var out []tok
	line, rs := 1, []rune(src)
	add := func(k, t string) { out = append(out, tok{k, t, line}) }
	isID := func(r rune) bool { return r == '_' || unicode.IsLetter(r) || unicode.IsDigit(r) }
	for i := 0; i < len(rs); {
		r := rs[i]
		two := ""
		if i+1 < len(rs) {
			two = string(rs[i : i+2])
		}
		switch {
		case r == '\n':
			add("nl", "")
			line++
			i++
		case r == ';':
			add("nl", "")
			i++
		case unicode.IsSpace(r):
			i++
		case r == '#' || two == "//":
			for i < len(rs) && rs[i] != '\n' {
				i++
			}
		case r == '"':
			var b strings.Builder
			i++
			for {
				if i >= len(rs) || rs[i] == '\n' {
					return nil, Errorf(Pos{file, line}, "this string is missing its closing quote")
				}
				if rs[i] == '"' {
					i++
					break
				}
				if rs[i] == '\\' && i+1 < len(rs) && (rs[i+1] == '"' || rs[i+1] == '\\') {
					i++
				}
				b.WriteRune(rs[i])
				i++
			}
			add("str", b.String())
		case two == "<-":
			k, l := "<-", 2
			if i+2 < len(rs) && rs[i+2] == '>' {
				k, l = "<->", 3
			} else if i+2 < len(rs) && rs[i+2] == '[' {
				k, l = "<-[", 3
			}
			add(k, "")
			i += l
		case two == "--" || two == "->" || two == "-[" || two == "]-" || two == "==" || two == "!=":
			if two == "]-" {
				if i+2 < len(rs) && rs[i+2] == '>' {
					add("]->", "")
					i += 3
					continue
				}
				return nil, Errorf(Pos{file, line}, "expected `]->`")
			}
			add(two, "")
			i += 2
		case strings.ContainsRune("={}[](),.:", r):
			add(string(r), "")
			i++
		case isID(r):
			j := i
			for j < len(rs) && (isID(rs[j]) || (rs[j] == '-' && j+1 < len(rs) && isID(rs[j+1]))) {
				j++
			}
			add("id", string(rs[i:j]))
			i = j
		default:
			return nil, Errorf(Pos{file, line}, "unexpected character %q", string(r))
		}
	}
	add("nl", "")
	add("eof", "")
	return out, nil
}

type parser struct {
	file string
	t    []tok
	i    int
	look bool // inside a theme or style block, where every line is a setting
}

// Properties are the words that set something instead of naming an element.
var Properties = map[string]bool{
	"title": true, "direction": true, "only": true, "depth": true, "labels": true,
	"detail": true, "meta": true, "icon": true, "tone": true, "status": true, "layout": true, "label": true,
	"view": true, "focus": true, "hops": true, "head": true, "tail": true, "domain": true, "owner": true, "layer": true, "tag": true, "columns": true, "bands": true, "lines": true, "at": true, "min_text": true, "show": true, "tip": true, "weight": true, "volume": true, "look": true, "shape": true,
}

func Parse(file, src string) ([]Stmt, error) {
	t, err := lex(file, src)
	if err != nil {
		return nil, err
	}
	p := &parser{file: file, t: t}
	return p.block("eof")
}

// ParseTheme reads a theme file, which holds settings and no elements.
func ParseTheme(file, src string) ([]Stmt, error) {
	t, err := lex(file, src)
	if err != nil {
		return nil, err
	}
	p := &parser{file: file, t: t, look: true}
	return p.block("eof")
}

func (p *parser) field() (Stmt, error) {
	f := &Field{Pos: p.pos(), Name: p.next().text}
	p.next()
	t, err := p.want("id", "a type such as `string` or `decimal(18, 2)`")
	if err != nil {
		return nil, err
	}
	f.Type = t.text
	if p.peek().kind == "(" {
		p.next()
		var size []string
		for {
			n, err := p.want("id", "a number")
			if err != nil {
				return nil, err
			}
			size = append(size, n.text)
			if p.peek().kind != "," {
				break
			}
			p.next()
		}
		if _, err := p.want(")", "`)`"); err != nil {
			return nil, err
		}
		f.Type += "(" + strings.Join(size, ", ") + ")"
	}
	if p.peek().kind == "id" && p.peek().text == "key" {
		p.next()
		f.Key = true
	}
	if p.peek().kind == "->" {
		p.next()
		e, err := p.want("id", "the name of an entity")
		if err != nil {
			return nil, err
		}
		f.Entity = e.text
	}
	if p.peek().kind == "{" {
		was := p.look
		p.look = true
		f.Body, err = p.body()
		p.look = was
	}
	return f, err
}

// setting reads a name, its values and an optional block.
func (p *parser) setting() (Stmt, error) {
	s := &Setting{Pos: p.pos(), Name: p.next().text}
	for p.peek().kind == "id" || p.peek().kind == "str" {
		e, err := p.expr()
		if err != nil {
			return nil, err
		}
		s.Args = append(s.Args, e)
		if p.peek().kind == "," {
			p.next()
			p.skipNL()
		}
	}
	if p.peek().kind == "{" {
		was := p.look
		p.look = true
		b, err := p.body()
		p.look = was
		if err != nil {
			return nil, err
		}
		s.Body = b
	}
	if len(s.Args) == 0 && s.Body == nil {
		return nil, Errorf(s.Pos, "`%s` needs a value. Colours go in quotes, because # starts a comment", s.Name)
	}
	return s, nil
}

func (p *parser) peek() tok { return p.t[p.i] }
func (p *parser) at(n int) tok {
	if p.i+n < len(p.t) {
		return p.t[p.i+n]
	}
	return p.t[len(p.t)-1]
}
func (p *parser) next() tok {
	t := p.t[p.i]
	if p.i < len(p.t)-1 {
		p.i++
	}
	return t
}
func (p *parser) pos() Pos { return Pos{p.file, p.peek().line} }
func (p *parser) skipNL() {
	for p.peek().kind == "nl" {
		p.next()
	}
}

func show(t tok) string {
	switch t.kind {
	case "nl":
		return "end of line"
	case "eof":
		return "end of file"
	case "id", "str":
		return "`" + t.text + "`"
	}
	return "`" + t.kind + "`"
}

func (p *parser) want(k, why string) (tok, error) {
	if p.peek().kind != k {
		return tok{}, Errorf(p.pos(), "expected %s, found %s", why, show(p.peek()))
	}
	return p.next(), nil
}

func (p *parser) block(end string) ([]Stmt, error) {
	out := []Stmt{}
	for {
		p.skipNL()
		if p.peek().kind == end {
			p.next()
			return out, nil
		}
		if p.peek().kind == "eof" {
			return nil, Errorf(p.pos(), "a `{` is never closed")
		}
		s, err := p.stmt()
		if err != nil {
			return nil, err
		}
		out = append(out, s)
		if k := p.peek().kind; k != "nl" && k != end {
			return nil, Errorf(p.pos(), "expected a new line, found %s", show(p.peek()))
		}
	}
}

func (p *parser) body() ([]Stmt, error) {
	if _, err := p.want("{", "`{`"); err != nil {
		return nil, err
	}
	return p.block("}")
}

func (p *parser) stmt() (Stmt, error) {
	pos := p.pos()
	if p.peek().kind != "id" {
		return nil, Errorf(pos, "expected a name, found %s", show(p.peek()))
	}
	word, after := p.peek().text, p.at(1).kind
	if after == "id" || after == "str" || after == "[" {
		switch word {
		case "let":
			p.next()
			n, err := p.want("id", "a name")
			if err != nil {
				return nil, err
			}
			if _, err = p.want("=", "`=`"); err != nil {
				return nil, err
			}
			v, err := p.expr()
			return &Let{pos, n.text, v}, err
		case "for":
			p.next()
			n, err := p.want("id", "a loop name")
			if err != nil {
				return nil, err
			}
			if t := p.next(); t.text != "in" {
				return nil, Errorf(pos, "expected `in` after the loop name")
			}
			e, err := p.expr()
			if err != nil {
				return nil, err
			}
			b, err := p.body()
			return &For{pos, n.text, e, b}, err
		case "if":
			p.next()
			l, err := p.expr()
			if err != nil {
				return nil, err
			}
			op := p.next().kind
			if op != "==" && op != "!=" {
				return nil, Errorf(pos, "expected `==` or `!=`")
			}
			r, err := p.expr()
			if err != nil {
				return nil, err
			}
			b, err := p.body()
			return &If{pos, l, r, op == "!=", b}, err
		case "include":
			p.next()
			s, err := p.want("str", "a file name in quotes")
			return &Include{pos, s.text}, err
		}
		if p.look || word == "style" || word == "theme" || word == "ref" || word == "term" || word == "entity" || word == "grain" || word == "formula" || word == "means" || word == "unit" {
			return p.setting()
		}
		if (word == "row" || word == "column") && after == "id" {
			p.next()
			r := &Rule{Pos: pos, Row: word == "row"}
			for {
				ref, err := p.ref()
				if err != nil {
					return nil, err
				}
				r.Refs = append(r.Refs, ref)
				if p.peek().kind != "," {
					break
				}
				p.next()
				p.skipNL()
			}
			if len(r.Refs) < 2 {
				return nil, Errorf(pos, "`%s` needs two or more names with commas between them", word)
			}
			return r, nil
		}
		if Properties[word] && after != "[" {
			p.next()
			pr := &Prop{Pos: pos, Name: word}
			for {
				e, err := p.expr()
				if err != nil {
					return nil, err
				}
				pr.Args = append(pr.Args, e)
				if p.peek().kind == "," {
					p.next()
				}
				if k := p.peek().kind; k != "id" && k != "str" {
					return pr, nil
				}
			}
		}
	}
	if !p.look && after == ":" {
		return p.field()
	}
	if p.look || ((word == "theme" || word == "interact") && after == "{") {
		return p.setting()
	}
	ref, err := p.ref()
	if err != nil {
		return nil, err
	}
	switch p.peek().kind {
	case "=":
		if len(ref.Segs) != 1 {
			return nil, Errorf(pos, "declare one name at a time, without dots")
		}
		p.next()
		return p.decl(pos, ref.Segs[0])
	case "->", "-[", "<-", "<->", "<-[", "--":
		return p.edge(pos, ref)
	}
	return nil, Errorf(pos, "`%s` needs `= kind` to declare it, or an arrow to connect it", word)
}

func (p *parser) decl(pos Pos, name Seg) (Stmt, error) {
	d := &Decl{Pos: pos, Name: name}
	k, err := p.want("id", "a kind such as `database`")
	if err != nil {
		return nil, err
	}
	d.Kind = k.text
	for p.peek().kind == "." {
		p.next()
		s, err := p.want("id", "the rest of the kind name")
		if err != nil {
			return nil, err
		}
		d.Kind += "." + s.text
	}
	for _, dst := range []**Expr{&d.Label, &d.Detail} {
		if p.peek().kind == "str" {
			e, err := p.expr()
			if err != nil {
				return nil, err
			}
			*dst = &e
		}
	}
	if p.peek().kind == "{" {
		if d.Body, err = p.body(); err != nil {
			return nil, err
		}
	}
	return d, nil
}

func (p *parser) edge(pos Pos, first Ref) (Stmt, error) {
	e := &Edge{Pos: pos, Refs: []Ref{first}}
	for {
		kind, arrow := "", p.peek().kind
		switch arrow {
		case "->", "<-", "<->", "--":
			p.next()
		case "-[", "<-[":
			p.next()
			arrow = map[string]string{"-[": "->", "<-[": "<->"}[arrow]
			k, err := p.want("id", "a relation such as `writes`")
			if err != nil {
				return nil, err
			}
			kind = k.text
			if _, err := p.want("]->", "`]->`"); err != nil {
				return nil, err
			}
		case "str":
			l, err := p.expr()
			if err != nil {
				return nil, err
			}
			e.Label = &l
			return e, p.ends(e)
		default:
			return e, p.ends(e)
		}
		r, err := p.ref()
		if err != nil {
			return nil, err
		}
		e.Refs, e.Kinds, e.Arrow = append(e.Refs, r), append(e.Kinds, kind), append(e.Arrow, arrow)
	}
}

// ends reads the optional `{ head diamond; tail circle }` after a connection.
func (p *parser) ends(e *Edge) error {
	if p.peek().kind != "{" {
		return nil
	}
	b, err := p.body()
	for _, s := range b {
		pr, ok := s.(*Prop)
		if !ok || (pr.Name != "head" && pr.Name != "tail" && pr.Name != "tip" && pr.Name != "weight" && pr.Name != "volume") {
			return Errorf(e.Pos, "a connection can only set `head`, `tail`, `tip`, `weight` and `volume`")
		}
		e.Ends = append(e.Ends, pr)
	}
	return err
}

func (p *parser) ref() (Ref, error) {
	r := Ref{Pos: p.pos()}
	for {
		n, err := p.want("id", "a name")
		if err != nil {
			return r, err
		}
		s := Seg{Name: n.text}
		if p.peek().kind == "[" {
			p.next()
			for {
				e, err := p.expr()
				if err != nil {
					return r, err
				}
				s.Index = append(s.Index, e)
				if p.peek().kind != "," {
					break
				}
				p.next()
			}
			// `web[e]->db` lexes the closing bracket and arrow together.
			if p.peek().kind == "]->" {
				p.t[p.i].kind = "->"
			} else if _, err := p.want("]", "`]`"); err != nil {
				return r, err
			}
		}
		r.Segs = append(r.Segs, s)
		if p.peek().kind != "." {
			return r, nil
		}
		p.next()
	}
}

func (p *parser) expr() (Expr, error) {
	e := Expr{Pos: p.pos()}
	switch t := p.next(); t.kind {
	case "str":
		e.Str = &t.text
	case "id":
		e.Path = []string{t.text}
		for p.peek().kind == "." {
			p.next()
			s, err := p.want("id", "a name")
			if err != nil {
				return e, err
			}
			e.Path = append(e.Path, s.text)
		}
	case "[":
		e.IsList = true
		for {
			p.skipNL()
			if p.peek().kind == "]" {
				p.next()
				return e, nil
			}
			v, err := p.expr()
			if err != nil {
				return e, err
			}
			e.List = append(e.List, v)
			p.skipNL()
			if p.peek().kind == "," {
				p.next()
			} else if p.peek().kind != "]" {
				return e, Errorf(p.pos(), "expected `,` or `]` in this list, found %s", show(p.peek()))
			}
		}
	case "{":
		e.Record = map[string]Expr{}
		for {
			p.skipNL()
			if p.peek().kind == "}" {
				p.next()
				return e, nil
			}
			k, err := p.want("id", "a field name")
			if err != nil {
				return e, err
			}
			if _, err = p.want(":", "`:`"); err != nil {
				return e, err
			}
			v, err := p.expr()
			if err != nil {
				return e, err
			}
			e.Record[k.text] = v
			p.skipNL()
			if p.peek().kind == "," {
				p.next()
			} else if p.peek().kind != "}" {
				return e, Errorf(p.pos(), "expected `,` or `}` in this record, found %s", show(p.peek()))
			}
		}
	default:
		return e, Errorf(e.Pos, "expected a value, found %s", show(t))
	}
	return e, nil
}
