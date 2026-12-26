package model

import (
	"embed"
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"

	"mermarch/internal/syntax"
)

// Theme holds everything about a drawing's appearance that a brand can change.
type Theme struct {
	Paper      string    `json:"paper"`
	Ink        string    `json:"ink"`
	Muted      string    `json:"muted"`
	Border     string    `json:"border"`
	Card       string    `json:"card"`
	Surfaces   [2]string `json:"surfaces"`
	Glyph      string    `json:"glyph"`
	Request    string    `json:"request"`
	Data       string    `json:"data"`
	Access     string    `json:"access"`
	Operations string    `json:"operations"`
	Badge      string    `json:"badge"`
	Sans       string    `json:"sans"`
	Mono       string    `json:"mono"`

	Strokes map[Line]Stroke   `json:"-"`
	Bands   map[string]Tint   `json:"-"` // by layer
	Regions []Tint            `json:"-"` // map territories, repeated when they run out
	Radius  float64           `json:"-"`
	Compact bool              `json:"-"`
	Fonts   map[string][]byte `json:"-"` // sans, semibold and mono files
	rules   []styleRule

	Interact Interact `json:"-"`
}

// Interact is how an interactive page responds to a pointer.
type Interact struct {
	Tooltips  string `json:"tooltips"`  // full, brief or off
	Flow      string `json:"flow"`      // hover, always or off
	Highlight string `json:"highlight"` // on or off
	Reach     int    `json:"reach"`     // steps followed from the pointer, 0 for all
	Speed     string `json:"speed"`     // slow, normal or fast
}

type Stroke struct {
	Width float64
	Dash  string
}

// Tint is a pale fill with a strong colour that's readable on it.
type Tint struct{ Fill, Ink string }

// Style is how one element looks. Empty fields say nothing.
type Style struct {
	Look, Shape, Dash, Icon   string
	Texture                   string
	Opacity                   float64 // of the fill, 0 when not set
	Fill, Border, Ink, Accent string
	Hide                      []string
	hides                     bool
	Muted, Glyph, Mark        string // worked out, never set
	names                     []string
}

type styleRule struct {
	field, value string // kind, tag, layer, status, domain, owner, tone, all, containers or name
	Style
	key string
	pos syntax.Pos
}

// Key explains a style in the legend.
type Key struct {
	Label string
	Style Style
}

var (
	Looks     = []string{"card", "bar", "solid", "outline", "plain", "tile"}
	NodeForms = []string{"box", "round", "cylinder", "cut", "fold"}
	Textures  = []string{"none", "hatch", "crosshatch", "dots", "lines"}
	Dashes    = []string{"solid", "dashed", "dotted", "long"}
)

func defaultTheme() Theme {
	return Theme{
		Paper: "#FFFFFF", Ink: "#18242F", Muted: "#566472", Border: "#C5CED6", Card: "#FFFFFF",
		Surfaces: [2]string{"#F4F6F8", "#E9EDF1"},
		Glyph:    "#0A5C8F", Request: "#4A5966", Data: "#0A6FB5", Access: "#8045A8", Operations: "#6B7782",
		Badge:   "#18242F",
		Sans:    "Mermarch Sans, Source Sans 3, Helvetica, Arial, sans-serif",
		Mono:    "Mermarch Mono, JetBrains Mono, Menlo, monospace",
		Strokes: map[Line]Stroke{Request: {1.5, "solid"}, Data: {2, "solid"}, Access: {1.5, "dashed"}, Operations: {1.5, "dotted"}},
		Bands: map[string]Tint{"business": {"#FAF3E6", "#7A5200"}, "application": {"#EAF3EE", "#1C6245"}, "data": {"#E8F0F8", "#0A5585"},
			"platform": {"#EDEEF1", "#474E5C"}, "governance": {"#F4ECF5", "#6B3880"}},
		Regions:  []Tint{{"#DCEBDD", "#4C7A55"}, {"#F6E7C8", "#8F6A1E"}, {"#DDE6F3", "#4B6A98"}, {"#F1DFE4", "#93506A"}, {"#DDEDEE", "#3E7A80"}, {"#E9E3F1", "#6C5795"}},
		Radius:   6,
		Interact: Interact{"full", "hover", "on", 1, "normal"},
	}
}

