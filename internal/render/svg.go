// Package render draws a laid out diagram, and writes the Mermaid version.
package render

import (
	"crypto/sha256"
	"encoding/base64"
	"fmt"
	"maps"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"

	"mermarch/internal/layout"
	"mermarch/internal/model"
)

type Options struct {
	Theme      Theme
	Icons      map[string]string // pack name to folder
	EmbedFonts bool
	Prefix     string                       // keeps ids apart when several drawings share a page
	Shared     map[string]string            // icons drawn once and reused, by id
	Measure    func(name, s string) float64 // for the theme's fonts, bundled ones if not set
	NoRefs     bool                         // the document lists the references itself
	Bare       bool                         // leave out styles and the legend, for the HTML viewer
}

var esc = strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "&quot;")

func n(v float64) string {
	return strings.TrimSuffix(strings.TrimRight(fmt.Sprintf("%.2f", v), "0"), ".")
}

type canvas struct {
	strings.Builder
	o        Options
	warn     []string
	icons    map[string]string
	most     float64 // the largest volume in the drawing
	textures map[string]string
	urls     map[string]string // links behind reference letters
	m        func(name, s string) float64
}

func (c *canvas) f(format string, a ...any) { fmt.Fprintf(c, format, a...) }

func (c *canvas) text(style, colour, anchor string, x, y float64, s string) {
	c.f(`<text class="%s" x="%s" y="%s" fill="%s"`, style, n(x), n(y), colour)
	if anchor != "" {
		c.f(` text-anchor="%s"`, anchor)
	}
	if !model.IsRich(s) {
		c.f(">%s</text>\n", esc.Replace(s))
		return
	}
	c.WriteString(` xml:space="preserve">`)
	shift := 0.0
	noted := false
	for _, r := range model.Runs(s) {
		url := ""
		if r.Note {
			if noted {
				r.Text = "," + r.Text
			}
			url = c.urls[strings.TrimPrefix(r.Text, ",")]
		}
		noted = r.Note
		if url != "" {
			c.f(`<a href="%s" target="_blank">`, esc.Replace(url))
		}
		size, at := styles[style].size, 0.0
		c.WriteString("<tspan")
		switch {
		case r.Code:
			size *= codeSize
			c.WriteString(` class="code"`)
		case r.Bold:
			c.WriteString(` font-weight="600"`)
		case r.Italic:
			c.WriteString(` class="slant"`)
		}
		if r.Super || r.Note {
			at, size = -.36*size, size*scriptSize
		} else if r.Sub {
			at, size = .18*size, size*scriptSize
		}
		if size != styles[style].size {
			c.f(` style="font-size:%spx"`, n(size))
		}
		if at != shift {
			c.f(` dy="%s"`, n(at-shift))
			shift = at
		}
		c.f(">%s</tspan>", esc.Replace(r.Text))
		if url != "" {
			c.WriteString("</a>")
		}
	}
	c.WriteString("</text>\n")
}

func lineColour(t Theme, l model.Line) string {
	switch l {
	case model.Data:
		return t.Data
	case model.Access:
		return t.Access
	case model.Operations:
		return t.Operations
	}
	return t.Request
}

func stroke(t Theme, l model.Line) string { return strokeAt(t, l, 0) }

// strokeAt draws a line style at another width. 0 keeps the usual one.
func strokeAt(t Theme, l model.Line, width float64) string {
	k := t.Strokes[l]
	if width > 0 {
		k.Width = width
	}
	return fmt.Sprintf(`fill="none" stroke="%s" stroke-width="%s"%s`, lineColour(t, l), n(k.Width), dashes(k.Dash))
}

func dashes(name string) string {
	switch name {
	case "dashed":
		return ` stroke-dasharray="6 4"`
	case "dotted":
		return ` stroke-dasharray="1.5 3.5" stroke-linecap="round"`
	case "long":
		return ` stroke-dasharray="12 5"`
	}
	return ""
}

var tones = map[string]string{"bronze": "#A8642A", "silver": "#8C98A4", "gold": "#C99A1B", "good": "#2E8555", "warn": "#C77700", "bad": "#C0362C"}

var allLines = []model.Line{model.Request, model.Data, model.Access, model.Operations}

