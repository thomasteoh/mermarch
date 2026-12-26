package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"mermarch/internal/layout"
	"mermarch/internal/model"
	"mermarch/internal/render"
)

const styled = `a = app "Payments" { layer application; tag "critical"; %s }
b = dataset "Orders" { layer data }
a -> b
`

func dress(t *testing.T, src, theme string) (*model.Diagram, model.Theme, error) {
	t.Helper()
	d, err := model.Load("test", src, ".")
	if err != nil {
		return nil, model.Theme{}, err
	}
	th, err := d.Dress(theme, "", "")
	return d, th, err
}

func fails(t *testing.T, src, theme, want string) {
	t.Helper()
	if _, _, err := dress(t, src, theme); err == nil || !strings.Contains(err.Error(), want) {
		t.Errorf("%q: want an error with %q, got %v", src, want, err)
	}
}

func TestPresetsAreReadable(t *testing.T) {
	for _, p := range append(model.Presets(), "../../examples/themes/brand.mermarch") {
		if _, err := model.LoadTheme(p, ""); err != nil {
			t.Error(err)
		}
	}
}

func TestStyleOrder(t *testing.T) {
	rules := "style quiet { accent \"#000001\" }\nstyle tag \"critical\" { accent \"#000002\"; look bar }\nstyle layer application { accent \"#000003\"; shape cut }\nstyle app { accent \"#000004\" }\nstyle all { accent \"#000005\"; look tile }\n"
	for own, want := range map[string]string{"": "#000002", "style quiet": "#000001"} {
		d, _, err := dress(t, strings.Replace(styled, "%s", own, 1)+rules, "")
		if err != nil {
			t.Fatal(err)
		}
		a, b := d.Root.Find("a").Style, d.Root.Find("b").Style
		if a.Accent != want || a.Look != "bar" || a.Shape != "cut" || b.Accent != "#000005" || b.Look != "tile" {
			t.Errorf("with %q got %+v and %+v", own, a, b)
		}
	}
	d, _, err := dress(t, strings.Replace(styled, "%s", "look plain", 1)+rules, "")
	if err != nil || d.Root.Find("a").Style.Look != "plain" {
		t.Error("an element's own look should win", err)
	}
}

func TestStyleErrors(t *testing.T) {
	plain := strings.Replace(styled, "%s", "", 1)
	fails(t, plain+"style app { fill \"#FFFF00\"; ink \"#FFFFFF\" }", "", "contrast")
	fails(t, plain+"style app { fill #FF0000 }", "", "Colours go in quotes")
	fails(t, plain+"style app { shpe cut }", "", "a style can set")
	fails(t, plain+"theme drk", "", "did you mean `dark`")
	fails(t, plain+"theme clean { line data { width 1.5 } }", "", "differ only in colour")
	fails(t, plain+"theme \"../../../../etc/passwd.mermarch\"", "", "can't read")
	fails(t, strings.Replace(styled, "%s", "style quite", 1)+"style quiet { look bar }", "", "did you mean `quiet`")
}

