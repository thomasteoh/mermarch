// Command mermarch draws architecture diagrams from text, alone or in Markdown.
package main

import (
	"crypto/sha256"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"html"
	"io"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"mermarch/internal/document"
	"mermarch/internal/layout"
	"mermarch/internal/model"
	"mermarch/internal/render"
)

const usage = `mermarch draws architecture diagrams from text.

  mermarch render FILE [-o OUT]        write svg, png, pdf, html or mermaid
  mermarch md FILE [-o OUT]            replace mermarch blocks in Markdown
  mermarch table NAME FILE             write a Markdown table: glossary, entities, columns or metrics
  mermarch refs FILE                   list a drawing's references as JSON
  mermarch check FILE                  fail if metrics clash, or titles would print too small on A4

Use - as FILE to read from standard input. Options:
`

type config struct {
	Theme string            `json:"theme"`
	Icons map[string]string `json:"icons"`
}

type options struct {
	out, format, theme, dir, assets, name string
	line, hops                            int
	cfg                                   config
	cfgDir                                string
	strict                                bool
	noRefs                                bool
	cited                                 *[]model.Ref // filled in for md, which lists them itself
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		if !errors.Is(err, flag.ErrHelp) {
			fmt.Fprintln(os.Stderr, "mermarch:", err)
		}
		os.Exit(1)
	}
}

func run(args []string) error {
	var o options
	fs := flag.NewFlagSet("mermarch", flag.ContinueOnError)
	fs.StringVar(&o.out, "o", "", "output file, standard output if not set")
	fs.StringVar(&o.format, "format", "", "svg, png, pdf, html or mermaid, taken from -o if not set")
	fs.StringVar(&o.theme, "theme", "", "clean, dark, print, blueprint, soft or a theme file, wins over the drawing's own")
	fs.StringVar(&o.dir, "dir", "", "folder that includes are read from, the file's folder if not set")
	fs.StringVar(&o.assets, "assets", "", "md only, folder for images, next to the output if not set")
	fs.StringVar(&o.name, "name", "", "name shown in error messages when reading standard input")
	fs.BoolVar(&o.noRefs, "no-refs", false, "leave the list of references off, for a document that prints its own")
	fs.IntVar(&o.hops, "hops", 3, "html only, how many steps a focus view shows")
	fs.IntVar(&o.line, "line", 1, "line number of the first line, for error messages")
	fs.Usage = func() { fmt.Fprint(os.Stderr, usage); fs.PrintDefaults() }
	if len(args) == 0 {
		fs.Usage()
		return flag.ErrHelp
	}
	cmd := args[0]
	var files []string
	for rest := args[1:]; len(rest) > 0; {
		if err := fs.Parse(rest); err != nil {
			return err
		}
		if rest = fs.Args(); len(rest) > 0 {
			files, rest = append(files, rest[0]), rest[1:]
		}
	}
	if cmd != "render" && cmd != "md" && cmd != "check" && cmd != "refs" && cmd != "table" {
		fs.Usage()
		return flag.ErrHelp
	}
	table := ""
	if cmd == "table" && len(files) == 2 {
		table, files = files[0], files[1:]
		if !slices.Contains(model.Tables, table) {
			return fmt.Errorf("there's no table called %s, use %s", table, strings.Join(model.Tables, ", "))
		}
	} else if cmd == "table" {
		return fmt.Errorf("table takes a name and a file, such as `mermarch table glossary FILE`")
	}
	if len(files) != 1 {
		return fmt.Errorf("%s takes one file", cmd)
	}
	var src []byte
	var err error
	if files[0] == "-" {
		src, err = io.ReadAll(os.Stdin)
		if o.name == "" {
			o.name = "input"
		}
	} else {
		src, err = os.ReadFile(files[0])
		o.name = files[0]
		if o.dir == "" {
			o.dir = filepath.Dir(files[0])
		}
	}
	if err != nil {
		return err
	}
	if o.dir == "" {
		o.dir = "."
	}
	if err := o.loadConfig(); err != nil {
		return err
	}
	if cmd == "md" {
		return markdown(string(src), o)
	}
	if cmd == "check" {
		if err := review(string(src), o); err != nil {
			return err
		}
		o.strict, o.format, o.out = true, "svg", os.DevNull
	}
	if cmd == "table" {
		b, err := register(string(src), table, o)
		if err != nil {
			return err
		}
		return write(o.out, b)
	}
	if cmd == "refs" {
		o.format = "refs"
	}
	if o.format == "" {
		o.format = strings.TrimPrefix(filepath.Ext(o.out), ".")
		if o.format == "" {
			o.format = "svg"
		}
	}
	b, err := draw(string(src), o.format, o)
	if err != nil {
		return err
	}
	return write(o.out, b)
}

