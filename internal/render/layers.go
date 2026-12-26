package render

import (
	"fmt"
	"strings"

	"mermarch/internal/layout"
	"mermarch/internal/model"
)

func (c *canvas) region(i int) model.Tint { return c.o.Theme.Regions[i%len(c.o.Theme.Regions)] }

// ground draws what sits behind the elements in layered views.
func (c *canvas) ground(r *layout.Result) {
	isMap := len(r.Regions) > 0
	for i, b := range r.Bands {
		q := b.Rect
		if b.Panel {
			c.f(`<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="%s" stroke="%s"/>`+"\n", n(q.X+.5), n(q.Y+.5), n(q.W-1), n(q.H-1), n(c.o.Theme.Radius*4/3), c.o.Theme.Surfaces[0], c.o.Theme.Border)
			c.text("head", c.o.Theme.Ink, "", b.LabelX, b.TopY+13, b.Label)
			continue
		}
		if isMap {
			if i > 0 {
				c.f(`<path d="M%s %sH%s" stroke="%s" stroke-dasharray="2 5"/>`+"\n", n(b.LabelX), n(q.Y), n(q.W-8), c.o.Theme.Border)
			}
		} else {
			c.f(`<rect x="%s" y="%s" width="%s" height="%s" fill="%s"/>`+"\n", n(q.X), n(q.Y), n(q.W), n(q.H), c.o.Theme.Bands[b.Layer].Fill)
		}
		c.text("head", c.o.Theme.Bands[b.Layer].Ink, "", b.LabelX, b.TopY+13, b.Label)
		c.text("small", c.o.Theme.Muted, "", b.LabelX, b.TopY+30, b.Note)
	}
	for _, t := range r.Titles {
		ink := c.o.Theme.Muted
		if isMap {
			ink = c.region(t.Index).Ink
		}
		if t.W > 0 {
			c.text("small", ink, "middle", t.X+t.W/2, t.Y, t.Text)
			continue
		}
		c.text("head", ink, "", t.X, t.Y, t.Text)
	}
}

func (c *canvas) coast(r *layout.Result) {
	for _, g := range r.Regions {
		var d strings.Builder
		for _, e := range g.Coast {
			fmt.Fprintf(&d, "M%s %sL%s %s", n(e[0].X), n(e[0].Y), n(e[1].X), n(e[1].Y))
		}
		c.f(`<path class="coast" d="%s" fill="none" stroke="%s" stroke-width="2.2" stroke-linecap="round"/>`+"\n", d.String(), c.region(g.Index).Ink)
	}
}

func (c *canvas) cell(b *layout.Box) {
	var p []string
	for _, q := range layout.Hexagon(layout.Point{X: b.Rect.X + b.Rect.W/2, Y: b.Rect.Y + b.Hex}, b.Hex) {
		p = append(p, n(q.X)+","+n(q.Y))
	}
	c.f(`<polygon class="face" points="%s" fill="%s" stroke="%s" stroke-width="1.5"/>`+"\n", strings.Join(p, " "), c.region(b.Region).Fill, c.o.Theme.Paper)
}

// bare is the words alone, for the pale outline behind them.
func bare(s string) string {
	out := ""
	for _, r := range model.Runs(s) {
		out += r.Text
	}
	return out
}

// town marks the element itself, with its name above the dot.
func (c *canvas) town(b *layout.Box) {
	x, y := b.Rect.X+b.Rect.W/2, b.Rect.Y+b.Hex+14
	for i, s := range b.Title {
		ty := y - 14 - 14*float64(len(b.Title)-1-i)
		c.f(`<text class="small halo" x="%s" y="%s" text-anchor="middle" stroke="%s" stroke-width="3.5" stroke-linejoin="round" aria-hidden="true">%s</text>`+"\n",
			n(x), n(ty), c.region(b.Region).Fill, esc.Replace(bare(s)))
		c.text("small", c.o.Theme.Ink, "middle", x, ty, s)
	}
	c.f(`<circle class="dot" cx="%s" cy="%s" r="4.5" fill="%s" stroke="%s" stroke-width="1.5"/>`+"\n", n(x), n(y), c.o.Theme.Ink, c.o.Theme.Paper)
}
