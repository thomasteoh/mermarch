package main

import (
	"strings"
	"testing"

	"mermarch/internal/layout"
	"mermarch/internal/model"
	"mermarch/internal/render"
)

const sales = `term revenue "Revenue" { means "Sales"; owner "Finance"; also "net sales" }
term energy "Energy" { means "Energy delivered"; owner "Ops" }
term stock "Stock" { means "Units held"; owner "Ops" }
entity site "Site" { key site_id }
sales = dataset "Sales" { meta "main.gold.fct_sales"; grain site, day
  site_id: string -> site
  day: date
  aud: decimal(18, 2) { unit AUD; means revenue }
  usd: decimal(18, 2) { unit USD }
  kwh: double { unit kWh }
  held: int { balance yes }
}
sites = dataset "Sites" { meta "main.gold.dim_site"; grain site_id, valid_from
  site_id: string key
  valid_from: date
}
`

func judge(t *testing.T, metrics string) string {
	t.Helper()
	d, err := model.Load("test", sales+metrics, ".")
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, f := range d.Review() {
		out = append(out, map[bool]string{true: "FAIL ", false: "warn "}[f.Fatal]+f.Text)
	}
	return strings.Join(out, "\n")
}

func TestMetricChecks(t *testing.T) {
	m := func(name, term, formula string) string {
		return name + " = metric { formula \"" + formula + "\"; means " + term + " }\nsales -[data]-> " + name + "\n"
	}
	for _, c := range []struct{ name, src, want string }{
		{"agrees", m("a", "revenue", "SUM(aud)") + m("b", "revenue", "sum( sales.AUD )"), ""},
		{"clash", m("a", "revenue", "SUM(aud)") + m("b", "revenue", "SUM(usd)"), "`a` and `b` both mean `revenue` but use different formulas"},
		{"units", m("a", "revenue", "SUM(aud) + SUM(usd)"), "`a` adds AUD to USD"},
		{"units inside", m("a", "revenue", "SUM(aud + kwh)"), "adds AUD to kWh"},
		{"ratio is fine", m("a", "revenue", "SUM(aud) / SUM(kwh)"), ""},
		{"filter is left alone", m("a", "revenue", "SUM(aud) FILTER (WHERE day > '2026-01-01') + sum(usd)"), ""},
		{"balance", m("a", "stock", "SUM(held)"), "`a` sums `sales.held`"},
		{"last balance is fine", m("a", "stock", "AVG(held)"), ""},
		{"missing column", m("a", "revenue", "SUM(audd)"), "warn test:17: `a` uses `audd`, which nothing feeding it has"},
		{"no connection", "a = metric { formula \"sum(anything)\"; means revenue }", ""},
		{"no term", "a = metric { formula \"sum(aud)\" }\nsales -> a", "warn test:17: the metric `a` has no term"},
		{"wrong unit", "a = metric { formula \"sum(aud)\"; means revenue; unit USD }\nsales -> a", "`a` is in USD, but its formula gives AUD"},
		{"from metrics", "a = metric { formula \"sum(aud)\"; means revenue; unit AUD }\nb = metric { formula \"sum(kwh)\"; means energy; unit kWh }\nc = metric { formula \"a + b\"; means stock }\nsales -> a\nsales -> b\na -> c\nb -> c", "`c` adds AUD to kWh"},
	} {
		if got := judge(t, c.src); (c.want == "") != (got == "") || !strings.Contains(got, c.want) {
			t.Errorf("%s: want %q, got %q", c.name, c.want, got)
		}
	}
}