// loadConfig reads the nearest mermarch.json, looking up from the source folder.
func (o *options) loadConfig() error {
	dir, err := filepath.Abs(o.dir)
	if err != nil {
		return err
	}
	for {
		b, err := os.ReadFile(filepath.Join(dir, "mermarch.json"))
		if err == nil {
			o.cfgDir = dir
			if err := json.Unmarshal(b, &o.cfg); err != nil {
				return fmt.Errorf("%s: %w", filepath.Join(dir, "mermarch.json"), err)
			}
			for k, v := range o.cfg.Icons {
				if !filepath.IsAbs(v) {
					o.cfg.Icons[k] = filepath.Join(dir, v)
				}
			}
			return nil
		}
		if filepath.Dir(dir) == dir {
			return nil
		}
		dir = filepath.Dir(dir)
	}
}

func write(path string, b []byte) error {
	if path == "" {
		_, err := os.Stdout.Write(b)
		return err
	}
	return os.WriteFile(path, b, 0o644)
}

// register writes one of the model's tables. It ignores `only` and `depth`,
// because a register has to be complete.
func register(src, table string, o options) ([]byte, error) {
	d, err := model.LoadDepth(o.name, strings.Repeat("\n", max(0, o.line-1))+src, o.dir, 0)
	if err != nil {
		return nil, err
	}
	return []byte(d.Register(table)), nil
}

// review reports clashes in meaning, and fails if any are certain.
func review(src string, o options) error {
	d, err := model.LoadDepth(o.name, src, o.dir, 0)
	if err != nil {
		return err
	}
	bad := 0
	for _, f := range d.Review() {
		word := "warning"
		if f.Fatal {
			word = "problem"
			bad++
		}
		fmt.Fprintf(os.Stderr, "mermarch: %s: %s\n", word, f.Text)
	}
	if bad > 0 {
		return fmt.Errorf("%s: %d of those need fixing", o.name, bad)
	}
	return nil
}

