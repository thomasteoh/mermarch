package model

import (
	"fmt"
	"strings"
	"unicode"
)

// Rich text is a plain string with invisible switches in it, so it can be
// measured, wrapped and passed around like any other label. The switches are
// Unicode noncharacters, which never appear in real text. Each turns one
// setting on, then off again.
const (
	bold   = '\uFDD0'
	italic = '\uFDD1'
	code   = '\uFDD2'
	super  = '\uFDD3'
	sub    = '\uFDD4'
	newln  = '\uFDD5'
	note   = '\uFDD6'
)

// Break is a forced line break. It stands as a word of its own.
const Break = string(newln)

// Run is a stretch of text in one style.
type Run struct {
	Text                                 string
	Bold, Italic, Code, Super, Sub, Note bool
}

func (r *Run) flip(c rune) bool {
	switch c {
	case bold:
		r.Bold = !r.Bold
	case italic:
		r.Italic = !r.Italic
	case code:
		r.Code = !r.Code
	case super:
		r.Super = !r.Super
	case sub:
		r.Sub = !r.Sub
	case note:
		r.Note = !r.Note
	default:
		return false
	}
	return true
}

func (r Run) marks() string {
	s := ""
	for _, m := range []struct {
		on bool
		c  rune
	}{{r.Bold, bold}, {r.Italic, italic}, {r.Code, code}, {r.Super, super}, {r.Sub, sub}, {r.Note, note}} {
		if m.on {
			s += string(m.c)
		}
	}
	return s
}

// IsRich reports whether a string has any styling in it.
func IsRich(s string) bool {
	return strings.ContainsFunc(s, func(r rune) bool { return r >= bold && r <= note })
}

// Runs splits rich text by style.
func Runs(s string) []Run {
	var out []Run
	var now Run
	add := func(text string) {
		if text == "" {
			return
		}
		r := now
		if i := len(out) - 1; i >= 0 {
			last := out[i]
			last.Text = ""
			if last == r {
				out[i].Text += text
				return
			}
		}
		r.Text = text
		out = append(out, r)
	}
	from := 0
	for i, c := range s {
		if c < bold || c > note {
			continue
		}
		add(s[from:i])
		from = i + len(string(c))
		if c == newln {
			add(" ")
		}
		now.flip(c)
	}
	add(s[from:])
	return out
}

// Plain drops the styling and reference marks, for titles, search and formats without it.
func Plain(s string) string {
	if !IsRich(s) {
		return s
	}
	var b strings.Builder
	runs := Runs(s)
	for i := 0; i < len(runs); i++ {
		r := runs[i]
		if r.Note {
			continue
		}
		text := r.Text
		for i+1 < len(runs) && !runs[i+1].Note && runs[i+1].Super == r.Super && runs[i+1].Sub == r.Sub {
			i++
			text += runs[i].Text
		}
		if len([]rune(text)) > 1 && (r.Super || r.Sub) {
			text = "(" + text + ")"
		}
		if r.Super {
			b.WriteString("^")
		} else if r.Sub {
			b.WriteString("_")
		}
		b.WriteString(text)
	}
	return strings.Join(strings.Fields(b.String()), " ")
}

// Words splits at spaces and repeats the switches, so each word stands alone.
func Words(s string) []string { return Closed(strings.Fields(s)) }

// Closed makes each piece of a split string stand alone.
func Closed(parts []string) []string {
	var now Run
	for i, p := range parts {
		open := now.marks()
		for _, c := range p {
			now.flip(c)
		}
		if shut := now.marks(); open != "" || shut != "" {
			parts[i] = open + p + shut
		}
	}
	return parts
}

// Rich reads the Markdown that makes sense on one line: **bold**, *italic*,
// `code`, $maths$ and <br>. A backslash keeps a sign as it is. Underscores are
// left alone, because resource names are full of them.
func Rich(s string) (string, error) { return richText(s, nil) }