// SVG draws the diagram. Width and height are CSS pixels.
func SVG(d *model.Diagram, r *layout.Result, o Options) (svg string, w, h float64, warnings []string) {
	c := &canvas{o: o, icons: map[string]string{}, m: o.Measure}
	if c.m == nil {
		c.m = Measure
	}
	t := o.Theme
	c.urls = map[string]string{}
	for _, e := range d.Edges {
		c.most = max(c.most, e.Volume)
	}
	for _, x := range d.Refs {
		if x.URL != "" && !o.Bare { // the viewer puts links in its panel
			c.urls[x.Mark] = x.URL
		}
	}

	c.ground(r)
	for _, b := range r.Boxes {
		if b.Container {
			c.element(b, c.container)
		} else if b.Hex > 0 {
			c.element(b, c.cell)
		}
	}
	c.coast(r)
	hops := crossings(r)
	for i, rt := range r.Routes {
		c.route(rt, hops[i])
	}
	c.chevrons(r, hops)
	for _, b := range r.Boxes {
		switch {
		case b.Container:
			c.element(b, c.header)
		case b.Hex > 0:
			c.element(b, c.town)
		default:
			c.element(b, c.card)
		}
	}
	for _, rt := range r.Routes {
		if rt.Label != nil {
			c.f(`<g class="ln tag" data-line="%s" data-from="%s" data-to="%s">`+"\n", rt.Edge.Line, esc.Replace(rt.Edge.From.ID), esc.Replace(rt.Edge.To.ID))
			c.label(r, rt)
			c.WriteString("</g>\n")
		}
	}
	w, h = r.W, r.H
	if r.Numbered {
		w = max(w, 420)
		h = c.key(r, w, h)
	}
	var used []model.Line
	for _, l := range allLines {
		if slices.ContainsFunc(r.Routes, func(x *layout.Route) bool { return x.Edge.Line == l }) {
			used = append(used, l)
		}
	}
	if len(used) > 1 && !o.Bare {
		y, x := h+18, 4.0
		for _, l := range used {
			c.f(`<path d="M%s %sh28" %s%s/>`+"\n", n(x), n(y), stroke(t, l), sample(r, o.Prefix, l))
			c.text("small", t.Muted, "", x+36, y+4, string(l))
			x += 36 + c.m("small", string(l)) + 24
		}
		w, h = max(w, x-20), h+30
	}
	if least, most := volumes(d); !o.Bare && most != nil && most.Volume > least.Volume {
		y, x := h+14, 4.0
		for _, e := range []*model.Edge{least, most} {
			text := model.Amount(e.Volume, e.Unit)
			c.f(`<path d="M%s %sh28" %s/>`+"\n", n(x), n(y), strokeAt(t, e.Line, c.width(e)))
			c.text("small", t.Muted, "", x+36, y+4, text)
			x += 36 + c.m("small", text) + 24
		}
		w, h = max(w, x-20), h+28
	}
	if len(d.Keys) > 0 && !o.Bare {
		y, x := h+8, 4.0
		for _, k := range d.Keys {
			wide := 28 + c.m("small", k.Label) + 20
			if x > 4 && x+wide > max(w, 420) {
				x, y, h = 4, y+22, h+22
			}
			c.f(`%s`+"\n", swatch(k.Style, x, y))
			if u := c.texture(k.Style); u != "" {
				c.f(`<path d="M%s %sh20v13h-20Z" fill="%s"/>`+"\n", n(x), n(y), u)
			}
			c.text("small", t.Muted, "", x+28, y+10, k.Label)
			x += wide
			w = max(w, x-20)
		}
		h += 28
	}

	if cited := d.Cited(); len(cited) > 0 && !o.Bare && !o.NoRefs {
		y := h + 10
		for _, x := range cited {
			room := max(w, 420) - 26
			lines := []string{}
			if x.Text != "" {
				lines = c.wrap(x.Text, room)
			}
			link := shorten(x.URL, func(s string) bool { return c.m("small", s) <= room })
			c.text("small", t.Ink, "", 4, y+10, x.Mark)
			for i, s := range lines {
				if i > 0 {
					y += 16
				}
				c.text("small", t.Muted, "", 22, y+10, s)
				w = max(w, 22+c.m("small", s)+4)
			}
			if link != "" {
				at := 22.0
				if len(lines) > 0 {
					at += c.m("small", lines[len(lines)-1]) + 8
					if at+c.m("small", link) > room+22 {
						at, y = 22, y+16
					}
				}
				c.f(`<a href="%s" target="_blank">`, esc.Replace(x.URL))
				c.text("small", t.Data, "", at, y+10, link)
				c.WriteString("</a>\n")
				w = max(w, at+c.m("small", link)+4)
			}
			y += 19
		}
		h = y + 4
	}

	var out strings.Builder
	title := d.Title
	if title == "" {
		title = "Diagram"
	}
	fmt.Fprintf(&out, `<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 %s %s" role="img" aria-label="%s">`+"\n",
		n(w), n(h), n(w), n(h), esc.Replace(title))
	if !o.Bare {
		fmt.Fprintf(&out, "<title>%s</title>\n<desc>%s</desc>\n<style>\n", esc.Replace(title), esc.Replace(Describe(d)))
		out.WriteString(css(t, o.EmbedFonts, c.String()+title))
		out.WriteString("</style>\n")
	}
	out.WriteString("<defs>\n")
	seen := map[string]bool{}
	for _, rt := range r.Routes {
		wide := c.width(rt.Edge)
		for _, shape := range []string{rt.Edge.Head, rt.Edge.Tail} {
			if id := markerID(o.Prefix, rt.Edge.Line, shape, wide); id != "" && !seen[id] {
				seen[id] = true
				out.WriteString(marker(id, shape, lineColour(t, rt.Edge.Line), t.Paper, wide))
			}
		}
	}
	for _, l := range used { // the legend shows each style at its usual width
		if id := markerID(o.Prefix, l, model.Heads[l], 0); !o.Bare && !seen[id] {
			out.WriteString(marker(id, model.Heads[l], lineColour(t, l), t.Paper, 0))
		}
	}
	for _, id := range slices.Sorted(maps.Keys(c.textures)) {
		out.WriteString(c.textures[id])
	}
	fmt.Fprintf(&out, "</defs>\n<rect width=\"100%%\" height=\"100%%\" fill=\"%s\"/>\n", t.Paper)
	out.WriteString(c.String())
	out.WriteString("</svg>\n")
	return out.String(), w, h, c.warn
}

