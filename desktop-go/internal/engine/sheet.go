package engine

import (
	"bytes"
	"encoding/csv"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"github.com/xuri/excelize/v2"
)

func ConvertSheet(input, target string) ([]string, error) {
	ext := ExtOf(input)
	t := strings.ToLower(target)
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))

	// Fast path CSV <-> TSV
	if (ext == "csv" && t == "tsv") || (ext == "tsv" && t == "csv") {
		raw, err := os.ReadFile(input)
		if err != nil {
			return nil, fmt.Errorf("read table: %w", err)
		}
		from := ','
		to := '\t'
		if ext == "tsv" {
			from, to = '\t', ','
		}
		r := csv.NewReader(bytes.NewReader(bytes.TrimPrefix(raw, []byte{0xEF, 0xBB, 0xBF})))
		r.Comma = from
		r.FieldsPerRecord = -1
		rows, err := r.ReadAll()
		if err != nil {
			return nil, fmt.Errorf("parse %s: %w", ext, err)
		}
		var buf bytes.Buffer
		w := csv.NewWriter(&buf)
		w.Comma = to
		if err := w.WriteAll(rows); err != nil {
			return nil, fmt.Errorf("write %s: %w", t, err)
		}
		out, err := WriteAtomicNoOverwrite(input, stem, "", t, buf.Bytes())
		if err != nil {
			return nil, err
		}
		return []string{out}, nil
	}

	// CSV/TSV -> XLSX
	if (ext == "csv" || ext == "tsv") && t == "xlsx" {
		raw, err := os.ReadFile(input)
		if err != nil {
			return nil, fmt.Errorf("read %s: %w", ext, err)
		}
		r := csv.NewReader(bytes.NewReader(bytes.TrimPrefix(raw, []byte{0xEF, 0xBB, 0xBF})))
		if ext == "tsv" {
			r.Comma = '\t'
		}
		r.FieldsPerRecord = -1
		rows, err := r.ReadAll()
		if err != nil {
			return nil, fmt.Errorf("parse %s: %w", ext, err)
		}
		if len(rows) == 0 {
			return nil, errors.New("the spreadsheet is empty")
		}
		f := excelize.NewFile()
		defer func() { _ = f.Close() }()
		for ri, row := range rows {
			for ci, val := range row {
				cell, err := excelize.CoordinatesToCellName(ci+1, ri+1)
				if err != nil {
					continue
				}
				_ = f.SetCellValue("Sheet1", cell, val)
			}
		}
		buf, err := f.WriteToBuffer()
		if err != nil {
			return nil, fmt.Errorf("encode xlsx: %w", err)
		}
		out, err := WriteAtomicNoOverwrite(input, stem, "", "xlsx", buf.Bytes())
		if err != nil {
			return nil, err
		}
		return []string{out}, nil
	}

	// XLSX/XLSM -> CSV/TSV (one file per sheet)
	if (ext == "xlsx" || ext == "xlsm") && (t == "csv" || t == "tsv") {
		f, err := excelize.OpenFile(input)
		if err != nil {
			return nil, fmt.Errorf("open workbook: %w", err)
		}
		defer func() { _ = f.Close() }()
		names := f.GetSheetList()
		if len(names) == 0 {
			return nil, errors.New("the workbook has no sheets")
		}
		delim := ','
		if t == "tsv" {
			delim = '\t'
		}
		var outs []string
		many := len(names) > 1
		for _, sh := range names {
			rows, err := f.GetRows(sh)
			if err != nil {
				return nil, fmt.Errorf("read sheet %q: %w", sh, err)
			}
			var buf bytes.Buffer
			buf.Write([]byte{0xEF, 0xBB, 0xBF})
			w := csv.NewWriter(&buf)
			w.Comma = delim
			if err := w.WriteAll(rows); err != nil {
				return nil, err
			}
			suffix := ""
			if many {
				suffix = " - " + sanitizeName(sh)
			}
			out, err := WriteAtomicNoOverwrite(input, stem, suffix, t, buf.Bytes())
			if err != nil {
				return nil, err
			}
			outs = append(outs, out)
		}
		return outs, nil
	}
	return nil, fmt.Errorf("unsupported spreadsheet conversion: .%s -> %s", ext, target)
}

func sanitizeName(s string) string {
	repl := strings.NewReplacer("<", "_", ">", "_", ":", "_", "\"", "_", "/", "_", "\\", "_", "|", "_", "?", "_", "*", "_")
	out := strings.TrimRight(strings.TrimSpace(repl.Replace(s)), ".")
	if out == "" {
		return "Sheet"
	}
	return out
}
