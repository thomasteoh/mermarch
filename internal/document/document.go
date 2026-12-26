// Package document finds mermarch blocks in Markdown and replaces them.
package document

import (
	"fmt"
	"regexp"
	"strings"
)

type Block struct {
	Line   int // first line of source inside the block
	Source string
	Attrs  map[string]string
	ID     string
}

var (
	fence = regexp.MustCompile("^( {0,3})(`{3,}|~{3,})\\s*(.*?)\\s*$")
	attr  = regexp.MustCompile(`#([\w:.-]+)|\.([\w-]+)|([\w-]+)=("(?:[^"\\]|\\.)*"|[^\s}]+)`)
)

func parseInfo(info string) (Block, bool) {
	word, rest, _ := strings.Cut(info, " ")
	if w, r, ok := strings.Cut(info, "{"); ok {
		word, rest = strings.TrimSpace(w), "{"+r
	}
	b := Block{Attrs: map[string]string{}}
	class := word
	if strings.HasPrefix(rest, "{") {
		for _, m := range attr.FindAllStringSubmatch(rest, -1) {
			switch {
			case m[1] != "":
				b.ID = m[1]
			case m[2] != "" && class == "":
				class = m[2]
			case m[3] != "":
				v := m[4]
				if strings.HasPrefix(v, `"`) {
					v = strings.NewReplacer(`\"`, `"`, `\\`, `\`).Replace(v[1 : len(v)-1])
				}
				b.Attrs[m[3]] = v
			}
		}
	}
	return b, class == "mermarch"
}

// Replace calls f for each mermarch block and puts the result in its place.
// Every other line, including other code blocks, is returned untouched.
func Replace(src string, f func(Block) (string, error)) (string, error) {
	lines := strings.SplitAfter(src, "\n")
	var out strings.Builder
	for i := 0; i < len(lines); i++ {
		m := fence.FindStringSubmatch(strings.TrimRight(lines[i], "\r\n"))
		if m == nil || (m[2][0] == '`' && strings.Contains(m[3], "`")) {
			out.WriteString(lines[i])
			continue
		}
		b, ours := parseInfo(m[3])
		start, closed := i, false
		var body strings.Builder
		for i++; i < len(lines); i++ {
			t := strings.TrimRight(lines[i], " \t\r\n")
			ind := len(t) - len(strings.TrimLeft(t, " "))
			t = strings.TrimLeft(t, " ")
			if ind <= 3 && len(t) >= len(m[2]) && strings.Trim(t, m[2][:1]) == "" {
				closed = true
				break
			}
			body.WriteString(strings.TrimPrefix(lines[i], m[1]))
		}
		end := min(i, len(lines)-1)
		if !ours {
			out.WriteString(strings.Join(lines[start:end+1], ""))
			continue
		}
		if !closed {
			return "", fmt.Errorf("line %d: this mermarch block is never closed", start+1)
		}
		b.Line, b.Source = start+2, body.String()
		r, err := f(b)
		if err != nil {
			return "", err
		}
		out.WriteString(strings.TrimRight(r, "\n"))
		if strings.HasSuffix(lines[end], "\n") {
			out.WriteString("\n")
		}
	}
	return out.String(), nil
}
