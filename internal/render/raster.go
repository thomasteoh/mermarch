package render

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// Convert turns SVG into PDF or PNG with rsvg-convert, using only the bundled
// fonts plus whatever the system has as fallback. Scale shrinks the recorded
// size so the figure fits a page. PNGs keep all their pixels.
func Convert(svg, format string, scale float64, t Theme) ([]byte, error) {
	if _, err := exec.LookPath("rsvg-convert"); err != nil {
		return nil, fmt.Errorf("%s output needs rsvg-convert, from the librsvg2-tools or librsvg2-bin package", format)
	}
	tmp, err := os.MkdirTemp("", "mermarch-")
	if err != nil {
		return nil, err
	}
	defer os.RemoveAll(tmp)
	// The web builds of Source Sans name themselves "ExtraLight", so each file
	// is given the family and weight it really is.
	var rules strings.Builder
	for i, f := range fontFiles(t, svg) {
		file := filepath.Join(tmp, fmt.Sprintf("%d.ttf", i))
		if err := os.WriteFile(file, f.data, 0o600); err != nil {
			return nil, err
		}
		fmt.Fprintf(&rules, `<match target="scan"><test name="file" compare="eq"><string>%s</string></test>`+
			`<edit name="family" mode="assign"><string>%s</string></edit><edit name="weight" mode="assign"><const>%s</const></edit>`+
			`<edit name="slant" mode="assign"><const>%s</const></edit></match>`,
			file, f.name, map[int]string{400: "regular", 600: "semibold"}[f.weight], map[string]string{"normal": "roman", "italic": "italic"}[f.style])
	}
	conf := `<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig>` +
		`<include ignore_missing="yes">/etc/fonts/fonts.conf</include><dir>` + tmp + `</dir><cachedir>` + filepath.Join(tmp, "cache") + `</cachedir>` +
		rules.String() + `</fontconfig>`
	path := filepath.Join(tmp, "fonts.conf")
	if err := os.WriteFile(path, []byte(conf), 0o600); err != nil {
		return nil, err
	}
	args := []string{"--format", format}
	if format == "png" {
		args = append(args, "--zoom", "3")
	} else {
		args = append(args, "--zoom", fmt.Sprintf("%.4f", scale))
	}
	cmd := exec.Command("rsvg-convert", args...)
	cmd.Env = append(os.Environ(), "FONTCONFIG_FILE="+path, "SOURCE_DATE_EPOCH=0")
	cmd.Stdin = strings.NewReader(svg)
	var out, errs bytes.Buffer
	cmd.Stdout, cmd.Stderr = &out, &errs
	if err := cmd.Run(); err != nil {
		return nil, fmt.Errorf("rsvg-convert: %s", strings.TrimSpace(errs.String()))
	}
	if format == "png" {
		return density(out.Bytes(), 288/scale), nil
	}
	return out.Bytes(), nil
}

// density records the resolution in a PNG, so Word shows it at the right size.
func density(png []byte, dpi float64) []byte {
	const after = 33 // signature and IHDR
	if len(png) < after {
		return png
	}
	ppm := uint32(dpi/0.0254 + 0.5)
	c := []byte("pHYs")
	c = binary.BigEndian.AppendUint32(c, ppm)
	c = binary.BigEndian.AppendUint32(c, ppm)
	c = append(c, 1)
	chunk := binary.BigEndian.AppendUint32(nil, 9)
	chunk = append(chunk, c...)
	chunk = binary.BigEndian.AppendUint32(chunk, crc32.ChecksumIEEE(c))
	return append(append(append([]byte{}, png[:after]...), chunk...), png[after:]...)
}