// Lists have to stay inside their card, in every view that draws cards.
func TestCardLists(t *testing.T) {
	long := "  a_very_long_column_name_that_goes_on_and_on_for_a_while: struct { unit megawatt_hours_per_quarter }\n"
	src := strings.Replace(sales, "  day: date\n", "  day: date\n"+long, 1) + "a = metric { formula \"sum(aud) - sum(usd) + sum(something_else) / count(distinct a_very_long_column_name_that_goes_on_and_on_for_a_while)\"; unit AUD }\nsales -> a\n"
	for _, view := range []string{"flow", "layers", "board", "focus"} {
		for _, show := range []string{"columns, formulas", "keys", "formulas"} {
			extra := "view " + view + "\nshow " + show + "\n"
			if view == "focus" {
				extra += "focus sales\n"
			}
			if view == "board" {
				extra += "columns \"Data\", \"Metrics\"\n"
			}
			body := src
			if view == "board" {
				body = strings.NewReplacer("dataset \"Sales\" {", "dataset \"Sales\" { at \"Data\";", "dataset \"Sites\" {", "dataset \"Sites\" { at \"Data\";", "a = metric {", "a = metric { at \"Metrics\";").Replace(src)
			}
			d, _, err := dress(t, extra+body, "")
			if err != nil {
				t.Fatal(err)
			}
			r, err := layout.Run(d, render.Measure)
			if err != nil {
				t.Fatal(err)
			}
			rows := 0
			for _, b := range r.Boxes {
				f := layout.FrameOf(b.Node, b.Small)
				rows += len(b.Rows)
				if h := f.Top + b.Head + float64(len(b.Rows))*layout.RowH + f.Pad; len(b.Rows) > 0 && h+2*layout.RowGap > b.Rect.H+.01 {
					t.Errorf("%s %s: %s needs %.0f, has %.0f", view, show, b.Node.ID, h, b.Rect.H)
				}
				for _, x := range b.Rows {
					style := map[bool]string{true: "mono", false: "text"}[x.Code]
					if x.Key {
						style = "head"
					}
					if w := render.Measure(style, x.Left) + render.Measure("text", x.Right); w > b.Rect.W-2*f.Pad+.01 {
						t.Errorf("%s %s: %q is %.0f wide in a %.0f card", view, show, x.Left, w, b.Rect.W)
					}
				}
			}
			if rows == 0 {
				t.Errorf("%s %s: no rows", view, show)
			}
		}
	}
	fails(t, src+"show columns, keys", "", "already includes the keys")
	fails(t, src+"show column", "", "columns, keys, formulas")
}

func TestMeaningErrors(t *testing.T) {
	for src, want := range map[string]string{
		"a = metric { formula \"1\"; means revnue }\nterm revenue \"R\" {}": "did you mean `revenue`",
		"formula \"1\"\na = app":                                                              "goes inside an element",
		"term a \"A\" {}\nx = dataset { n: int { means b } }":                                 "there's no term called `b`",
		"x = dataset { n: int -> custmer }\nentity customer \"C\" {}":                         "did you mean `customer`",
		"x = dataset { grain dy; day: date }":                                                 "no column or entity called `dy`",
		"x = dataset { n: int; N: int }":                                                      "already has a column",
		"n: int\nx = app":                                                                     "needs to be inside a dataset",
		"a = app\nb = app\na -> b { volume \"lots\" }":                                        "needs an amount",
		"a = app\nb = app\nc = app\na -> b { volume \"4 GB\" }\nb -> c { volume \"4 rows\" }": "can't be compared",
		"a = app\nb = app\na -> b { weight 9 }":                                               "from 1 to 5",
	} {
		if _, err := model.Load("test", src, "."); err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%q: want %q, got %v", src, want, err)
		}
	}
	fails(t, "a = app\ninteract { flow sometimes }", "", "hover, always, off")
	fails(t, "a = app\nstyle app { opacity 0 }", "", "from 0.1 to 1")
	fails(t, "a = app\nstyle app { texture tartan }", "", "crosshatch")
}

func TestVolumes(t *testing.T) {
	d, err := model.Load("test", "g = group { a = app; b = app }\nc = app\ng.a -[data]-> c { volume \"900 MB/day\" }\ng.b -[data]-> c { volume \"1.1 GB / day\" }\ndepth 1", ".")
	if err != nil {
		t.Fatal(err)
	}
	if e := d.Edges[0]; len(d.Edges) != 1 || model.Amount(e.Volume, e.Unit) != "2 GB/day" {
		t.Errorf("closed groups should add up, got %s", model.Amount(e.Volume, e.Unit))
	}
}

// Words over a texture have to stay readable in every theme.
func TestTexturesStayReadable(t *testing.T) {
	for _, p := range model.Presets() {
		for _, tx := range model.Textures[1:] {
			for _, look := range model.Looks {
				d, _, err := dress(t, "a = app \"A\" \"Detail\"\nstyle app { look "+look+"; texture "+tx+"; opacity 0.5 }", p)
				if err != nil {
					t.Fatal(err)
				}
				s := d.Root.Find("a").Style
				if c := model.Contrast(s.Ink, s.Mark); c < 4.5 {
					t.Errorf("%s %s %s: title contrast is %.1f", p, tx, look, c)
				}
				if c := model.Contrast(s.Muted, s.Mark); c < 4.4 {
					t.Errorf("%s %s %s: detail contrast is %.1f", p, tx, look, c)
				}
			}
		}
	}
}