func draw(src, format string, o options) ([]byte, error) {
	d, err := model.Load(o.name, strings.Repeat("\n", max(0, o.line-1))+src, o.dir)
	if err != nil {
		return nil, err
	}
	if len(d.Root.Children) == 0 {
		return nil, fmt.Errorf("%s: nothing to draw", o.name)
	}
	theme, err := d.Dress(o.theme, o.cfg.Theme, o.cfgDir)
	if err != nil {
		return nil, err
	}
	if o.cited != nil {
		*o.cited = d.Cited()
	}
	if format == "refs" {
		return json.Marshal(append([]model.Ref{}, d.Cited()...))
	}
	measure, err := render.MeasureIn(theme)
	if err != nil {
		return nil, err
	}
	if len(theme.Fonts) == 0 && !strings.HasPrefix(theme.Sans, "Mermarch Sans") {
		fmt.Fprintf(os.Stderr, "mermarch: warning: %s: the theme names a font without its files, so words may not fit their cards\n", o.name)
	}
	for _, w := range d.Warnings {
		fmt.Fprintln(os.Stderr, "mermarch: warning:", w)
	}
	for _, w := range d.Notes {
		fmt.Fprintf(os.Stderr, "mermarch: note: %s: %s\n", o.name, w)
	}
	switch format {
	case "mermaid", "mmd":
		return []byte(render.Mermaid(d, d.Direction, theme)), nil
	case "html":
		return interactive(src, d, theme, measure, o)
	case "svg", "png", "pdf":
	default:
		return nil, fmt.Errorf("can't write %q, use svg, png, pdf, html or mermaid", format)
	}
	r, err := layout.Run(d, measure)
	if err != nil {
		return nil, err
	}
	svg, w, h, warn := render.SVG(d, r, render.Options{Theme: theme, Measure: measure, Icons: o.cfg.Icons, NoRefs: o.noRefs, EmbedFonts: format == "svg"})
	for _, w := range append(r.Warnings, warn...) {
		fmt.Fprintf(os.Stderr, "mermarch: warning: %s: %s\n", o.name, w)
	}
	// Card titles are 14px. Under about 6pt in print they stop being readable.
	if pt := 14 * 0.75 * min(1, layout.PageW/w, layout.PageH/h); pt < 6 {
		msg := fmt.Sprintf("%s: titles will print at %.1fpt on A4, use `lines`, `depth` or `only` to show less", o.name, pt)
		if o.strict && (d.MinText == 0 || pt < d.MinText) {
			return nil, fmt.Errorf("%s, or allow it with `min_text %.1f`", msg, math.Floor(pt*10)/10)
		}
		if d.MinText == 0 || pt < d.MinText {
			fmt.Fprintln(os.Stderr, "mermarch: warning:", msg)
		}
	}
	if format == "svg" {
		return []byte(svg), nil
	}
	return render.Convert(svg, format, min(1, layout.PageW/w, layout.PageH/h), theme)
}

// interactive draws every view of the model into one page.
func interactive(src string, d *model.Diagram, theme render.Theme, measure layout.Measure, o options) ([]byte, error) {
	src = strings.Repeat("\n", max(0, o.line-1)) + src
	full, err := model.LoadDepth(o.name, src, o.dir, 0)
	if err != nil {
		return nil, err
	}
	if _, err := full.Dress(o.theme, o.cfg.Theme, o.cfgDir); err != nil {
		return nil, err
	}
	levels := 0
	full.Root.Walk(func(n *model.Node) {
		l := 0
		for p := n; p.Parent != nil; p = p.Parent {
			l++
		}
		levels = max(levels, l)
	})
	page := render.Page{Keys: full.Keys, Lines: d.Lines, Model: full, Theme: theme, Start: d.View, Focus: d.FocusID, Depth: d.Depth(), Icons: map[string]string{}}
	said := map[string]bool{} // each view repeats the same warnings
	draw := func(v *model.Diagram, kind, id string, depth int) error {
		if _, err := v.Dress(o.theme, o.cfg.Theme, o.cfgDir); err != nil {
			return err
		}
		r, err := layout.Run(v, measure)
		if err != nil {
			return err
		}
		svg, w, h, warn := render.SVG(v, r, render.Options{Theme: theme, Measure: measure, Icons: o.cfg.Icons, Prefix: id + "-", Bare: true, Shared: page.Icons})
		for _, w := range append(r.Warnings, warn...) {
			if !said[w] {
				said[w] = true
				fmt.Fprintf(os.Stderr, "mermarch: warning: %s: %s\n", o.name, w)
			}
		}
		page.Views = append(page.Views, render.View{Kind: kind, Depth: depth, Root: v.FocusID, SVG: svg, W: w, H: h})
		return nil
	}
	add := func(kind string, depth int) error {
		v, err := model.LoadDepth(o.name, src, o.dir, depth)
		if err != nil {
			return err
		}
		v.View, v.FocusID, v.Screen = kind, "", true
		return draw(v, kind, fmt.Sprintf("%s%d", kind, depth), depth)
	}
	for l := 1; l <= min(levels, 5); l++ {
		depth := l
		if l == levels {
			depth = 0
		}
		if err := add("flow", depth); err != nil {
			return nil, err
		}
	}
	kinds := []string{"layers", "map"}
	if len(full.Columns) > 0 {
		kinds = append(kinds, "board")
	}
	for _, k := range kinds {
		if err := add(k, 0); err != nil {
			return nil, err
		}
	}
	// Every element gets its own point of view, drawn ahead of time by the same
	// layout as print, so the page needs no layout code of its own.
	var all []*model.Node
	full.Root.Walk(func(n *model.Node) { all = append(all, n) })
	if len(all) > maxFocus {
		fmt.Fprintf(os.Stderr, "mermarch: warning: %s: over %d elements, so the page leaves out focus views\n", o.name, maxFocus)
		all = nil
	}
	for i, n := range all {
		if err := draw(full.Focus(n, o.hops), "focus", fmt.Sprintf("f%d", i), 0); err != nil {
			return nil, err
		}
	}
	return render.HTML(page)
}