// shorten drops what a printed address doesn't need, then cuts the middle.
func shorten(url string, fits func(string) bool) string {
	_, s, _ := strings.Cut(url, "://")
	s = strings.TrimSuffix(strings.TrimPrefix(s, "www."), "/")
	rs := []rune(s)
	for cut := 1; !fits(s) && cut < len(rs)-8; cut++ {
		keep := (len(rs) - cut) / 2
		s = string(rs[:keep]) + "…" + string(rs[len(rs)-keep:])
	}
	return s
}

// css holds the type styles, and the fonts themselves when asked.
func css(t Theme, embed bool, drawing string) string {
	var out strings.Builder
	slant := strings.Contains(drawing, `class="slant"`)
	if embed {
		for _, f := range fontFiles(t, drawing) {
			if f.style == "italic" && !slant {
				continue
			}
			fmt.Fprintf(&out, "@font-face{font-family:\"%s\";font-weight:%d;font-style:%s;src:url(data:font/ttf;base64,%s)}\n", f.name, f.weight, f.style, base64.StdEncoding.EncodeToString(f.data))
		}
	}
	if slant {
		fmt.Fprintf(&out, ".slant{font-family:%s;font-style:italic;font-weight:400}\n", families(slantName+", "+t.Sans))
	}
	if strings.Contains(drawing, `class="code"`) {
		fmt.Fprintf(&out, ".code{font-family:%s;font-weight:400}\n", families(t.Mono))
	}
	for _, k := range []string{"title", "head", "text", "small", "mono", "badge"} {
		s := styles[k]
		fam := t.Sans
		if s.mono {
			fam = t.Mono
		}
		fmt.Fprintf(&out, ".%s{font-family:%s;font-size:%spx;font-weight:%d}\n", k, families(fam), n(s.size), s.weight)
	}
	return out.String()
}