func TestThemeStaysInTheProject(t *testing.T) {
	top := t.TempDir()
	in := filepath.Join(top, "project")
	if err := os.Mkdir(in, 0o755); err != nil {
		t.Fatal(err)
	}
	for f, s := range map[string]string{"out.mermarch": "radius 2", "project/loop.mermarch": "extends \"loop.mermarch\"", "project/ok.mermarch": "let c = \"#123456\"\nextends print\nglyph c"} {
		if err := os.WriteFile(filepath.Join(top, f), []byte(s), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for f, want := range map[string]string{"../out.mermarch": "outside the project", "loop.mermarch": "extends itself", "ok.mermarch": ""} {
		d, err := model.Load("test", "a = app\ntheme \""+f+"\"", in)
		if err != nil {
			t.Fatal(err)
		}
		th, err := d.Dress("", "", "")
		if want == "" && (err != nil || th.Glyph != "#123456" || th.Radius != 2) {
			t.Errorf("%s: %v %+v", f, err, th)
		} else if want != "" && (err == nil || !strings.Contains(err.Error(), want)) {
			t.Errorf("%s: want %q, got %v", f, want, err)
		}
	}
}

// Words must stay inside their card in every look, shape and view.
func TestLooksHoldTheirWords(t *testing.T) {
	for _, view := range []string{"flow", "layers", "board"} {
		for _, look := range model.Looks {
			for _, shape := range model.NodeForms {
				src := "view " + view + "\nstyle all { look " + look + "; shape " + shape + " }\n"
				if view == "board" {
					src += "columns \"One\", \"Two\"\n"
				}
				src += "a = app \"Customer payments\" \"Takes **card** payments and $x^2$ things from the shop\" { layer application; at \"One\"; meta \"app-pay-prod\" }\nb = dataset \"Orders\" { layer data; at \"Two\" }\na -> b\n"
				if view != "board" {
					src = strings.NewReplacer("; at \"One\"", "", "; at \"Two\"", "").Replace(src)
				}
				d, th, err := dress(t, src, "")
				if err != nil {
					t.Fatal(err)
				}
				r, err := layout.Run(d, render.Measure)
				if err != nil {
					t.Fatal(err)
				}
				if s, _, _, _ := render.SVG(d, r, render.Options{Theme: th}); strings.Contains(s, "NaN") || strings.Contains(s, "\uFDD0") {
					t.Errorf("%s %s %s: bad drawing", view, look, shape)
				}
				for _, b := range r.Boxes {
					f := layout.FrameOf(b.Node, b.Small)
					h, room := float64(len(b.Title))*layout.TitleH+float64(len(b.Meta)+len(b.Detail))*layout.DetailH, b.Rect.W-2*f.Pad
					if f.Tile {
						h += f.Icon + f.Gap
					} else {
						room -= f.Icon + f.Gap
					}
					if h+f.Top+f.Pad > b.Rect.H+.5 {
						t.Errorf("%s %s %s: %s is too tall", view, look, shape, b.Node.ID)
					}
					for _, s := range b.Detail {
						if render.Measure("text", s) > room+.5 {
							t.Errorf("%s %s %s: %q is too wide", view, look, shape, model.Plain(s))
						}
					}
				}
			}
		}
	}
}

func TestRichText(t *testing.T) {
	for in, want := range map[string]string{
		"**bold** and *slant*":      "bold and slant",
		"`fct_sales` in raw_zone_a": "fct_sales in raw_zone_a",
		"$5 to $10":                 "$5 to $10",
		"2 * 3 * 4":                 "2 * 3 * 4",
		`\*not\* \$x$`:              "*not* $x$",
		"a<br>b":                    "a b",
		"a < b":                     "a < b",
		"**open":                    "**open",
		`$x_{t-1}^2$`:               "x_(t−1)^2",
		`$\frac{a+b}{c}$`:           "(a + b)/c",
		`$\frac{1}{ab}$`:            "1/(ab)",
		`$\sigma \le -2$`:           "σ ≤ −2",
		`$\sqrt{x+1}$`:              "√(x + 1)",
		`$\text{MAPE} < 15\%$`:      "MAPE < 15%",
		`$\frac{1}{n} \sum_t x$`:    "(1/n)∑_tx",
		`$x\frac{a}{b} + 1$`:        "x(a/b) + 1",
		"**a *b* c**":               "a b c",
	} {
		got, err := model.Rich(in)
		if err != nil || model.Plain(got) != want {
			t.Errorf("%s: got %q, want %q (%v)", in, model.Plain(got), want, err)
		}
	}
	for _, in := range []string{`$\hat y$`, `$\begin{x}$`, `$x^{a^b}$`, `${x$`, `$x}$`, `$\frac{a}$`} {
		if _, err := model.Rich(in); err == nil {
			t.Errorf("%s should fail", in)
		}
	}
	// Variables work beside a formula, whose own braces are left alone.
	d, err := model.Load("test", "let n = \"28\"\na = app \"Lag {n}\" \"$x_{n}$ of {n}\"", ".")
	if err != nil || d.Root.Find("a").Label != "Lag 28" || model.Plain(d.Root.Find("a").Detail) != "x_n of 28" {
		t.Error("variables beside maths", err)
	}
}

func TestReferences(t *testing.T) {
	src := `ref policy "Records policy, section 4" "https://example.com/policy"
ref book "[@smith2024, p. 4]"
ref spare "Not used"
a = app "Payments" "Kept 7 years [^policy]" { ref book, policy }
b = app "Orders"
a -> b "Hourly [^book]"
`
	d, err := model.Load("test", src, ".")
	if err != nil {
		t.Fatal(err)
	}
	got := d.Cited()
	if len(got) != 2 || got[0].Mark != "a" || got[1].URL == "" || got[0].Text != "smith2024, p. 4" {
		t.Errorf("got %+v", got)
	}
	a := d.Root.Find("a")
	if model.Plain(a.Label) != "Payments" || strings.Join(model.Marks(a.Label), "") != "ab" || model.Plain(a.Detail) != "Kept 7 years" {
		t.Errorf("marks %q %q", model.Marks(a.Label), model.Plain(a.Detail))
	}
	// Letters stay the same when a drawing shows less.
	if d, err = model.Load("test", src+"only b\nc = app \"C\" { ref policy }\nonly c", "."); err != nil || d.Cited()[0].Mark != "b" {
		t.Error("letters should follow the file", err)
	}
	for bad, want := range map[string]string{
		"a = app \"A [^polcy]\"":              "did you mean `policy`",
		"ref policy \"Again\"\na = app":       "already defined",
		"ref x \"X\" \"javascript:alert(1)\"": "isn't a web address",
		"a = app { ref \"https://a.b/c\" }":   "define the source once",
	} {
		if _, err := model.Load("test", "ref policy \"P\"\n"+bad, "."); err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%s: want %q, got %v", bad, want, err)
		}
	}
}
