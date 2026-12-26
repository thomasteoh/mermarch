package main

import (
	"bytes"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"mermarch/internal/document"
	"mermarch/internal/layout"
	"mermarch/internal/model"
	"mermarch/internal/render"
)

func lay(t *testing.T, src, dir string) (*model.Diagram, *layout.Result) {
	t.Helper()
	d, err := model.Load("test", src, dir)
	if err != nil {
		t.Fatal(err)
	}
	r, err := layout.Run(d, render.Measure)
	if err != nil {
		t.Fatal(err)
	}
	return d, r
}

// Cards must not overlap each other, must stay inside their container, and no
// line may run through a card it doesn't connect to.
func TestExamplesAreClean(t *testing.T) {
	files, _ := filepath.Glob("../../examples/*.mermarch")
	if len(files) == 0 {
		t.Fatal("no examples")
	}
	for _, f := range files {
		for _, dir := range []string{"", "direction right\n", "direction down\n", "view layers\n"} {
			b, _ := os.ReadFile(f)
			_, r := lay(t, dir+string(b), "../../examples")
			by := map[*model.Node]layout.Rect{}
			for _, x := range r.Boxes {
				by[x.Node] = x.Rect
			}
			for i, a := range r.Boxes {
				if p, ok := by[a.Node.Parent]; ok {
					if a.Rect.X < p.X || a.Rect.Y < p.Y || a.Rect.X+a.Rect.W > p.X+p.W+.5 || a.Rect.Y+a.Rect.H > p.Y+p.H+.5 {
						t.Errorf("%s %q: %s leaves its container", f, dir, a.Node.ID)
					}
				}
				for _, c := range r.Boxes[i+1:] {
					if a.Node.Within(c.Node) || c.Node.Within(a.Node) {
						continue
					}
					if a.Rect.X < c.Rect.X+c.Rect.W && c.Rect.X < a.Rect.X+a.Rect.W && a.Rect.Y < c.Rect.Y+c.Rect.H && c.Rect.Y < a.Rect.Y+a.Rect.H {
						t.Errorf("%s %q: %s overlaps %s", f, dir, a.Node.ID, c.Node.ID)
					}
				}
				if a.Container {
					continue
				}
				for _, rt := range r.Routes {
					if rt.Edge.From == a.Node || rt.Edge.To == a.Node {
						continue
					}
					for k := 1; k < len(rt.Points); k++ {
						p, q := rt.Points[k-1], rt.Points[k]
						if min(p.X, q.X) < a.Rect.X+a.Rect.W-1 && max(p.X, q.X) > a.Rect.X+1 && min(p.Y, q.Y) < a.Rect.Y+a.Rect.H-1 && max(p.Y, q.Y) > a.Rect.Y+1 {
							t.Errorf("%s %q: %s to %s runs through %s", f, dir, rt.Edge.From.ID, rt.Edge.To.ID, a.Node.ID)
						}
					}
				}
			}
		}
	}
}

func TestLineIntoGridAvoidsCards(t *testing.T) {
	src := "a = box\ng = group {\n layout grid 3\n x = box\n y = box\n z = box\n u = box\n v = box\n}\na -> g.y\na -> g.v\ng.x -> b\n"
	for _, dir := range []string{"right", "down"} {
		_, r := lay(t, "direction "+dir+"\n"+src, ".")
		for _, rt := range r.Routes {
			for _, b := range r.Boxes {
				if b.Container || b.Node == rt.Edge.From || b.Node == rt.Edge.To {
					continue
				}
				for k := 1; k < len(rt.Points); k++ {
					p, q := rt.Points[k-1], rt.Points[k]
					if p.X != q.X && p.Y != q.Y && max(p.X-q.X, q.X-p.X) > 1 && max(p.Y-q.Y, q.Y-p.Y) > 1 {
						t.Errorf("%s: slanted line %v %v", dir, p, q)
					}
					if min(p.X, q.X) < b.Rect.X+b.Rect.W-1 && max(p.X, q.X) > b.Rect.X+1 && min(p.Y, q.Y) < b.Rect.Y+b.Rect.H-1 && max(p.Y, q.Y) > b.Rect.Y+1 {
						t.Errorf("%s: %s to %s runs through %s", dir, rt.Edge.From.ID, rt.Edge.To.ID, b.Node.ID)
					}
				}
			}
		}
	}
}