// element groups everything drawn for one element, so a viewer can find it.
func (c *canvas) element(b *layout.Box, draw func(*layout.Box)) {
	c.f(`<g class="el" data-id="%s">`+"\n", esc.Replace(b.Node.ID))
	if s := b.Node.Tip; s != "" && !c.o.Bare { // the interactive page draws its own
		c.f("<title>%s</title>", esc.Replace(model.Plain(s)))
	}
	draw(b)
	c.WriteString("</g>\n")
}

// family is the name a font file goes by, the first in the theme's list.
func family(t Theme, which string) string {
	list, own := t.Sans, "Mermarch Sans"
	if which == "mono" {
		list, own = t.Mono, "Mermarch Mono"
	}
	if t.Fonts[which] == nil {
		return own
	}
	name, _, _ := strings.Cut(list, ",")
	return strings.TrimSpace(strings.ReplaceAll(name, "'", ""))
}

func families(s string) string {
	var out []string
	for _, f := range strings.Split(s, ",") {
		if f = strings.TrimSpace(f); strings.Contains(f, " ") {
			f = "'" + strings.ReplaceAll(f, "'", "") + "'"
		}
		out = append(out, f)
	}
	return strings.Join(out, ",")
}

func (c *canvas) container(b *layout.Box) {
	r := b.Rect
	c.f(`<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="%s" stroke="%s"%s/>`+"\n",
		n(r.X+.5), n(r.Y+.5), n(r.W-1), n(r.H-1), n(c.o.Theme.Radius*4/3), c.surface(b), b.Node.Style.Border, edge(b.Node)+clear(b.Node.Style))
	if u := c.texture(b.Node.Style); u != "" {
		c.f(`<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="%s" pointer-events="none"/>`+"\n",
			n(r.X+.5), n(r.Y+.5), n(r.W-1), n(r.H-1), n(c.o.Theme.Radius*4/3), u)
	}
}

func (c *canvas) surface(b *layout.Box) string {
	if b.Node.Style.Fill != "" {
		return b.Node.Style.Fill
	}
	return c.o.Theme.Surfaces[b.Depth%2]
}

func edge(nd *model.Node) string {
	if nd.Style.Dash == "" && nd.Status == "planned" {
		return ` stroke-dasharray="5 4"`
	}
	return dashes(nd.Style.Dash)
}

// header sits above lines, on a patch of the container's own colour, so a line
// entering through the top never runs through the words.
func (c *canvas) header(b *layout.Box) {
	x, y := b.Rect.X+layout.Pad, b.Rect.Y+24.5
	nd := b.Node
	t := nd.Style
	w := c.m("head", nd.Label)
	if icon := nd.HasIcon(); icon {
		w += 24
	}
	if nd.Meta != "" {
		w += 12 + c.m("mono", nd.Meta)
	}
	c.f(`<rect x="%s" y="%s" width="%s" height="18" fill="%s"/>`+"\n", n(x-4), n(b.Rect.Y+11), n(w+8), c.surface(b))
	if nd.HasIcon() {
		c.icon(nd, x, b.Rect.Y+12, 16)
		x += 24
	}
	c.text("head", t.Ink, "", x, y, nd.Label)
	x += c.m("head", nd.Label) + 12
	if nd.Meta != "" {
		c.text("mono", t.Muted, "", x, y, nd.Meta)
	}
	if nd.Detail != "" {
		dw := c.m("text", nd.Detail)
		right := b.Rect.X + b.Rect.W - layout.Pad
		c.f(`<rect x="%s" y="%s" width="%s" height="18" fill="%s"/>`+"\n", n(right-dw-4), n(b.Rect.Y+11), n(dw+8), c.surface(b))
		c.text("text", t.Muted, "end", right, y, nd.Detail)
	}
}

// clear is the fill's own opacity. Words and edges stay solid, so a pale card
// can still be read.
func clear(s model.Style) string {
	if s.Opacity == 0 || s.Opacity == 1 || s.Fill == "" {
		return ""
	}
	return fmt.Sprintf(` fill-opacity="%s"`, n(s.Opacity))
}

