package render

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"maps"
	"slices"
	"strings"

	"mermarch/internal/model"
)

//go:embed viewer.html
var viewer string

type View struct {
	Kind  string
	Root  string // for focus views
	Depth int
	SVG   string
	W, H  float64
}

type Page struct {
	Model *model.Diagram
	Theme Theme
	Views []View
	Start string
	Focus string
	Icons map[string]string
	Depth int
	Lines []model.Line
	Keys  []model.Key
}

type element struct {
	ID      string   `json:"id"`
	Label   string   `json:"label"`
	Kind    string   `json:"kind"`
	Detail  string   `json:"detail,omitempty"`
	Meta    string   `json:"meta,omitempty"`
	Layer   string   `json:"layer"`
	Domain  string   `json:"domain,omitempty"`
	Owner   string   `json:"owner,omitempty"`
	Status  string   `json:"status,omitempty"`
	Tags    []string `json:"tags,omitempty"`
	Parent  string   `json:"parent,omitempty"`
	Leaf    bool     `json:"leaf"`
	Refs    []source `json:"refs,omitempty"`
	Tip     any      `json:"tip,omitempty"`
	Rich    any      `json:"rich,omitempty"` // the detail with its styling
	Fields  []column `json:"fields,omitempty"`
	Grain   string   `json:"grain,omitempty"`
	Metrics []metric `json:"metrics,omitempty"`
	Formula string   `json:"formula,omitempty"`
	Term    string   `json:"term,omitempty"`
	Unit    string   `json:"unit,omitempty"`
}

type column struct {
	Name  string `json:"name"`
	Type  string `json:"type"`
	Unit  string `json:"unit,omitempty"`
	Means string `json:"means,omitempty"`
	Key   bool   `json:"key,omitempty"`
}

type metric struct {
	Name    string `json:"name"`
	Term    string `json:"term,omitempty"`
	Formula string `json:"formula"`
	Unit    string `json:"unit,omitempty"`
}

// spans carries styled text to the page as pairs of words and style names, so
// the page never has to trust markup.
func spans(s string) any {
	if s == "" {
		return nil
	}
	if !model.IsRich(s) {
		return s
	}
	var out [][2]string
	for _, r := range model.Runs(s) {
		k := ""
		switch {
		case r.Note, r.Super:
			k = "sup"
		case r.Sub:
			k = "sub"
		case r.Code:
			k = "code"
		case r.Bold:
			k = "b"
		case r.Italic:
			k = "i"
		}
		out = append(out, [2]string{r.Text, k})
	}
	return out
}

type source struct {
	Mark string `json:"mark"`
	Text string `json:"text"`
	URL  string `json:"url,omitempty"`
}

type link struct {
	From   string `json:"from"`
	To     string `json:"to"`
	Line   string `json:"line"`
	Label  string `json:"label,omitempty"`
	Both   bool   `json:"both,omitempty"`
	None   bool   `json:"none,omitempty"`
	Tip    any    `json:"tip,omitempty"`
	Volume string `json:"volume,omitempty"`
}