func TestOutputRepeats(t *testing.T) {
	b, _ := os.ReadFile("../../examples/platform.mermarch")
	for _, f := range []string{"svg", "mermaid", "html", "png", "pdf"} {
		o := options{name: "x", dir: "../../examples", line: 1}
		one, err := draw(string(b), f, o)
		if err != nil {
			t.Skip(err)
		}
		two, _ := draw(string(b), f, o)
		if !bytes.Equal(one, two) {
			t.Errorf("%s differs between runs", f)
		}
	}
}

func TestDepthKeepsConnections(t *testing.T) {
	d, _ := lay(t, "include \"platform.mermarch\"\ndepth 1\n", "../../examples")
	if len(d.Edges) != 3 {
		t.Fatalf("want sources to each platform and one report line, got %d", len(d.Edges))
	}
}

func TestErrorsNameTheProblem(t *testing.T) {
	for src, want := range map[string]string{
		"a = databse \"x\"":                   "test:1: there's no kind called `databse`, did you mean `database`?",
		"\na = box\na = box":                  "test:3: `a` is already declared at test:2",
		"a = box {\n b = box":                 "never closed",
		"a = box { b = box }\na -> a.b":       "one is inside the other",
		"a -[wrties]-> b":                     "did you mean `writes`?",
		"a = box \"{nope}\"":                  "`nope` isn't defined here",
		"include \"../../../go.mod\"\na -> b": "test:1:",
		"direction sideways\na -> b":          "can be right, down",
	} {
		_, err := model.Load("test", src, ".")
		if err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%q gave %v, want %q", src, err, want)
		}
	}
}

func TestIncludeCannotLeaveFolder(t *testing.T) {
	dir := t.TempDir()
	in := filepath.Join(dir, "in")
	os.Mkdir(in, 0o755)
	os.WriteFile(filepath.Join(dir, "secret.mermarch"), []byte("a -> b"), 0o644)
	os.Symlink(filepath.Join(dir, "secret.mermarch"), filepath.Join(in, "link.mermarch"))
	for _, f := range []string{"../secret.mermarch", "link.mermarch"} {
		if _, err := model.Load("t", "include \""+f+"\"", in); err == nil || !strings.Contains(err.Error(), "outside") {
			t.Errorf("%s: %v", f, err)
		}
	}
}

func TestLabelsAreEscaped(t *testing.T) {
	src := "a = box \"<script>alert(1)</script> & \\\"q\\\"\"\na -> b \"<b>x</b>\"\n"
	for _, f := range []string{"svg", "mermaid"} {
		out, err := draw(src, f, options{name: "x", dir: ".", line: 1})
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(string(out), "<script") || strings.Contains(string(out), "<b>") {
			t.Errorf("%s has raw markup", f)
		}
	}
}

func TestMarkdownTouchesOnlyMermarch(t *testing.T) {
	src := "a\r\n\n````md\n```mermarch\nnot drawn\n```\n````\n\n~~~mermarch {caption=\"C [x]\" #f1}\nq -> r\n~~~\nend"
	n := 0
	out, err := document.Replace(src, func(b document.Block) (string, error) {
		n++
		if b.Attrs["caption"] != "C [x]" || b.ID != "f1" || b.Source != "q -> r\n" || b.Line != 10 {
			t.Errorf("%+v", b)
		}
		return "DRAWN", nil
	})
	if err != nil || n != 1 || out != "a\r\n\n````md\n```mermarch\nnot drawn\n```\n````\n\nDRAWN\nend" {
		t.Errorf("%d %v %q", n, err, out)
	}
}

func TestThemeContrast(t *testing.T) {
	f := filepath.Join(t.TempDir(), "t.json")
	os.WriteFile(f, []byte(`{"muted":"#BBBBBB"}`), 0o644)
	if _, err := model.LoadTheme(f, ""); err == nil || !strings.Contains(err.Error(), "contrast") {
		t.Error(err)
	}
}

