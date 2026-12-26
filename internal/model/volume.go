package model

import (
	"fmt"
	"math"
	"regexp"
	"strconv"
	"strings"
)

var amount = regexp.MustCompile(`^([\d,]*\.?\d+)\s*(.*)$`)
var byteUnit = regexp.MustCompile(`^([kKMGTP]?)B\b(.*)$`)
var bigUnit = regexp.MustCompile(`^([kKMB])\b\s*(.*)$`)

// volume reads an amount such as "40 GB/day" or "2.5M rows". Bytes are brought
// to one unit, so MB and TB compare.
func volume(s string) (float64, string, error) {
	m := amount.FindStringSubmatch(strings.TrimSpace(s))
	if m == nil {
		return 0, "", fmt.Errorf("`volume` needs an amount, such as \"40 GB/day\", not `%s`", s)
	}
	v, err := strconv.ParseFloat(strings.ReplaceAll(m[1], ",", ""), 64)
	if err != nil || v <= 0 {
		return 0, "", fmt.Errorf("`volume` needs an amount above zero, not `%s`", s)
	}
	unit := strings.TrimSpace(m[2])
	power := map[string]float64{"": 0, "k": 1, "K": 1, "M": 2, "G": 3, "T": 4, "P": 5}
	if b := byteUnit.FindStringSubmatch(unit); b != nil {
		return v * math.Pow(1000, power[b[1]]), "B" + strings.ReplaceAll(b[2], " ", ""), nil
	}
	if b := bigUnit.FindStringSubmatch(unit); b != nil {
		return v * map[string]float64{"k": 1e3, "K": 1e3, "M": 1e6, "B": 1e9}[b[1]], b[2], nil
	}
	return v, unit, nil
}

// Amount writes a volume the way people say it.
func Amount(v float64, unit string) string {
	steps := []string{"", "k", "M", "B"}
	bytes := unit == "B" || strings.HasPrefix(unit, "B/")
	if bytes {
		steps = []string{"", "k", "M", "G", "T", "P"}
	}
	i := 0
	for v >= 999.5 && i < len(steps)-1 {
		v, i = v/1000, i+1
	}
	s := strconv.FormatFloat(v, 'g', 3, 64)
	if bytes {
		return s + " " + steps[i] + unit
	}
	return strings.TrimSpace(s + steps[i] + " " + unit)
}

// checkVolumes makes sure one drawing compares like with like.
func (d *Diagram) checkVolumes() error {
	var first *Edge
	for _, e := range d.Edges {
		if e.Volume == 0 {
			continue
		}
		if first == nil {
			first = e
		} else if first.Unit != e.Unit {
			return fmt.Errorf("%s: this volume is in `%s`, but the one at %s is in `%s`, so their widths can't be compared", e.Pos, e.Unit, first.Pos, first.Unit)
		}
	}
	return nil
}