// richText also reads [^name], when it's told how to number references.
func richText(s string, cite func(key string) string) (string, error) {
	if !strings.ContainsAny(s, "*`$<\\[") && !IsRich(s) {
		return s, nil
	}
	rs := []rune(strings.Map(func(r rune) rune {
		if r >= bold && r <= note {
			return -1
		}
		return r
	}, s))
	var b strings.Builder
	at := func(i int) rune {
		if i < 0 || i >= len(rs) {
			return ' '
		}
		return rs[i]
	}
	for i := 0; i < len(rs); i++ {
		switch c := rs[i]; {
		case c == '\\' && strings.ContainsRune("*`$<[", at(i+1)):
			i++
			b.WriteRune(rs[i])
		case c == '`':
			j := i + 1
			for j < len(rs) && rs[j] != '`' {
				j++
			}
			if j == len(rs) || j == i+1 {
				b.WriteRune(c)
				continue
			}
			b.WriteString(string(code) + string(rs[i+1:j]) + string(code))
			i = j
		case c == '$':
			end := mathEnd(rs, i)
			if end < 0 {
				b.WriteRune(c)
				continue
			}
			m, err := maths(string(rs[i+1 : end]))
			if err != nil {
				return "", err
			}
			b.WriteString(m)
			i = end
		case c == '*':
			wide := 1
			if at(i+1) == '*' {
				wide = 2
			}
			end := starEnd(rs, i+wide, wide)
			if end < 0 || unicode.IsSpace(at(i+wide)) || (wide == 1 && isWord(at(i-1))) {
				b.WriteString(strings.Repeat("*", wide))
				i += wide - 1
				continue
			}
			inner, err := richText(string(rs[i+wide:end]), cite)
			if err != nil {
				return "", err
			}
			m := string(map[int]rune{1: italic, 2: bold}[wide])
			b.WriteString(m + inner + m)
			i = end + wide - 1
		case c == '[' && at(i+1) == '^' && cite != nil:
			j := i + 2
			for j < len(rs) && rs[j] != ']' {
				j++
			}
			if j == len(rs) || j == i+2 {
				b.WriteRune(c)
				continue
			}
			before := strings.TrimRight(b.String(), " ")
			b.Reset()
			b.WriteString(before + cite(string(rs[i+2:j])))
			i = j
		case c == '<':
			if tag := strings.ToLower(string(rs[i:min(i+6, len(rs))])); strings.HasPrefix(tag, "<br>") || strings.HasPrefix(tag, "<br/>") || strings.HasPrefix(tag, "<br />") {
				b.WriteString(" " + Break + " ")
				i += strings.IndexByte(tag, '>')
				continue
			}
			b.WriteRune(c)
		default:
			b.WriteRune(c)
		}
	}
	return b.String(), nil
}

func isWord(r rune) bool { return unicode.IsLetter(r) || unicode.IsDigit(r) }

func starEnd(rs []rune, from, wide int) int {
	for i := from + 1; i < len(rs); i++ {
		if rs[i] != '*' {
			continue
		}
		n := 1
		for i+n < len(rs) && rs[i+n] == '*' {
			n++
		}
		if n >= wide && (n == wide || n == 3) && !unicode.IsSpace(rs[i-1]) {
			return i + n - wide
		}
		i += n - 1
	}
	return -1
}

// mathEnd finds the closing $ by pandoc's rule, so "$5 to $10" stays money.
func mathEnd(rs []rune, i int) int {
	if i+1 >= len(rs) || unicode.IsSpace(rs[i+1]) || rs[i+1] == '$' {
		return -1
	}
	for j := i + 1; j < len(rs); j++ {
		if rs[j] == '\\' {
			j++
			continue
		}
		if rs[j] == '$' {
			if unicode.IsSpace(rs[j-1]) || (j+1 < len(rs) && unicode.IsDigit(rs[j+1])) {
				return -1
			}
			return j
		}
	}
	return -1
}

// outsideMaths applies f to the text around formulas, whose braces are LaTeX.
func outsideMaths(s string, f func(string) string) string {
	if !strings.Contains(s, "$") {
		return f(s)
	}
	rs := []rune(s)
	var b strings.Builder
	from := 0
	for i := 0; i < len(rs); i++ {
		if rs[i] == '\\' {
			i++
			continue
		}
		if rs[i] != '$' {
			continue
		}
		if end := mathEnd(rs, i); end > 0 {
			b.WriteString(f(string(rs[from:i])) + string(rs[i:end+1]))
			i, from = end, end+1
		}
	}
	return b.String() + f(string(rs[from:]))
}