//go:embed themes/*.mermarch
var presets embed.FS

// Presets lists the themes that come with the tool.
func Presets() []string {
	out := []string{"clean"}
	list, _ := presets.ReadDir("themes")
	for _, f := range list {
		out = append(out, strings.TrimSuffix(f.Name(), ".mermarch"))
	}
	return out
}

var hexColour = regexp.MustCompile(`^#[0-9A-Fa-f]{6}$`)
var fontList = regexp.MustCompile(`^[\pL\pN_ ,.'-]+$`)

type themer struct {
	t      Theme
	inside string   // files can't be read from outside this folder, when set
	chain  []string // files being extended, to catch loops
	layers map[string]string
	areas  []string
}

// LoadTheme reads a preset or a theme file, in the diagram language or JSON.
func LoadTheme(name, dir string) (Theme, error) {
	th := &themer{t: defaultTheme()}
	if err := th.load(name, dir); err != nil {
		return th.t, err
	}
	return th.finish(name)
}

func (th *themer) load(name, dir string) error {
	if name == "" || name == "default" || name == "clean" {
		return nil
	}
	if len(th.chain) > 8 || slices.Contains(th.chain, name+"\x00"+dir) {
		return fmt.Errorf("theme %s extends itself", name)
	}
	th.chain = append(th.chain, name+"\x00"+dir)
	if slices.Contains(Presets(), name) {
		src, _ := presets.ReadFile("themes/" + name + ".mermarch")
		stmts, err := syntax.ParseTheme(name, string(src))
		if err != nil {
			return err
		}
		return th.run(stmts, env{}, dir)
	}
	if filepath.Ext(name) == "" {
		hint := closest(name, Presets())
		if hint != "" {
			hint = ", did you mean `" + hint + "`?"
		} else {
			hint = ". Use " + strings.Join(Presets(), ", ") + " or a file name"
		}
		return fmt.Errorf("there's no theme called `%s`%s", name, hint)
	}
	path, src, err := th.read(name, dir, 1<<20)
	if err != nil {
		return err
	}
	if filepath.Ext(name) == ".json" {
		dec := json.NewDecoder(strings.NewReader(string(src)))
		dec.DisallowUnknownFields()
		if err := dec.Decode(&th.t); err != nil {
			return fmt.Errorf("theme %s: %w", filepath.Base(name), err)
		}
		return nil
	}
	stmts, err := syntax.ParseTheme(filepath.Base(name), string(src))
	if err != nil {
		return err
	}
	return th.run(stmts, env{}, filepath.Dir(path))
}

func (th *themer) read(name, dir string, limit int64) (string, []byte, error) {
	path := name
	if !filepath.IsAbs(path) {
		path = filepath.Join(dir, path)
	}
	path, err := filepath.EvalSymlinks(path)
	if err != nil {
		return "", nil, fmt.Errorf("can't read %s", name)
	}
	if th.inside != "" {
		if rel, err := filepath.Rel(th.inside, path); err != nil || rel == ".." || strings.HasPrefix(rel, "../") {
			return "", nil, fmt.Errorf("%s is outside the project folder", name)
		}
	}
	if st, err := os.Stat(path); err != nil || !st.Mode().IsRegular() || st.Size() > limit {
		return "", nil, fmt.Errorf("can't read %s, or it's too large", name)
	}
	b, err := os.ReadFile(path)
	if err != nil {
		return "", nil, fmt.Errorf("can't read %s", name)
	}
	return path, b, nil
}