// maxFocus keeps a page to a few megabytes.
const maxFocus = 250

func markdown(src string, o options) error {
	if o.format == "" {
		o.format = "svg"
	}
	assets := o.assets
	if assets == "" {
		assets = filepath.Join(filepath.Dir(o.out), "diagrams")
	}
	base := o.name
	one := func(b document.Block) (string, error) {
		bo := o
		bo.name, bo.line = base, b.Line
		if t := b.Attrs["table"]; t != "" {
			if !slices.Contains(model.Tables, t) {
				return "", fmt.Errorf("%s:%d: there's no table called %s, use %s", base, b.Line, t, strings.Join(model.Tables, ", "))
			}
			s, err := register(b.Source, t, bo)
			return strings.TrimRight(string(s), "\n"), err
		}
		img, err := draw(b.Source, o.format, bo)
		if err != nil {
			return "", err
		}
		caption := b.Attrs["caption"]
		if o.format == "mermaid" {
			s := "```mermaid\n" + string(img) + "```"
			if caption != "" {
				s += "\n\n*" + caption + "*"
			}
			return s, nil
		}
		name := b.ID
		if name == "" {
			name = fmt.Sprintf("diagram-%x", sha256.Sum256([]byte(b.Source)))[:20]
		}
		name = strings.NewReplacer(":", "-", "/", "-").Replace(name) + "." + o.format
		if err := os.MkdirAll(assets, 0o755); err != nil {
			return "", err
		}
		path := filepath.Join(assets, name)
		if err := os.WriteFile(path, img, 0o644); err != nil {
			return "", err
		}
		if rel, err := filepath.Rel(filepath.Dir(o.out), path); err == nil {
			path = filepath.ToSlash(rel)
		}
		if o.format == "html" {
			height := b.Attrs["height"]
			if height == "" {
				height = "620"
			}
			s := fmt.Sprintf("<iframe src=\"%s\" title=\"%s\" style=\"width:100%%;height:%spx;border:0\" loading=\"lazy\"></iframe>",
				html.EscapeString(path), html.EscapeString(caption), html.EscapeString(strings.TrimSuffix(height, "px")))
			if caption != "" {
				s += "\n\n*" + caption + "*"
			}
			return s, nil
		}
		s := fmt.Sprintf("![%s](<%s>)", strings.NewReplacer("[", `\[`, "]", `\]`).Replace(caption), path)
		var at []string
		if b.ID != "" {
			at = append(at, "#"+b.ID)
		}
		if w := b.Attrs["width"]; w != "" {
			at = append(at, "width="+w)
		}
		if len(at) > 0 {
			s += "{" + strings.Join(at, " ") + "}"
		}
		return s, nil
	}
	out, err := document.Replace(src, func(b document.Block) (string, error) {
		var cited []model.Ref
		o.cited, o.noRefs = &cited, true
		s, err := one(b)
		if err != nil || o.format == "html" { // the page lists its own
			return s, err
		}
		for i, r := range cited {
			text := r.Raw
			if text == "" {
				text = "<" + r.URL + ">"
			} else if r.URL != "" {
				text = "[" + text + "](" + r.URL + ")"
			}
			s += map[bool]string{true: "\n\n", false: "  \n"}[i == 0] + "<sup>" + r.Mark + "</sup> " + text
		}
		return s, nil
	})
	if err != nil {
		return err
	}
	return write(o.out, []byte(out))
}