// texture is a small repeating tile, drawn over a fill. Each pairing of texture
// and colour is stored once in a drawing.
func (c *canvas) texture(s model.Style) string {
	if s.Texture == "" || s.Texture == "none" {
		return ""
	}
	line := fmt.Sprintf(`stroke="%s" stroke-width="1"`, s.Mark)
	body := map[string]string{
		"hatch":      `<path d="M-1 1L1 -1M0 7L7 0M6 8L8 6" ` + line + `/>`,
		"crosshatch": `<path d="M-1 1L1 -1M0 7L7 0M6 8L8 6M-1 6L1 8M0 0L7 7M6 -1L8 1" ` + line + `/>`,
		"lines":      `<path d="M0 3.5H7" ` + line + `/>`,
		"dots":       fmt.Sprintf(`<circle cx="3.5" cy="3.5" r="1.1" fill="%s"/>`, s.Mark),
	}[s.Texture]
	id := c.o.Prefix + s.Texture + "-" + strings.TrimPrefix(s.Mark, "#")
	if c.textures == nil {
		c.textures = map[string]string{}
	}
	c.textures[id] = fmt.Sprintf(`<pattern id="%s" width="7" height="7" patternUnits="userSpaceOnUse">%s</pattern>`+"\n", id, body)
	return "url(#" + id + ")"
}

// outline is the path of a card's edge.
func outline(shape string, x, y, w, h, radius float64) string {
	switch shape {
	case "cut":
		const k = 8
		return fmt.Sprintf("M%s %sh%sl8 8v%sl-8 8h%sl-8 -8v%sZ", n(x+k), n(y), n(w-2*k), n(h-2*k), n(2*k-w), n(2*k-h))
	case "fold":
		return fmt.Sprintf("M%s %sh%sl10 10v%sh%sZ", n(x), n(y), n(w-10), n(h-10), n(-w))
	case "cylinder":
		return fmt.Sprintf("M%s %sa%s 5 0 0 1 %s 0v%sa%s 5 0 0 1 %s 0Z", n(x), n(y+5), n(w/2), n(w), n(h-10), n(w/2), n(-w))
	case "round":
		radius = min(16, h/2)
	}
	r := min(radius, h/2)
	return fmt.Sprintf("M%s %sh%sa%[4]s %[4]s 0 0 1 %[4]s %[4]sv%[5]sa%[4]s %[4]s 0 0 1 -%[4]s %[4]sh%[6]sa%[4]s %[4]s 0 0 1 -%[4]s -%[4]sv%[7]sa%[4]s %[4]s 0 0 1 %[4]s -%[4]sZ",
		n(x+r), n(y), n(w-2*r), n(r), n(h-2*r), n(2*r-w), n(2*r-h))
}

// swatch shows a style in the legend.
func swatch(s model.Style, x, y float64) string {
	fill, line := s.Fill, s.Border
	if s.Look == "bar" {
		return fmt.Sprintf(`<path d="M%s %sh20v13h-20Z" fill="%s" stroke="%s"/><path d="M%s %sh4v13h-4Z" fill="%s"/>`, n(x), n(y), fill, line, n(x), n(y), s.Accent)
	}
	if fill == "" {
		fill = "none"
	}
	if s.Look == "plain" {
		line = "none"
	}
	return fmt.Sprintf(`<path d="%s" fill="%s" stroke="%s"%s/>`, outline(map[bool]string{true: "", false: s.Shape}[s.Shape == "round" || s.Shape == "cut" || s.Shape == "fold"], x, y, 20, 13, 2), fill, line, dashes(s.Dash)+clear(s))
}