// HTML writes one self-contained page. It loads nothing from the network.
func HTML(p Page) ([]byte, error) {
	data := struct {
		Start    string         `json:"start"`
		Depth    int            `json:"depth"`
		Focus    string         `json:"focus,omitempty"`
		Show     []string       `json:"show"`
		Elements []element      `json:"elements"`
		Links    []link         `json:"links"`
		Interact model.Interact `json:"interact"`
	}{Interact: p.Theme.Interact, Start: p.Start, Depth: p.Depth, Focus: p.Focus}
	if data.Start == "" {
		data.Start = "flow"
	}
	var all []source
	for _, r := range p.Model.Cited() {
		s := source{r.Mark, model.Plain(r.Text), r.URL}
		if s.Text == "" {
			s.Text = shorten(r.URL, func(s string) bool { return len(s) <= 48 })
		}
		all = append(all, s)
	}
	term := func(name string) string {
		if t := p.Model.Term(name); t != nil {
			return t.Label
		}
		return ""
	}
	metrics := map[*model.Node][]*model.Node{}
	for _, e := range p.Model.Links() {
		if e.To.IsMetric() && !slices.Contains(metrics[e.From], e.To) {
			metrics[e.From] = append(metrics[e.From], e.To)
		}
	}
	p.Model.Root.Walk(func(n *model.Node) {
		e := element{n.ID, model.Plain(n.Label), n.Kind, model.Plain(n.Detail), n.Meta, n.Layer, n.Domain, n.Owner, n.Status, n.Tags, n.Parent.ID, len(n.Children) == 0, nil, spans(n.Tip), nil, nil, strings.Join(n.Grain, ", "), nil, n.Formula, term(n.Term), n.Unit}
		if model.IsRich(n.Detail) {
			e.Rich = spans(n.Detail)
		}
		for _, f := range n.Fields {
			c := column{Name: f.Name, Type: f.Type, Unit: f.Unit, Key: f.Key}
			if t := p.Model.Term(f.Term); t != nil {
				c.Means = t.Label
			} else if f.Entity != "" {
				c.Means = "identifies " + f.Entity
			}
			e.Fields = append(e.Fields, c)
		}
		for _, m := range metrics[n] {
			e.Metrics = append(e.Metrics, metric{model.Plain(m.Label), term(m.Term), m.Formula, m.Unit})
		}
		for _, m := range append(model.Marks(n.Label), model.Marks(n.Detail)...) {
			for _, r := range all {
				if r.Mark == m {
					e.Refs = append(e.Refs, r)
				}
			}
		}
		for _, l := range model.Layers {
			if l.ID == n.Layer {
				e.Layer = l.Label
			}
		}
		data.Elements = append(data.Elements, e)
	})
	used := map[model.Line]bool{}
	for _, l := range p.Lines {
		data.Show = append(data.Show, string(l))
	}
	for _, e := range p.Model.Links() {
		x := link{From: e.From.ID, To: e.To.ID, Line: string(e.Line), Label: model.Plain(e.Label), Both: e.Both, None: e.Head == "none" && e.Tail == "none", Tip: spans(e.Tip)}
		if e.Volume > 0 {
			x.Volume = model.Amount(e.Volume, e.Unit)
		}
		data.Links = append(data.Links, x)
		used[e.Line] = true
	}
	// Marshal escapes <, > and &, so labels can't close the script element.
	js, err := json.Marshal(data)
	if err != nil {
		return nil, err
	}
	var views, key strings.Builder
	views.WriteString(`<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>`)
	for _, id := range slices.Sorted(maps.Keys(p.Icons)) {
		fmt.Fprintf(&views, `<image id="%s" width="24" height="24" href="%s"/>`, id, p.Icons[id])
	}
	views.WriteString("</defs></svg>\n")
	for _, v := range p.Views {
		fmt.Fprintf(&views, `<div class="view" data-kind="%s" data-root="%s" data-depth="%d" data-w="%s" data-h="%s" hidden>%s</div>`+"\n", v.Kind, esc.Replace(v.Root), v.Depth, n(v.W), n(v.H), v.SVG)
	}
	for _, l := range allLines {
		if used[l] {
			fmt.Fprintf(&key, `<button class="line" data-show="%s" aria-pressed="true" title="Show or hide these lines"><svg width="30" height="8" aria-hidden="true"><path d="M1 4h28" %s/></svg>%s</button>`, l, stroke(p.Theme, l), l)
		}
	}
	for _, k := range p.Keys {
		c := &canvas{o: Options{Theme: p.Theme, Prefix: "key-"}}
		over := ""
		if u := c.texture(k.Style); u != "" {
			for _, def := range c.textures {
				over = "<defs>" + def + `</defs><path d="M1 1h20v13h-20Z" fill="` + u + `"/>`
			}
		}
		fmt.Fprintf(&key, `<span><svg width="22" height="15" aria-hidden="true">%s%s</svg>%s</span>`, swatch(k.Style, 1, 1), over, esc.Replace(k.Label))
	}
	if len(all) > 0 {
		key.WriteString(`<details id="sources"><summary>References</summary><ol>`)
		for _, s := range all {
			text := esc.Replace(s.Text)
			if s.URL != "" {
				text = fmt.Sprintf(`<a href="%s" target="_blank" rel="noopener">%s</a>`, esc.Replace(s.URL), text)
			}
			fmt.Fprintf(&key, `<li><sup>%s</sup> %s</li>`, s.Mark, text)
		}
		key.WriteString("</ol></details>")
	}
	title := p.Model.Title
	if title == "" {
		title = "System map"
	}
	t := p.Theme
	scheme, blank := "light", "#ECEFF2"
	tints := []string{"#CFE3F3", "#F5DFB3", "#CBE5D2", "#EBCFDD", "#D9D3EE", "#C9E4E6", "#EED5C2", "#DFE5B8"}
	if model.Dark(t.Paper) {
		scheme, blank = "dark", model.Mix(t.Card, t.Ink, .12)
		for i, c := range []string{"#3E9BE0", "#D69A1E", "#3FA866", "#D1568A", "#8A74DB", "#2FA5AD", "#D07A3C", "#97A82C"} {
			tints[i] = model.Mix(t.Card, c, .34)
		}
	}
	shades, _ := json.Marshal(tints)
	return []byte(strings.NewReplacer(
		"%TITLE%", esc.Replace(title), "%PAPER%", t.Paper, "%LINK%", t.Data, "%SCHEME%", scheme, "%TINTS%", string(shades), "%BLANK%", blank, "%CSS%", css(t, true, views.String()), "%VIEWS%", views.String(), "%KEY%", key.String(), "%DATA%", string(js),
		"%SANS%", families(t.Sans), "%MONO%", families(t.Mono), "%INK%", t.Ink, "%MUTED%", t.Muted, "%BORDER%", t.Border,
		"%CARD%", t.Card, "%SURFACE%", t.Surfaces[0], "%ACCENT%", t.Data,
	).Replace(viewer)), nil
}