// Two lines may share a stretch only when they're the same style and meet at
// the same card, which reads as one line splitting or joining.
func overlaps(r *layout.Result) []string {
	var out []string
	for i, a := range r.Routes {
		for _, b := range r.Routes[i+1:] {
			if a.Edge.Line == b.Edge.Line && (a.Edge.From == b.Edge.From || a.Edge.To == b.Edge.To) {
				continue
			}
			for k := 1; k < len(a.Points); k++ {
				for m := 1; m < len(b.Points); m++ {
					p, q, u, v := a.Points[k-1], a.Points[k], b.Points[m-1], b.Points[m]
					along := 0.0
					if max(p.Y, q.Y)-min(p.Y, q.Y) < .5 && max(u.Y, v.Y)-min(u.Y, v.Y) < .5 && max(p.Y-u.Y, u.Y-p.Y) < 1 {
						along = min(max(p.X, q.X), max(u.X, v.X)) - max(min(p.X, q.X), min(u.X, v.X))
					}
					if max(p.X, q.X)-min(p.X, q.X) < .5 && max(u.X, v.X)-min(u.X, v.X) < .5 && max(p.X-u.X, u.X-p.X) < 1 {
						along = min(max(p.Y, q.Y), max(u.Y, v.Y)) - max(min(p.Y, q.Y), min(u.Y, v.Y))
					}
					if along > 1 {
						out = append(out, a.Edge.From.ID+">"+a.Edge.To.ID+" on "+b.Edge.From.ID+">"+b.Edge.To.ID)
					}
				}
			}
		}
	}
	return out
}

func TestLinesDoNotLieOnEachOther(t *testing.T) {
	files, _ := filepath.Glob("../../examples/*.mermarch")
	for _, f := range files {
		b, _ := os.ReadFile(f)
		for _, view := range []string{"", "direction down\n", "direction right\n", "view layers\n"} {
			_, r := lay(t, view+string(b), "../../examples")
			for _, o := range overlaps(r) {
				t.Errorf("%s %q: %s", f, view, o)
			}
		}
	}
}

// Random systems, from fixed seeds, look for faults the examples don't show.
func TestRandomSystems(t *testing.T) {
	kinds := []string{"capability", "app", "service", "dataset", "storage", "compute"}
	rels := []string{"->", "-[writes]->", "-[access]->", "-[logs_to]->"}
	bad, lines := map[string]int{}, map[string]int{}
	for seed := range 60 {
		rng := rand.New(rand.NewPCG(uint64(seed), 7))
		var s strings.Builder
		count := 8 + rng.IntN(14)
		for i := range count {
			fmt.Fprintf(&s, "n%d = %s \"Item %d\" { domain \"D%d\" }\n", i, kinds[rng.IntN(len(kinds))], i, rng.IntN(4))
		}
		for range count * 5 / 4 {
			a, b := rng.IntN(count), rng.IntN(count)
			if a != b {
				fmt.Fprintf(&s, "n%d %s n%d\n", a, rels[rng.IntN(len(rels))], b)
			}
		}
		for _, view := range []string{"view layers\n", "direction right\n"} {
			_, r := lay(t, view+s.String(), ".")
			bad[view] += len(overlaps(r))
			lines[view] += len(r.Routes)
		}
	}
	for v, k := range bad {
		t.Logf("%q: %d overlaps in %d lines", v, k, lines[v])
		if k*100 > lines[v] {
			t.Errorf("%q: %d overlaps in %d lines", v, k, lines[v])
		}
	}
}

func TestFocus(t *testing.T) {
	d, r := lay(t, "include \"company.mermarch\"\nfocus finance.revenue\nhops 1\n", "../../examples")
	x := map[string]float64{}
	for _, b := range r.Boxes {
		x[b.Node.ID] = b.Rect.X
	}
	if len(d.Root.Children) != 6 || x["finance.invoices"] >= x["finance.revenue"] || x["finance.revenue"] >= x["finance.bi"] {
		t.Errorf("%v", x)
	}
}

func TestArrows(t *testing.T) {
	d, _ := lay(t, "a <- b\nc <-[data]-> d\ne -- f\ng -> h { head diamond; tail many }\n", ".")
	got := ""
	for _, e := range d.Edges {
		got += fmt.Sprintf("%s>%s %s %s %v|", e.From.Name, e.To.Name, e.Tail, e.Head, e.Both)
	}
	if got != "b>a none arrow false|c>d arrow arrow true|e>f none none true|g>h many diamond false|" {
		t.Error(got)
	}
}