func (c *canvas) card(b *layout.Box) {
	r, nd := b.Rect, b.Node
	t, f := nd.Style, layout.FrameOf(nd, b.Small)
	line, extra := t.Border, edge(nd)
	fill := t.Fill
	if fill == "" {
		fill, extra = "none", extra+` pointer-events="all"`
	}
	extra += clear(t)
	switch t.Look {
	case "outline":
		extra += ` stroke-width="1.5"`
	case "plain":
		line = "none"
	}
	if nd.Root {
		line, extra = c.o.Theme.Ink, ` stroke-width="2.5"`+clear(t)
	}
	path := outline(t.Shape, r.X+.5, r.Y+.5, r.W-1, r.H-1, c.o.Theme.Radius)
	c.f(`<path d="%s" class="face" fill="%s" stroke="%s"%s/>`+"\n", path, fill, line, extra)
	if u := c.texture(t); u != "" {
		c.f(`<path d="%s" fill="%s" pointer-events="none"/>`+"\n", path, u)
	}
	switch {
	case t.Look == "bar" && (t.Shape == "round" || t.Shape == "cut" || t.Shape == "cylinder"):
		// A stripe down the straight part of the side.
		c.f(`<path d="M%s %sv%s" stroke="%s" stroke-width="4" stroke-linecap="round"/>`+"\n", n(r.X+5), n(r.Y+13), n(r.H-26), t.Accent)
	case t.Look == "bar":
		k := min(c.o.Theme.Radius, r.H/2)
		if t.Shape == "fold" {
			k = 0
		}
		c.f(`<path d="M%s %sa%s %s 0 0 0 %s %sv%sa%s %s 0 0 0 %s %sZ" fill="%s"/>`+"\n",
			n(r.X+max(k, 4)), n(r.Y), n(max(k, 4)), n(max(k, .01)), n(-max(k, 4)), n(k), n(r.H-2*k), n(max(k, 4)), n(max(k, .01)), n(max(k, 4)), n(k), t.Accent)
	}
	switch t.Shape {
	case "cylinder":
		c.f(`<path d="M%s %sa%s 5 0 0 0 %s 0" fill="none" stroke="%s"/>`+"\n", n(r.X+.5), n(r.Y+5.5), n(r.W/2-.5), n(r.W-1), mark(t))
	case "fold":
		c.f(`<path d="M%s %sv10h10" fill="none" stroke="%s"/>`+"\n", n(r.X+r.W-10.5), n(r.Y+.5), mark(t))
	}
	if len(b.Rows) > 0 {
		c.rows(b, f)
		r.H = f.Top + b.Head + f.Pad // the words keep to the top part
	}
	x := r.X + f.Pad
	th := float64(len(b.Title))*layout.TitleH + float64(len(b.Meta)+len(b.Detail))*layout.DetailH
	top := r.Y + f.Top + (r.H-f.Top-f.Pad-th)/2
	anchor := ""
	switch {
	case f.Tile:
		top = r.Y + f.Top + (r.H-f.Top-f.Pad-th-f.Icon-f.Gap)/2
		if f.Icon > 0 {
			c.icon(nd, r.X+(r.W-f.Icon)/2, top, f.Icon)
		}
		top += f.Icon + f.Gap
		x, anchor = r.X+r.W/2, "middle"
	case f.Icon > 0:
		iy := r.Y + f.Top + (r.H-f.Top-f.Pad-f.Icon)/2
		if r.H > 56 && !b.Small { // tall cards line up from the top
			top = r.Y + f.Top
			iy = top
		}
		c.icon(nd, x, iy, f.Icon)
		x += f.Icon + f.Gap
	}
	if tone := tones[nd.Tone]; tone != "" {
		dx, ring := f.Pad, ""
		if t.Shape == "fold" {
			dx += 8
		}
		if t.Fill != "" && model.Contrast(tone, t.Fill) < 2 {
			ring = ` stroke="` + t.Ink + `"`
		}
		c.f(`<circle cx="%s" cy="%s" r="4" fill="%s"%s/>`+"\n", n(r.X+r.W-dx), n(r.Y+max(f.Pad, 11)+f.Top-f.Pad), tone, ring)
	}
	y := top
	for _, s := range b.Title {
		c.text("title", t.Ink, anchor, x, y+13, s)
		y += layout.TitleH
	}
	for _, s := range b.Meta {
		c.text("mono", t.Muted, anchor, x, y+11, s)
		y += layout.DetailH
	}
	for _, s := range b.Detail {
		c.text("text", t.Muted, anchor, x, y+11.5, s)
		y += layout.DetailH
	}
}