// The LaTeX signs the bundled font can draw.
var signs = map[string]string{
	"alpha": "α", "beta": "β", "gamma": "γ", "delta": "δ", "epsilon": "ε", "varepsilon": "ε", "zeta": "ζ", "eta": "η", "theta": "θ", "iota": "ι",
	"kappa": "κ", "lambda": "λ", "mu": "μ", "nu": "ν", "xi": "ξ", "pi": "π", "rho": "ρ", "sigma": "σ", "tau": "τ", "upsilon": "υ", "phi": "φ",
	"varphi": "φ", "chi": "χ", "psi": "ψ", "omega": "ω", "Gamma": "Γ", "Delta": "Δ", "Theta": "Θ", "Lambda": "Λ", "Xi": "Ξ", "Pi": "Π",
	"Sigma": "Σ", "Phi": "Φ", "Psi": "Ψ", "Omega": "Ω",
	"sum": "∑", "prod": "∏", "int": "∫", "partial": "∂", "infty": "∞", "ldots": "…", "dots": "…", "cdots": "…", "prime": "′",
	"%": "%", "$": "$", "_": "_", "&": "&", "#": "#", "{": "{", "}": "}", ",": " ", ";": " ", ":": " ", " ": " ", "quad": " ", "!": "", "left": "", "right": "",
	"log": "log", "ln": "ln", "exp": "exp", "min": "min", "max": "max", "sin": "sin", "cos": "cos", "tan": "tan",
}

// These get a space on each side.
var joins = map[string]string{
	"le": "≤", "leq": "≤", "ge": "≥", "geq": "≥", "ne": "≠", "neq": "≠", "approx": "≈", "times": "×", "pm": "±", "cdot": "·",
	"to": "→", "rightarrow": "→", "leftarrow": "←",
}

type tex struct {
	rs  []rune
	i   int
	src string
}

// maths turns one line of LaTeX into rich text. Fractions become a/b. Anything
// it can't draw is an error, so a formula is never quietly wrong.
func maths(src string) (string, error) {
	t := &tex{rs: []rune(src), src: src}
	out, err := t.list(false, false)
	if err != nil {
		return "", err
	}
	return strings.Join(strings.Fields(out), " "), nil
}

func (t *tex) bad(f string, a ...any) error {
	return fmt.Errorf("can't draw `$%s$` in a label: %s", t.src, fmt.Sprintf(f, a...))
}

func (t *tex) list(inside, script bool) (string, error) {
	var b strings.Builder
	for t.i < len(t.rs) {
		if t.rs[t.i] == '}' {
			if inside {
				t.i++
				return b.String(), nil
			}
			return "", t.bad("there's an extra }")
		}
		start := t.i
		s, err := t.atom(script)
		if err != nil {
			return "", err
		}
		// 1/n beside anything else needs brackets to keep its meaning.
		if head := string(t.rs[start:min(start+6, len(t.rs))]); strings.HasPrefix(head, `\frac`) || strings.HasPrefix(head, `\dfrac`) || strings.HasPrefix(head, `\tfrac`) {
			if !unary(b.String()) || !t.ends() {
				s = "(" + s + ")"
			}
		}
		// A sign at the start, or after another, belongs to its number.
		if (s == " − " || s == " + ") && (script || unary(b.String())) {
			s = strings.TrimSpace(s)
		}
		b.WriteString(s)
	}
	if inside {
		return "", t.bad("a { is never closed")
	}
	return b.String(), nil
}

