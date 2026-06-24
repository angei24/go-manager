package self

import (
	"archive/tar"
	"archive/zip"
	"compress/gzip"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"strings"
)

func extractBinary(archivePath, assetName string) (string, error) {
	if strings.HasSuffix(strings.ToLower(assetName), ".zip") {
		return extractFromZip(archivePath)
	}
	return extractFromTarGz(archivePath)
}

func extractFromTarGz(archivePath string) (string, error) {
	f, err := os.Open(archivePath)
	if err != nil {
		return "", err
	}
	defer func() { _ = f.Close() }()
	gz, err := gzip.NewReader(f)
	if err != nil {
		return "", err
	}
	defer func() { _ = gz.Close() }()
	tr := tar.NewReader(gz)
	want := "gm"
	if runtime.GOOS == "windows" {
		want = "gm.exe"
	}
	for {
		hdr, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return "", err
		}
		base := filepath.Base(hdr.Name)
		if base != want {
			continue
		}
		out, err := os.CreateTemp("", "gm-bin-*")
		if err != nil {
			return "", err
		}
		path := out.Name()
		if _, err := io.Copy(out, tr); err != nil {
			_ = out.Close()
			_ = os.Remove(path)
			return "", err
		}
		if err := out.Close(); err != nil {
			_ = os.Remove(path)
			return "", err
		}
		_ = os.Chmod(path, 0o755)
		return path, nil
	}
	return "", fmt.Errorf("binary %q not found in archive", want)
}

func extractFromZip(archivePath string) (string, error) {
	r, err := zip.OpenReader(archivePath)
	if err != nil {
		return "", err
	}
	defer func() { _ = r.Close() }()
	want := "gm.exe"
	if runtime.GOOS != "windows" {
		want = "gm"
	}
	for _, f := range r.File {
		if filepath.Base(f.Name) != want {
			continue
		}
		rc, err := f.Open()
		if err != nil {
			return "", err
		}
		out, err := os.CreateTemp("", "gm-bin-*")
		if err != nil {
			_ = rc.Close()
			return "", err
		}
		path := out.Name()
		if _, err := io.Copy(out, rc); err != nil {
			_ = rc.Close()
			_ = out.Close()
			_ = os.Remove(path)
			return "", err
		}
		_ = rc.Close()
		if err := out.Close(); err != nil {
			_ = os.Remove(path)
			return "", err
		}
		return path, nil
	}
	return "", fmt.Errorf("binary %q not found in zip", want)
}