// rows draws what a card lists under its words.
func (c *canvas) rows(b *layout.Box, f layout.Frame) {
	r, t := b.Rect, b.Node.Style
	y := r.Y + f.Top + b.Head + layout.RowGap
	c.f(`<path d="M%s %sh%s" stroke="%s"/>`+"\n", n(r.X+f.Pad), n(math.Round(y)+.5), n(r.W-2*f.Pad), mark(t))
	y += layout.RowGap
	for _, row := range b.Rows {
		style := "text"
		if row.Key {
			style = "head"
		} else if row.Code {
			style = "mono"
		}
		if row.Left != "" {
			c.text(style, t.Ink, "", r.X+f.Pad, y+11.5, row.Left)
		}
		if row.Right != "" {
			c.text("text", t.Muted, "end", r.X+r.W-f.Pad, y+11.5, row.Right)
		}
		y += layout.RowH
	}
}

// mark is the colour of a fold or a cylinder's rim, visible on any fill.
func mark(s model.Style) string {
	if s.Fill != "" && model.Contrast(s.Border, s.Fill) < 1.4 {
		return s.Ink
	}
	return s.Border
}

func (c *canvas) badge(x, y float64, i int) {
	c.f(`<circle cx="%s" cy="%s" r="%s" fill="%s" stroke="%s" stroke-width="1.5"/>`, n(x), n(y), n(layout.BadgeR), c.o.Theme.Badge, c.o.Theme.Paper)
	c.text("badge", model.On(c.o.Theme.Badge), "middle", x, y+3.8, fmt.Sprint(i))
}

func (c *canvas) label(res *layout.Result, r *layout.Route) {
	if r.Label == nil {
		return
	}
	l := r.Label
	if r.Number > 0 {
		c.badge(l.X+l.W/2, l.Y+l.H/2, r.Number)
		return
	}
	fill := c.o.Theme.Paper
	deep := -1
	for _, b := range res.Boxes {
		if q := b.Rect; b.Container && b.Depth > deep && l.X >= q.X && l.Y >= q.Y && l.X+l.W <= q.X+q.W && l.Y+l.H <= q.Y+q.H {
			fill, deep = c.surface(b), b.Depth
		}
	}
	c.f(`<rect x="%s" y="%s" width="%s" height="%s" rx="4" fill="%s"/>`+"\n", n(l.X), n(l.Y), n(l.W), n(l.H), fill)
	c.text("small", c.o.Theme.Ink, "middle", l.X+l.W/2, l.Y+l.H/2+4, r.Edge.Label)
}

// key lists numbered labels under the drawing, reading down each column.
func (c *canvas) key(res *layout.Result, w, h float64) float64 {
	var items []*layout.Route
	seen := map[int]bool{}
	for _, r := range res.Routes {
		if r.Number > 0 && !seen[r.Number] {
			seen[r.Number] = true
			items = append(items, r)
		}
	}
	slices.SortFunc(items, func(a, b *layout.Route) int { return a.Number - b.Number })
	wide := 0.0
	for _, r := range items {
		wide = max(wide, c.m("text", r.Edge.Label))
	}
	cols := 1
	if len(items) > 3 {
		most := 4
		if c.o.Bare {
			most = 8
		}
		cols = max(1, min(most, int((w+16)/(wide+62))))
		if w >= 560 {
			cols = max(cols, 2)
		}
	}
	cw := (w - 8 - 24*float64(cols-1)) / float64(cols)
	per := (len(items) + cols - 1) / cols
	y0 := h + 16
	c.f(`<path d="M4 %sH%s" stroke="%s"/>`+"\n", n(h+6), n(w-4), c.o.Theme.Border)
	bottom := y0
	for col := range cols {
		y, x := y0, 4+float64(col)*(cw+24)
		for _, r := range items[min(col*per, len(items)):min((col+1)*per, len(items))] {
			c.badge(x+layout.BadgeR+1, y+layout.BadgeR+1, r.Number)
			for i, s := range c.wrap(r.Edge.Label, cw-30) {
				if i > 0 {
					y += 15
				}
				c.text("text", c.o.Theme.Ink, "", x+28, y+14, s)
			}
			y += 25
		}
		bottom = max(bottom, y)
	}
	return bottom
}