// run applies theme statements in order. `extends` always goes first.
func (th *themer) run(stmts []syntax.Stmt, vars env, dir string) error {
	vars = maps.Clone(vars)
	for i, s := range stmts {
		if x, ok := s.(*syntax.Setting); ok && x.Name == "extends" {
			if i > 0 {
				for _, before := range stmts[:i] {
					if _, isLet := before.(*syntax.Let); !isLet {
						return syntax.Errorf(x.Pos, "`extends` goes first, because later lines change what it brings in")
					}
				}
			}
			v, err := one(x, vars)
			if err != nil {
				return err
			}
			if err := th.load(v, dir); err != nil {
				return syntax.Errorf(x.Pos, "%s", err)
			}
		}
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
		case *syntax.Let:
		case *syntax.Setting:
			if s.Name == "extends" {
				continue
			}
			if err := th.set(s, vars, dir); err != nil {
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
			for _, item := range v.list {
				inner := maps.Clone(vars)
				inner[s.Var] = item
				if err := th.run(s.Body, inner, dir); err != nil {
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
				if err := th.run(s.Body, vars, dir); err != nil {
					return err
				}
			}
		default:
			return fmt.Errorf("a theme can't hold elements or connections")
		}
	}
	return nil
}

func words(s *syntax.Setting, vars env) ([]string, error) {
	var out []string
	for _, a := range s.Args {
		v, err := text(a, vars)
		if err != nil {
			return nil, err
		}
		out = append(out, v)
	}
	return out, nil
}

func one(s *syntax.Setting, vars env) (string, error) {
	w, err := words(s, vars)
	if err == nil && (len(w) != 1 || s.Body != nil) {
		err = syntax.Errorf(s.Pos, "`%s` takes one value", s.Name)
	}
	if err != nil {
		return "", err
	}
	return w[0], nil
}

func colour(s *syntax.Setting, v string) error {
	if !hexColour.MatchString(v) {
		return syntax.Errorf(s.Pos, "`%s` isn't a colour. Write one like \"#0A6FB5\", or a name set with `let`", v)
	}
	return nil
}

func choice(s *syntax.Setting, v string, allowed []string) error {
	if slices.Contains(allowed, v) {
		return nil
	}
	return syntax.Errorf(s.Pos, "`%s` can be %s, not `%s`", s.Name, strings.Join(allowed, ", "), v)
}

var themeWords = []string{"paper", "ink", "muted", "border", "card", "glyph", "badge", "surfaces", "font", "radius", "density", "line", "layer", "regions", "style", "interact", "extends"}

func (th *themer) set(s *syntax.Setting, vars env, dir string) error {
	t := &th.t
	w, err := words(s, vars)
	if err != nil {
		return err
	}
	if s.Body != nil && s.Name != "line" && s.Name != "style" && s.Name != "interact" {
		return syntax.Errorf(s.Pos, "`%s` doesn't take a block", s.Name)
	}
	count := func(lo, hi int, what string) error {
		if len(w) < lo || len(w) > hi {
			return syntax.Errorf(s.Pos, "`%s` needs %s", s.Name, what)
		}
		return nil
	}
	colours := func(from int) error {
		for _, c := range w[from:] {
			if err := colour(s, c); err != nil {
				return err
			}
		}
		return nil
	}
	if dst := map[string]*string{"paper": &t.Paper, "ink": &t.Ink, "muted": &t.Muted, "border": &t.Border, "card": &t.Card, "glyph": &t.Glyph, "badge": &t.Badge}[s.Name]; dst != nil {
		if err := count(1, 1, "one colour"); err != nil {
			return err
		}
		*dst = w[0]
		return colours(0)
	}
	switch s.Name {
	case "surfaces":
		if err := count(2, 2, "two colours, for containers and the containers inside them"); err != nil {
			return err
		}
		t.Surfaces = [2]string{w[0], w[1]}
		return colours(0)
	case "regions":
		if err := count(1, 24, "one or more colours"); err != nil {
			return err
		}
		th.areas = w
		return colours(0)
	case "layer":
		if err := count(2, 2, "a layer and a colour, such as `layer data \"#0A5585\"`"); err != nil {
			return err
		}
		if err := choice(s, w[0], layerIDs()); err != nil {
			return err
		}
		if th.layers == nil {
			th.layers = map[string]string{}
		}
		th.layers[w[0]] = w[1]
		return colours(1)
	case "radius":
		if err := count(1, 1, "a number"); err != nil {
			return err
		}
		if t.Radius, err = strconv.ParseFloat(w[0], 64); err != nil || t.Radius < 0 || t.Radius > 16 {
			return syntax.Errorf(s.Pos, "`radius` needs a number from 0 to 16")
		}
	case "density":
		if err := count(1, 1, "`normal` or `compact`"); err != nil {
			return err
		}
		t.Compact = w[0] == "compact"
		return choice(s, w[0], []string{"normal", "compact"})
	case "font":
		return th.font(s, w, dir)
	case "line":
		if err := count(1, 1, "a line style and a block, such as `line data { width 2 }`"); err != nil {
			return err
		}
		return th.line(s, w[0], vars)
	case "interact":
		return th.interact(s, vars)
	case "style":
		r, err := styleBlock(s, w, vars)
		if err != nil {
			return err
		}
		t.rules = append(slices.Clip(t.rules), r)
	default:
		hint := closest(s.Name, themeWords)
		if hint != "" {
			hint = ", did you mean `" + hint + "`?"
		}
		return syntax.Errorf(s.Pos, "a theme can't set `%s`%s", s.Name, hint)
	}
	return nil
}

func (th *themer) interact(s *syntax.Setting, vars env) error {
	if len(s.Body) == 0 || len(s.Args) > 0 {
		return syntax.Errorf(s.Pos, "write `interact { flow hover; tooltips full }`")
	}
	i := &th.t.Interact
	for _, b := range s.Body {
		x, ok := b.(*syntax.Setting)
		if !ok {
			return syntax.Errorf(s.Pos, "`interact` holds only settings such as `flow hover`")
		}
		v, err := one(x, vars)
		if err != nil {
			return err
		}
		switch x.Name {
		case "tooltips":
			i.Tooltips, err = v, choice(x, v, []string{"full", "brief", "off"})
		case "flow":
			i.Flow, err = v, choice(x, v, []string{"hover", "always", "off"})
		case "highlight":
			i.Highlight, err = v, choice(x, v, []string{"on", "off"})
		case "speed":
			i.Speed, err = v, choice(x, v, []string{"slow", "normal", "fast"})
		case "reach":
			if i.Reach, err = strconv.Atoi(v); v == "all" {
				i.Reach, err = 0, nil
			} else if err != nil || i.Reach < 1 {
				err = syntax.Errorf(x.Pos, "`reach` needs a number of steps, or `all`")
			}
		default:
			err = syntax.Errorf(x.Pos, "`interact` can set tooltips, flow, highlight, reach and speed, not `%s`", x.Name)
		}
		if err != nil {
			return err
		}
	}
	return nil
}

func layerIDs() []string {
	var out []string
	for _, l := range Layers {
		out = append(out, l.ID)
	}
	return out
}

func (th *themer) font(s *syntax.Setting, w []string, dir string) error {
	usage := syntax.Errorf(s.Pos, "write `font sans \"Name\" \"regular.ttf\" \"semibold.ttf\"`, with an italic file after them if you have one, or `font mono \"Name\" \"regular.ttf\"`")
	if len(w) < 2 || (w[0] != "sans" && w[0] != "mono") {
		return usage
	}
	files := map[string][]string{"sans": {"sans", "semibold", "italic"}, "mono": {"mono"}}[w[0]]
	if len(w) != 2 && len(w) != 2+len(files) && !(w[0] == "sans" && len(w) == 4) {
		return usage
	}
	if !fontList.MatchString(w[1]) {
		return syntax.Errorf(s.Pos, "`%s` isn't a plain font name", w[1])
	}
	th.t.Fonts = maps.Clone(th.t.Fonts)
	if th.t.Fonts == nil {
		th.t.Fonts = map[string][]byte{}
	}
	for i, k := range files {
		delete(th.t.Fonts, k)
		if len(w) <= 2+i {
			continue
		}
		_, b, err := th.read(w[2+i], dir, 8<<20)
		if err != nil {
			return syntax.Errorf(s.Pos, "%s", err)
		}
		th.t.Fonts[k] = b
	}
	if w[0] == "sans" {
		th.t.Sans = w[1]
	} else {
		th.t.Mono = w[1]
	}
	return nil
}

func (th *themer) line(s *syntax.Setting, name string, vars env) error {
	l, ok := lineNames[strings.ToLower(name)]
	if !ok {
		return syntax.Errorf(s.Pos, "`line` can be requests, data, access, operations, not `%s`", name)
	}
	if len(s.Body) == 0 {
		return syntax.Errorf(s.Pos, "`line %s` needs a block with `colour`, `width` or `dash`", name)
	}
	th.t.Strokes = maps.Clone(th.t.Strokes)
	st := th.t.Strokes[l]
	for _, b := range s.Body {
		x, ok := b.(*syntax.Setting)
		if !ok {
			return syntax.Errorf(s.Pos, "a line block holds only `colour`, `width` and `dash`")
		}
		v, err := one(x, vars)
		if err != nil {
			return err
		}
		switch x.Name {
		case "colour", "color":
			err = colour(x, v)
			*map[Line]*string{Request: &th.t.Request, Data: &th.t.Data, Access: &th.t.Access, Operations: &th.t.Operations}[l] = v
		case "width":
			if st.Width, err = strconv.ParseFloat(v, 64); err != nil || st.Width < .75 || st.Width > 4 {
				err = syntax.Errorf(x.Pos, "`width` needs a number from 0.75 to 4")
			}
		case "dash":
			st.Dash, err = v, choice(x, v, Dashes)
		default:
			err = syntax.Errorf(x.Pos, "a line can set `colour`, `width` and `dash`, not `%s`", x.Name)
		}
		if err != nil {
			return err
		}
	}
	th.t.Strokes[l] = st
	return nil
}

var styleFields = []string{"tag", "layer", "status", "domain", "owner", "tone"}

func styleBlock(s *syntax.Setting, w []string, vars env) (styleRule, error) {
	r := styleRule{pos: s.Pos}
	switch {
	case len(w) == 0 || len(w) > 2 || s.Body == nil:
		return r, syntax.Errorf(s.Pos, "write `style dataset { ... }`, `style tag \"name\" { ... }` or a name of your own")
	case len(w) == 2:
		if !slices.Contains(styleFields, w[0]) {
			return r, syntax.Errorf(s.Pos, "`style` can pick by %s, not `%s`", strings.Join(styleFields, ", "), w[0])
		}
		r.field, r.value = w[0], w[1]
	case w[0] == "all" || w[0] == "containers":
		r.field = w[0]
	default:
		r.field, r.value = "name", w[0]
		if _, ok := Kinds[w[0]]; ok || w[0] == "azure" {
			r.field = "kind"
		}
	}
	for _, b := range s.Body {
		x, ok := b.(*syntax.Setting)
		if !ok {
			return r, syntax.Errorf(s.Pos, "a style block holds only settings such as `look bar`")
		}
		if x.Name == "hide" {
			v, err := words(x, vars)
			if err != nil {
				return r, err
			}
			r.Hide, r.hides = nil, true
			for _, h := range v {
				if h == "nothing" {
					continue
				}
				if err := choice(x, h, []string{"icon", "detail", "meta", "nothing"}); err != nil {
					return r, err
				}
				r.Hide = append(r.Hide, h)
			}
			continue
		}
		v, err := one(x, vars)
		if err != nil {
			return r, err
		}
		switch x.Name {
		case "look":
			r.Look, err = v, choice(x, v, Looks)
		case "shape":
			r.Shape, err = v, choice(x, v, NodeForms)
		case "dash":
			r.Dash, err = v, choice(x, v, Dashes)
		case "texture":
			r.Texture, err = v, choice(x, v, Textures)
		case "opacity":
			if r.Opacity, err = strconv.ParseFloat(v, 64); err != nil || r.Opacity < .1 || r.Opacity > 1 {
				err = syntax.Errorf(x.Pos, "`opacity` needs a number from 0.1 to 1")
			}
		case "icon":
			r.Icon = v
		case "key":
			r.key = v
		case "fill":
			r.Fill, err = v, colour(x, v)
		case "border":
			r.Border, err = v, colour(x, v)
		case "ink":
			r.Ink, err = v, colour(x, v)
		case "accent":
			r.Accent, err = v, colour(x, v)
		default:
			all := []string{"look", "shape", "fill", "border", "ink", "accent", "dash", "texture", "opacity", "icon", "hide", "key"}
			err = syntax.Errorf(x.Pos, "a style can set %s, not `%s`", strings.Join(all, ", "), x.Name)
		}
		if err != nil {
			return r, err
		}
	}
	return r, nil
}

func (th *themer) finish(name string) (Theme, error) {
	t := &th.t
	if len(th.layers) > 0 {
		t.Bands = maps.Clone(t.Bands)
		for k, c := range th.layers {
			t.Bands[k] = Tint{Mix(t.Paper, c, .1), c}
		}
	}
	if len(th.areas) > 0 {
		t.Regions = nil
		for _, c := range th.areas {
			t.Regions = append(t.Regions, Tint{Mix(t.Paper, c, .22), c})
		}
	}
	if name == "" {
		name = "in this file"
	}
	return *t, t.check(filepath.Base(name))
}

func (t Theme) check(name string) error {
	for _, c := range [][2]string{{"paper", t.Paper}, {"ink", t.Ink}, {"muted", t.Muted}, {"border", t.Border}, {"card", t.Card}, {"surfaces 1", t.Surfaces[0]},
		{"surfaces 2", t.Surfaces[1]}, {"glyph", t.Glyph}, {"request", t.Request}, {"data", t.Data}, {"access", t.Access}, {"operations", t.Operations}, {"badge", t.Badge}} {
		if !hexColour.MatchString(c[1]) {
			return fmt.Errorf("theme %s: %s must be a colour like #18242F, not %q", name, c[0], c[1])
		}
	}
	if !fontList.MatchString(t.Sans) || !fontList.MatchString(t.Mono) {
		return fmt.Errorf("theme %s: fonts must be a plain list of names", name)
	}
	need := func(what, c, bg string, least float64) error {
		if r := Contrast(c, bg); r < least {
			return fmt.Errorf("theme %s: %s %s on %s has contrast %.1f, it needs %.1f", name, what, c, bg, r, least)
		}
		return nil
	}
	for _, bg := range []string{t.Paper, t.Card, t.Surfaces[0], t.Surfaces[1]} {
		for _, c := range []struct {
			name, v string
			min     float64
		}{{"ink", t.Ink, 4.5}, {"muted", t.Muted, 4.5}, {"glyph", t.Glyph, 3}, {"request", t.Request, 3}, {"data", t.Data, 3}, {"access", t.Access, 3}, {"operations", t.Operations, 3}} {
			if err := need(c.name, c.v, bg, c.min); err != nil {
				return err
			}
		}
	}
	for _, id := range layerIDs() {
		if err := need("layer "+id, t.Bands[id].Ink, t.Bands[id].Fill, 4.5); err != nil {
			return err
		}
		if err := need("muted text in layer "+id, t.Muted, t.Bands[id].Fill, 4.5); err != nil {
			return err
		}
	}
	for _, r := range t.Regions {
		if err := need("ink", t.Ink, r.Fill, 4.5); err != nil {
			return err
		}
		if err := need("region", r.Ink, t.Paper, 3); err != nil {
			return err
		}
	}
	// Lines must differ without colour, for print and colour blindness.
	all := []Line{Request, Data, Access, Operations}
	for i, a := range all {
		for _, b := range all[i+1:] {
			x, y := t.Strokes[a], t.Strokes[b]
			if x.Dash == y.Dash && math.Abs(x.Width-y.Width) < .5-1e-9 {
				return fmt.Errorf("theme %s: %s and %s lines differ only in colour, change the dash or make the widths differ by 0.5", name, strings.ToLower(string(a)), strings.ToLower(string(b)))
			}
		}
	}
	return nil
}

// Dress settles how every element looks. A theme chosen on the command line
// replaces the drawing's own. The fallback comes from the config file.
func (d *Diagram) Dress(chosen, fallback, fallbackDir string) (Theme, error) {
	th := &themer{t: defaultTheme()}
	name := chosen
	var err error
	switch {
	case chosen != "":
		err = th.load(chosen, "")
	case d.Theme != "":
		name, th.inside = d.Theme, d.root
		if err = th.load(d.Theme, d.ThemeDir); err != nil {
			if _, placed := err.(*syntax.Error); !placed {
				err = syntax.Errorf(d.themePos, "%s", err)
			}
		}
	default:
		name = fallback
		err = th.load(fallback, fallbackDir)
	}
	if err != nil {
		return th.t, err
	}
	th.inside, th.chain = d.root, nil
	for _, s := range d.settings {
		if chosen != "" && s.s.Name != "style" && s.s.Name != "interact" {
			continue
		}
		if err := th.run([]syntax.Stmt{s.s}, s.env, s.dir); err != nil {
			return th.t, err
		}
	}
	t, err := th.finish(name)
	if err != nil {
		return t, err
	}
	return t, d.paint(&t)
}

func (d *Diagram) paint(t *Theme) error {
	d.Compact, d.Keys = t.Compact, nil
	named := map[string]bool{}
	var names []string
	for _, r := range t.rules {
		if r.field == "name" && !named[r.value] {
			named[r.value] = true
			names = append(names, r.value)
		}
	}
	order := []string{"all", "containers", "kind", "layer", "domain", "owner", "tone", "tag", "status", "name"}
	rules := slices.Clone(t.rules)
	slices.SortStableFunc(rules, func(a, b styleRule) int { return slices.Index(order, a.field) - slices.Index(order, b.field) })
	used := make([]bool, len(rules))
	var bad error
	d.Root.Walk(func(n *Node) {
		if bad != nil {
			return
		}
		inside := len(n.Children) > 0
		s := Style{names: n.Style.names}
		var from syntax.Pos
		for _, want := range s.names {
			if !named[want] {
				hint := closest(want, names)
				if hint != "" {
					hint = ", did you mean `" + hint + "`?"
				}
				bad = syntax.Errorf(n.Pos, "`%s` uses a style called `%s`, which isn't defined%s", n.ID, want, hint)
				return
			}
		}
		for i, r := range rules {
			hit := false
			switch r.field {
			case "all":
				hit = !inside
			case "containers":
				hit = inside
			case "kind":
				hit = n.Kind == r.value || strings.HasPrefix(n.Kind, r.value+".")
			case "layer":
				hit = !inside && n.Layer == r.value
			case "domain":
				hit = !inside && n.Domain == r.value
			case "owner":
				hit = !inside && n.Owner == r.value
			case "tone":
				hit = n.Tone == r.value
			case "status":
				hit = n.Status == r.value
			case "tag":
				hit = slices.Contains(n.Tags, r.value)
			case "name":
				hit = slices.Contains(s.names, r.value)
			}
			if !hit {
				continue
			}
			used[i] = true
			if r.Ink != "" || r.Fill != "" {
				from = r.pos
			}
			s.add(r.Style)
		}
		s.add(n.own)
		if n.Icon == "" {
			n.Icon = s.Icon
		}
		if inside {
			// Containers keep one shape, so the way things nest stays clear.
			s.Look, s.Shape, s.Hide = "", "", nil
		}
		bad = s.settle(t, from, inside)
		n.Style = s
	})
	if bad != nil {
		return bad
	}
	for i, r := range rules {
		if r.key != "" && used[i] {
			k := r.Style
			if err := k.settle(t, r.pos, false); err != nil {
				return err
			}
			d.Keys = append(d.Keys, Key{r.key, k})
		}
		if r.field == "name" && !used[i] {
			if hint := closest(r.value, slices.Sorted(maps.Keys(Kinds))); hint != "" {
				d.Warnings = append(d.Warnings, fmt.Sprintf("%s: nothing uses the style `%s`, did you mean the kind `%s`?", r.pos, r.value, hint))
			}
		}
	}
	return nil
}

func (s *Style) add(o Style) {
	for _, f := range []struct{ to, from *string }{{&s.Look, &o.Look}, {&s.Shape, &o.Shape}, {&s.Dash, &o.Dash}, {&s.Icon, &o.Icon}, {&s.Texture, &o.Texture},
		{&s.Fill, &o.Fill}, {&s.Border, &o.Border}, {&s.Ink, &o.Ink}, {&s.Accent, &o.Accent}} {
		if *f.from != "" {
			*f.to = *f.from
		}
	}
	if o.Opacity > 0 {
		s.Opacity = o.Opacity
	}
	if o.hides {
		s.Hide = o.Hide
	}
}

// settle fills in what a style leaves open, and keeps text readable.
func (s *Style) settle(t *Theme, pos syntax.Pos, container bool) error {
	if s.Accent == "" {
		s.Accent = t.Glyph
	}
	bg := t.Card
	switch s.Look {
	case "solid":
		if s.Fill == "" {
			s.Fill = s.Accent
		}
		if s.Border == "" {
			s.Border = s.Fill
		}
	case "outline", "plain":
		if s.Border == "" {
			s.Border = s.Accent
		}
		if s.Fill == "" {
			bg = t.Surfaces[0]
		}
	}
	if s.Fill == "" && s.Look != "outline" && s.Look != "plain" && !container {
		s.Fill = t.Card
	}
	if container && s.Fill == "" {
		bg = t.Surfaces[0]
	}
	if s.Fill != "" {
		bg = s.Fill
		// What's behind shows through, so text is checked against the mix.
		if s.Opacity > 0 {
			bg = Mix(t.Surfaces[0], s.Fill, s.Opacity)
		}
	}
	if s.Border == "" {
		s.Border = t.Border
	}
	if s.Ink != "" {
		if r := Contrast(s.Ink, bg); r < 4.5 {
			return syntax.Errorf(pos, "ink %s on %s has contrast %.1f, it needs 4.5. Leave `ink` out to have one chosen", s.Ink, bg, r)
		}
	} else if s.Ink = t.Ink; Contrast(s.Ink, bg) < 4.5 {
		s.Ink = On(bg)
	}
	if s.Texture != "" && s.Texture != "none" {
		// The marks are as strong as they can be with the words still readable.
		// Small text drops its softer colour, which leaves room for stronger marks.
		to := s.Accent
		if Contrast(to, bg) < 1.5 {
			to = s.Ink
		}
		for part := .24; ; part -= .04 {
			if s.Mark = Mix(bg, to, part); Contrast(s.Ink, s.Mark) >= 4.5 {
				break
			}
			if part < .1 {
				// No room on this side, so the marks lean away from the words.
				s.Mark = Mix(bg, On(s.Ink), .2)
				break
			}
		}
		s.Muted = s.Ink
	} else if s.Muted = t.Muted; Contrast(s.Muted, bg) < 4.5 {
		s.Muted = s.Ink
	}
	if s.Glyph = s.Accent; Contrast(s.Glyph, bg) < 3 {
		s.Glyph = s.Ink
	}
	return nil
}

// Hides reports whether a part of the card is left out.
func (n *Node) Hides(part string) bool { return slices.Contains(n.Style.Hide, part) }

func (n *Node) HasIcon() bool {
	return !n.Hides("icon") && (n.Icon != "" || Kinds[n.Kind].Glyph != "")
}

// On picks white or black, whichever reads better on a colour.
func On(bg string) string {
	if Contrast("#FFFFFF", bg) >= 4.5 {
		return "#FFFFFF"
	}
	return "#000000"
}

// Mix moves a colour part of the way towards another.
func Mix(a, b string, part float64) string {
	x, _ := strconv.ParseUint(a[1:], 16, 32)
	y, _ := strconv.ParseUint(b[1:], 16, 32)
	out := uint64(0)
	for _, s := range []uint{16, 8, 0} {
		p, q := float64(x>>s&255), float64(y>>s&255)
		out |= uint64(math.Round(p+(q-p)*part)) << s
	}
	return fmt.Sprintf("#%06X", out)
}

func Contrast(a, b string) float64 {
	x, y := luminance(a), luminance(b)
	return (max(x, y) + 0.05) / (min(x, y) + 0.05)
}

// Dark reports whether a colour is better with light text on it.
func Dark(c string) bool { return luminance(c) < .18 }

func luminance(c string) float64 {
	v, _ := strconv.ParseUint(c[1:], 16, 32)
	f := func(n uint64) float64 {
		s := float64(n&255) / 255
		if s <= 0.04045 {
			return s / 12.92
		}
		return math.Pow((s+0.055)/1.055, 2.4)
	}
	return 0.2126*f(v>>16) + 0.7152*f(v>>8) + 0.0722*f(v)
}