// ends reports whether the next thing stands apart from what came before.
func (t *tex) ends() bool {
	rest := strings.TrimLeft(string(t.rs[t.i:]), " ")
	if rest == "" || strings.ContainsRune("+-=<>),]|}", rune(rest[0])) {
		return true
	}
	for name := range joins {
		if after, ok := strings.CutPrefix(rest, `\`+name); ok && name != "times" && name != "cdot" && (after == "" || !unicode.IsLetter([]rune(after)[0])) {
			return true
		}
	}
	return false
}

func unary(before string) bool {
	return before == "" || strings.HasSuffix(before, " ") || strings.HasSuffix(before, "(") || strings.HasSuffix(before, "[")
}

func (t *tex) group(script bool) (string, error) {
	for t.i < len(t.rs) && t.rs[t.i] == ' ' {
		t.i++
	}
	if t.i >= len(t.rs) {
		return "", t.bad("something is missing at the end")
	}
	if t.rs[t.i] == '{' {
		t.i++
		return t.list(true, script)
	}
	return t.atom(script)
}

func (t *tex) atom(script bool) (string, error) {
	c := t.rs[t.i]
	t.i++
	switch {
	case c == ' ':
		return "", nil
	case c == '{':
		return t.list(true, script)
	case c == '^' || c == '_':
		if script {
			return "", t.bad("raised or lowered text can't go inside more of it")
		}
		s, err := t.group(true)
		if err != nil {
			return "", err
		}
		m := string(super)
		if c == '_' {
			m = string(sub)
		}
		return m + strings.ReplaceAll(s, " ", "") + m, nil
	case c == '-' || c == '+' || c == '=' || c == '<' || c == '>':
		s := string(c)
		if c == '-' {
			s = "−"
		}
		if script {
			return s, nil
		}
		return " " + s + " ", nil
	case c == '\'':
		return "′", nil
	case c == ',':
		return ", ", nil
	case c == '&' || c == '~':
		return " ", nil
	case c != '\\':
		if unicode.IsLetter(c) {
			return string(italic) + string(c) + string(italic), nil
		}
		return string(c), nil
	}
	from := t.i
	for t.i < len(t.rs) && (t.rs[t.i] >= 'a' && t.rs[t.i] <= 'z' || t.rs[t.i] >= 'A' && t.rs[t.i] <= 'Z') {
		t.i++
	}
	if t.i == from && t.i < len(t.rs) {
		t.i++
	}
	name := string(t.rs[from:t.i])
	if s, ok := joins[name]; ok {
		if script {
			return s, nil
		}
		return " " + s + " ", nil
	}
	if s, ok := signs[name]; ok {
		if r := []rune(s); len(r) == 1 && r[0] >= 'α' && r[0] <= 'ω' {
			s = string(italic) + s + string(italic)
		} else if len(r) > 1 && r[0] < 128 && t.i < len(t.rs) && t.rs[t.i] == ' ' {
			s += " " // log x
		}
		return s, nil
	}
	switch name {
	case "text", "mathrm", "operatorname", "mathbf", "textbf", "mathit":
		if t.i >= len(t.rs) || t.rs[t.i] != '{' {
			return "", t.bad("\\%s needs {...}", name)
		}
		end := t.i
		for end < len(t.rs) && t.rs[end] != '}' {
			end++
		}
		if end == len(t.rs) {
			return "", t.bad("a { is never closed")
		}
		s := strings.ReplaceAll(string(t.rs[t.i+1:end]), "\\", "")
		t.i = end + 1
		if name == "mathbf" || name == "textbf" {
			s = string(bold) + s + string(bold)
		} else if name == "mathit" {
			s = string(italic) + s + string(italic)
		}
		return s, nil
	case "frac", "dfrac", "tfrac":
		a, err := t.group(script)
		if err != nil {
			return "", err
		}
		b, err := t.group(script)
		if err != nil {
			return "", err
		}
		return bracket(a, " ") + "/" + bracket(b, " ·/×"), nil
	case "sqrt":
		if t.i < len(t.rs) && t.rs[t.i] == '[' {
			return "", t.bad("only square roots work")
		}
		a, err := t.group(script)
		if err != nil {
			return "", err
		}
		if len(Runs(a)) == 1 && len([]rune(Plain(a))) == 1 {
			return "√" + a, nil
		}
		return "√(" + strings.TrimSpace(a) + ")", nil
	}
	return "", t.bad("\\%s isn't supported. Put bigger formulas in the text around the diagram", name)
}

// bracket keeps a fraction's meaning once it's on one line.
func bracket(s, when string) string {
	s = strings.TrimSpace(s)
	letters := 0
	for _, r := range Runs(s) {
		if !r.Super && !r.Sub {
			for _, c := range r.Text {
				if unicode.IsLetter(c) {
					letters++
				}
			}
		}
	}
	plain := Plain(s)
	runs := Runs(s)
	word := len(runs) == 1 && !runs[0].Italic && isPlainWord(plain)
	if strings.ContainsAny(plain, when) || (letters > 1 && !word) {
		return "(" + s + ")"
	}
	return s
}

func isPlainWord(s string) bool {
	return !strings.ContainsFunc(s, func(r rune) bool { return !isWord(r) })
}
