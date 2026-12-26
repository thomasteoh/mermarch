package render

import (
	_ "embed"
	"fmt"
	"strings"

	"mermarch/internal/model"

	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
)

//go:embed fonts/source-sans-3-v19-latin-regular.ttf
var sansRegular []byte

//go:embed fonts/source-sans-3-v19-latin-600.ttf
var sansSemibold []byte

//go:embed fonts/jetbrains-mono-v24-latin-regular.ttf
var monoRegular []byte

// These hold Greek and maths signs too. A drawing carries them only if it
// needs them, because they add half again to its size.
//
//go:embed fonts/source-sans-3-greek-regular.ttf
var sansWide []byte

//go:embed fonts/source-sans-3-greek-600.ttf
var semiWide []byte

//go:embed fonts/source-sans-3-greek-italic.ttf
var sansItalic []byte

const (
	slantName  = "Mermarch Italic"
	codeSize   = .88
	scriptSize = .72
)

type style struct {
	size   float64
	weight int
	mono   bool
}

// Styles is the whole type scale.
var styles = map[string]style{
	"title": {14, 600, false},
	"head":  {13, 600, false},
	"text":  {12, 400, false},
	"small": {11.5, 400, false},
	"mono":  {10, 400, true},
	"badge": {11, 600, false},
}

type fontFile struct {
	name   string
	weight int
	style  string
	data   []byte
}

// fontFiles lists the files a drawing needs, in a fixed order.
func fontFiles(t Theme, drawing string) []fontFile {
	sans, semi, mono := sansRegular, sansSemibold, monoRegular
	if strings.ContainsFunc(drawing, func(r rune) bool { return r > 0xFF && !bundled["text"].has(r) }) {
		sans, semi = sansWide, semiWide
	}
	if b := t.Fonts["sans"]; b != nil {
		sans, semi = b, t.Fonts["semibold"]
	}
	if b := t.Fonts["mono"]; b != nil {
		mono = b
	}
	italic := sansItalic
	if b := t.Fonts["italic"]; b != nil {
		italic = b
	}
	return []fontFile{{family(t, "sans"), 400, "normal", sans}, {family(t, "sans"), 600, "normal", semi},
		{family(t, "mono"), 400, "normal", mono}, {slantName, 400, "italic", italic}}
}

type face struct {
	font.Face
	narrow font.Face // the smaller file, when that's what a drawing usually carries
}

func (f face) has(r rune) bool {
	g := f.Face
	if f.narrow != nil {
		g = f.narrow
	}
	_, ok := g.GlyphAdvance(r)
	return ok
}

// A typeface has one face for each text style, and four at size 100 for the
// styling inside a label.
type typeface map[string]face

func open(files []fontFile) (typeface, error) {
	m := typeface{}
	parsed := []*opentype.Font{}
	for _, f := range files {
		p, err := opentype.Parse(f.data)
		if err != nil {
			return nil, fmt.Errorf("a font file can't be read, use TTF or OTF: %w", err)
		}
		parsed = append(parsed, p)
	}
	add := func(k string, which int, size float64) error {
		f, err := opentype.NewFace(parsed[which], &opentype.FaceOptions{Size: size, DPI: 72})
		m[k] = face{Face: f}
		return err
	}
	for k, s := range styles {
		which := 0
		if s.mono {
			which = 2
		} else if s.weight == 600 {
			which = 1
		}
		// Measured at 10 times size, because the face rounds to 1/64 pixel.
		if err := add(k, which, s.size*10); err != nil {
			return nil, err
		}
	}
	for i, k := range []string{"+regular", "+bold", "+code", "+italic"} {
		if err := add(k, i, 100); err != nil {
			return nil, err
		}
	}
	return m, nil
}

var bundled = func() typeface {
	m, err := open([]fontFile{{data: sansWide}, {data: semiWide}, {data: monoRegular}, {data: sansItalic}})
	if err != nil {
		panic(err)
	}
	small, err := opentype.Parse(sansRegular)
	if err != nil {
		panic(err)
	}
	f := m["text"]
	if f.narrow, err = opentype.NewFace(small, &opentype.FaceOptions{Size: 120, DPI: 72}); err != nil {
		panic(err)
	}
	m["text"] = f
	return m
}()

// Measure returns the width of s in the bundled fonts.
func Measure(name, s string) float64 { return bundled.width(name, s) }

// MeasureIn returns a measure for the theme's own fonts.
func MeasureIn(t Theme) (func(name, s string) float64, error) {
	if len(t.Fonts) == 0 {
		return Measure, nil
	}
	m, err := open(fontFiles(t, "Σ"))
	if err != nil {
		return nil, err
	}
	return m.width, nil
}

func (m typeface) width(name, s string) float64 {
	if !model.IsRich(s) {
		return m[name].width(s, styles[name].size, 640)
	}
	w := 0.0
	for _, r := range model.Runs(s) {
		size, k := styles[name].size, "+regular"
		switch {
		case r.Code:
			size, k = size*codeSize, "+code"
		case r.Bold || !r.Italic && styles[name].weight == 600:
			k = "+bold"
		case r.Italic:
			k = "+italic"
		}
		if r.Super || r.Sub || r.Note {
			size *= scriptSize
		}
		w += m[k].width(r.Text, size, 6400/size)
	}
	return w
}

// width counts characters missing from the font as slightly wide, so fallback
// fonts don't overflow a card.
func (f face) width(s string, size, unit float64) float64 {
	w := 0.0
	for _, r := range s {
		a, ok := f.GlyphAdvance(r)
		if !ok {
			w += size
			continue
		}
		w += float64(a) / unit
	}
	return w
}