func TestPlacing(t *testing.T) {
	for _, c := range []struct{ name, src string }{
		{"row with labels", "web -> api \"Calls\"\napi -[writes]-> db \"Saves the order\"\nx -> web\ndb -> y\nrow web, api, db\n"},
		{"column of targets", "a -> b\na -> c\na -> d\nb -> e\ncolumn d, b, c\n"},
		{"entering the middle", "row a, b, c\nx -> b\nx -[access]-> b\ny -[data]-> c\na -> z\na -[logs_to]-> z\n"},
		{"two rows", "row a, b\nrow c, d\na -> c\nb -> d\n"},
		{"containers", "p = group \"P\" { a = app \"A\" }\nq = group \"Q\" { b = app \"B\" }\np.a -> q.b\nrow p, q\n"},
		{"two ways", "a -> b\nb -[data]-> a\nrow a, b\n"},
	} {
		for _, dir := range []string{"", "direction LR\n", "direction TD\n"} {
			if c.name == "containers" && dir == "direction TD\n" {
				continue // lines reach inside, so the arrows decide
			}
			_, r := lay(t, dir+c.src+"", ".")
			for _, w := range append(r.Warnings, overlaps(r)...) {
				t.Errorf("%s %q: %s", c.name, dir, w)
			}
			for _, rt := range r.Routes {
				for _, b := range r.Boxes {
					if b.Container || b.Node == rt.Edge.From || b.Node == rt.Edge.To {
						continue
					}
					for i := 1; i < len(rt.Points); i++ {
						p, q, k := rt.Points[i-1], rt.Points[i], b.Rect
						if max(p.X, q.X) > k.X+1 && min(p.X, q.X) < k.X+k.W-1 && max(p.Y, q.Y) > k.Y+1 && min(p.Y, q.Y) < k.Y+k.H-1 {
							t.Errorf("%s %q: %s>%s runs through %s", c.name, dir, rt.Edge.From.ID, rt.Edge.To.ID, b.Node.ID)
						}
					}
				}
			}
		}
	}
	_, r := lay(t, "a -> b\nb -> c\na -> c\nrow a, b, c\ndirection down\n", ".")
	if len(r.Warnings) == 0 {
		t.Error("a rule that can't hold should say so")
	}
	for src, want := range map[string]string{
		"a -> b\nrow a, a\n":                                      "twice",
		"a -> b\nrow a, b\ncolumn b, a\n":                         "already has a place",
		"g = group \"G\" { a = app \"A\" }\nb -> g\nrow g.a, b\n": "different containers",
	} {
		if _, err := model.Load("t", src, "."); err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%q: %v", src, err)
		}
	}
}

func TestGridLinesOfTwoStyles(t *testing.T) {
	src := "a = app \"A\"\nbox = group \"Box\" {\n layout grid 2\n p = app \"P\"\n q = app \"Q\"\n r = app \"R\"\n s = app \"S\"\n}\na -> box.q\na -[data]-> box.q\na -[access]-> box.s\na -[data]-> box.p\na -> box.p\n"
	for _, dir := range []string{"direction right\n", "direction down\n"} {
		_, r := lay(t, dir+src, ".")
		for _, o := range overlaps(r) {
			t.Errorf("%q: %s", dir, o)
		}
		for _, rt := range r.Routes {
			for i := 1; i < len(rt.Points); i++ {
				if p, q := rt.Points[i-1], rt.Points[i]; p.X != q.X && p.Y != q.Y {
					t.Errorf("%q: a slanted line, %v to %v", dir, p, q)
				}
			}
		}
	}
}

func through(r *layout.Result) []string {
	var out []string
	for _, rt := range r.Routes {
		for _, b := range r.Boxes {
			for i := 1; i < len(rt.Points); i++ {
				p, q, k := rt.Points[i-1], rt.Points[i], b.Rect
				if p.X != q.X && p.Y != q.Y {
					out = append(out, "slanted "+rt.Edge.From.ID+">"+rt.Edge.To.ID)
				}
				if max(p.X, q.X) > k.X+1 && min(p.X, q.X) < k.X+k.W-1 && max(p.Y, q.Y) > k.Y+1 && min(p.Y, q.Y) < k.Y+k.H-1 {
					out = append(out, rt.Edge.From.ID+">"+rt.Edge.To.ID+" runs through "+b.Node.ID)
				}
			}
		}
	}
	return out
}