func (c *canvas) wrap(s string, w float64) []string {
	var out []string
	line := ""
	for _, x := range model.Words(s) {
		if strings.Contains(x, model.Break) {
			continue
		}
		if line != "" && c.m("text", line+" "+x) > w {
			out, line = append(out, line), x
		} else {
			line = strings.TrimSpace(line + " " + x)
		}
	}
	return append(out, line)
}

func (c *canvas) icon(nd *model.Node, x, y, size float64) {
	if data := c.vendor(nd); data != "" && c.o.Shared != nil {
		id := fmt.Sprintf("icon-%x", sha256.Sum256([]byte(data)))[:21]
		c.o.Shared[id] = data
		c.f(`<use href="#%s" transform="translate(%s %s) scale(%s)"/>`+"\n", id, n(x), n(y), n(size/24))
		return
	} else if data != "" {
		c.f(`<image x="%s" y="%s" width="%s" height="%s" href="%s"/>`+"\n", n(x), n(y), n(size), n(size), data)
		return
	}
	g := glyphs[model.Kinds[nd.Kind].Glyph]
	if own, ok := glyphs[nd.Icon]; ok {
		g = own
	}
	c.f(`<g transform="translate(%s %s) scale(%s)" fill="none" stroke="%s" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">%s</g>`+"\n",
		n(x), n(y), n(size/24), nd.Style.Glyph, g)
}

var unsafe = regexp.MustCompile(`(?i)<script|<foreignObject|\son\w+\s*=|<!ENTITY|(?:href|src)\s*=\s*["'][^#"']`)

// vendor returns an official icon as a data URI. Icons are shown exactly as the
// vendor supplies them, and an <image> can't run scripts or load other files.
func (c *canvas) vendor(nd *model.Node) string {
	pack, _, ok := strings.Cut(nd.Kind, ".")
	want := model.Kinds[nd.Kind].Vendor
	if nd.Icon != "" {
		if _, own := glyphs[nd.Icon]; own {
			return ""
		}
		pack, want, ok = strings.Cut(nd.Icon, "/")
	}
	if !ok || want == "" {
		if nd.Icon != "" {
			c.warn = append(c.warn, fmt.Sprintf("%s: icon `%s` should look like `azure/Key-Vaults`", nd.Pos, nd.Icon))
		}
		return ""
	}
	id := pack + "/" + want
	if v, done := c.icons[id]; done {
		return v
	}
	c.icons[id] = ""
	dir := c.o.Icons[pack]
	if dir == "" {
		return ""
	}
	var found string
	filepath.WalkDir(dir, func(p string, e os.DirEntry, err error) error {
		if err != nil || e.IsDir() || !strings.HasSuffix(p, ".svg") {
			return nil
		}
		name := strings.TrimSuffix(filepath.Base(p), ".svg")
		if i := strings.Index(name, "icon-service-"); i >= 0 {
			name = name[i+len("icon-service-"):]
		}
		name, _, _ = strings.Cut(name, "(")
		if strings.EqualFold(name, want) && (found == "" || p < found) {
			found = p
		}
		return nil
	})
	if found == "" {
		c.warn = append(c.warn, fmt.Sprintf("the %s icon pack has no `%s`, so a neutral icon is used", pack, want))
		return ""
	}
	b, err := os.ReadFile(found)
	if err != nil || len(b) > 1<<20 || unsafe.Match(b) {
		c.warn = append(c.warn, fmt.Sprintf("skipped icon %s, because it is unreadable, too large or contains active content", filepath.Base(found)))
		return ""
	}
	c.icons[id] = "data:image/svg+xml;base64," + base64.StdEncoding.EncodeToString(b)
	return c.icons[id]
}

// Describe writes the connections as sentences for screen readers.
func Describe(d *model.Diagram) string {
	var s []string
	for _, e := range d.Edges {
		t := model.Plain(e.From.Label) + " to " + model.Plain(e.To.Label)
		if e.Label != "" {
			t += ": " + model.Plain(e.Label)
		}
		s = append(s, t)
	}
	if len(s) == 0 {
		d.Root.Walk(func(x *model.Node) { s = append(s, model.Plain(x.Label)) })
	}
	return strings.Join(s, ". ")
}
