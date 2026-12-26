package model

import (
	"net/url"
	"regexp"
	"slices"
	"strings"

	"mermarch/internal/syntax"
)

// Ref is a source or a link out. A drawing marks it with a small letter, so it
// can't be confused with numbered steps or a document's own footnotes. The
// letter follows the order of first use, elements before lines, so every figure drawn from
// one file gives a source the same letter.
type Ref struct {
	Mark string `json:"mark"`
	Raw  string `json:"text"` // Markdown as written, which may hold a citation
	URL  string `json:"url,omitempty"`
	Text string `json:"-"`
}

type refs struct {
	defs  map[string]Ref
	at    map[string]syntax.Pos
	order []string
	used  map[string]syntax.Pos
}

func letters(i int) string {
	s := string(rune('a' + i%26))
	if i >= 26 {
		return letters(i/26-1) + s
	}
	return s
}

// cite returns the mark for a reference, giving it the next letter if it's new.
func (r *refs) cite(key string, pos syntax.Pos) string {
	i := slices.Index(r.order, key)
	if i < 0 {
		i = len(r.order)
		r.order = append(r.order, key)
		if r.used == nil {
			r.used = map[string]syntax.Pos{}
		}
		r.used[key] = pos
	}
	return string(note) + letters(i) + string(note)
}

func webAddress(s string) bool {
	u, err := url.Parse(s)
	return err == nil && (u.Scheme == "https" || u.Scheme == "http") && u.Host != "" && !strings.ContainsAny(s, " \"<>\\")
}

var citation = regexp.MustCompile(`\[([^\]]*@[^\]]*)\]`)

func (r *refs) define(s *syntax.Setting, w []string) error {
	if len(w) < 2 || len(w) > 3 || s.Body != nil {
		return syntax.Errorf(s.Pos, "write `ref name \"What it is\" \"https://...\"`. The address is optional")
	}
	if old, dup := r.at[w[0]]; dup {
		return syntax.Errorf(s.Pos, "the reference `%s` is already defined at %s", w[0], old)
	}
	d := Ref{Raw: w[1]}
	if len(w) == 3 {
		d.URL = w[2]
	} else if webAddress(w[1]) {
		d.Raw, d.URL = "", w[1]
	}
	if d.URL != "" && !webAddress(d.URL) {
		return syntax.Errorf(s.Pos, "`%s` isn't a web address, such as https://example.com/runbook", d.URL)
	}
	var err error
	if d.Text, err = Rich(citation.ReplaceAllStringFunc(d.Raw, func(m string) string { return strings.ReplaceAll(m[1:len(m)-1], "@", "") })); err != nil {
		return syntax.Errorf(s.Pos, "%s", err)
	}
	if r.defs == nil {
		r.defs, r.at = map[string]Ref{}, map[string]syntax.Pos{}
	}
	r.defs[w[0]], r.at[w[0]] = d, s.Pos
	return nil
}

// settle checks that every mark leads somewhere, and lists them in order.
func (r *refs) settle() ([]Ref, error) {
	var out []Ref
	var names []string
	for k := range r.defs {
		names = append(names, k)
	}
	slices.Sort(names)
	for i, k := range r.order {
		d, ok := r.defs[k]
		if !ok {
			hint := closest(k, names)
			if hint != "" {
				hint = ", did you mean `" + hint + "`?"
			} else {
				hint = ". Add `ref " + k + " \"What it is\" \"https://...\"` at the top level"
			}
			return nil, syntax.Errorf(r.used[k], "there's no reference called `%s`%s", k, hint)
		}
		d.Mark = letters(i)
		out = append(out, d)
	}
	return out, nil
}

// Marks lists the reference letters in a label.
func Marks(s string) []string {
	var out []string
	if !strings.ContainsRune(s, note) {
		return nil
	}
	for _, r := range Runs(s) {
		if r.Note {
			out = append(out, r.Text)
		}
	}
	return out
}

// Cited lists the references whose marks appear in this drawing.
func (d *Diagram) Cited() []Ref {
	seen := map[string]bool{}
	see := func(labels ...string) {
		for _, l := range labels {
			for _, m := range Marks(l) {
				seen[m] = true
			}
		}
	}
	d.Root.Walk(func(n *Node) {
		see(n.Label)
		if !n.Hides("detail") {
			see(n.Detail)
		}
	})
	for _, e := range d.Edges {
		see(e.Label)
	}
	var out []Ref
	for _, r := range d.Refs {
		if seen[r.Mark] {
			out = append(out, r)
		}
	}
	return out
}