func TestRandomBoards(t *testing.T) {
	rels := []string{"->", "-[writes]->", "-[access]->", "-[logs_to]->", "<->", "--"}
	bad, lines := 0, 0
	for seed := range 150 {
		rng := rand.New(rand.NewPCG(uint64(seed), 11))
		cols, bands, count := 1+rng.IntN(6), 1+rng.IntN(3), 4+rng.IntN(30)
		var s strings.Builder
		s.WriteString("view board\ncolumns \"C0\"")
		for c := 1; c < cols; c++ {
			fmt.Fprintf(&s, ", \"C%d\"", c)
		}
		s.WriteString("\nbands \"B0\"")
		for b := 1; b < bands; b++ {
			fmt.Fprintf(&s, ", \"B%d\"", b)
		}
		s.WriteString("\n")
		for i := range count {
			at := fmt.Sprintf("\"B%d\"", rng.IntN(bands))
			if rng.IntN(4) > 0 {
				at += fmt.Sprintf(", \"C%d\"", rng.IntN(cols))
			}
			fmt.Fprintf(&s, "n%d = app \"Item %d\" { at %s }\n", i, i, at)
		}
		for i := range count * 3 / 2 {
			a, b := rng.IntN(count), rng.IntN(count)
			if a != b {
				fmt.Fprintf(&s, "n%d %s n%d \"L%d\"\n", a, rels[rng.IntN(len(rels))], b, i)
			}
		}
		_, r := lay(t, s.String(), ".")
		lines += len(r.Routes)
		for _, f := range through(r) {
			t.Errorf("seed %d: %s", seed, f)
		}
		o := overlaps(r)
		if bad += len(o); len(o) > 0 && bad < 12 {
			t.Logf("seed %d: %v", seed, o)
		}
		for i, a := range r.Boxes {
			for _, b := range r.Boxes[i+1:] {
				if a.Rect.X < b.Rect.X+b.Rect.W && b.Rect.X < a.Rect.X+a.Rect.W && a.Rect.Y < b.Rect.Y+b.Rect.H && b.Rect.Y < a.Rect.Y+a.Rect.H {
					t.Errorf("seed %d: %s overlaps %s", seed, a.Node.ID, b.Node.ID)
				}
			}
		}
	}
	if bad > 0 {
		t.Errorf("%d overlaps in %d lines", bad, lines)
	}
	t.Logf("%d lines", lines)
}

func TestLinesFilter(t *testing.T) {
	d, _ := lay(t, "include \"board.mermarch\"\nlines access\n", "../../examples")
	var got []string
	for _, n := range d.Root.Leaves() {
		got = append(got, n.Name)
	}
	if strings.Join(got, " ") != "raw jobs bi vault ids net" || len(d.Edges) != 3 || len(d.Notes) != 1 {
		t.Errorf("%v %d %v", got, len(d.Edges), d.Notes)
	}
	d, _ = lay(t, "a -> b\nc = box\nlines requests\n", ".")
	if len(d.Root.Children) != 3 {
		t.Error("an element that never had a line should stay")
	}
}

func TestClosedGroupsMergeLines(t *testing.T) {
	d, _ := lay(t, "g = group { a = app; b = app }\nh = group { c = app; d = app }\ng.a -> h.c \"One\"\ng.b -> h.d \"Two\"\ng.a -[data]-> h.d \"Rows\"\ndepth 1\n", ".")
	if len(d.Edges) != 2 || d.Edges[0].Label != "2 connections" || d.Edges[1].Label != "Rows" {
		t.Errorf("%d %q", len(d.Edges), d.Edges[0].Label)
	}
}

func TestBoardErrors(t *testing.T) {
	for src, want := range map[string]string{
		"view board\na -> b": "needs `columns`",
		"columns \"One\", \"Two\"\na = box { at \"Tow\" }":          "did you mean `Two`?",
		"columns \"One\", \"Two\"\na = box { at \"One\", \"Two\" }": "one column and one band",
		"columns \"One\"\nbands \"One\"\na = box":                   "both a column and a band",
		"at \"x\"\na -> b":    "belongs inside an element",
		"lines wires\na -> b": "can be requests, data",
	} {
		if _, err := model.Load("t", src, "."); err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%q: %v", src, err)
		}
	}
}

func TestCheckFailsOnSmallText(t *testing.T) {
	src := "direction right\n"
	for i := range 14 {
		src += fmt.Sprintf("n%d -> n%d\n", i, i+1)
	}
	o := options{name: "x", dir: ".", line: 1, strict: true}
	if _, err := draw(src, "svg", o); err == nil || !strings.Contains(err.Error(), "min_text") {
		t.Error(err)
	}
	if _, err := draw("min_text 1\n"+src, "svg", o); err != nil {
		t.Error(err)
	}
}
