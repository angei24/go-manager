package self

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"time"

	appversion "github.com/angei24/go-manager/internal/version"
	"github.com/hashicorp/go-version"
)

// VersionInfo prints gm version and binary path.
func VersionInfo(current string) error {
	exe, err := currentExecutable()
	if err != nil {
		return err
	}
	fmt.Printf("gm %s\n", current)
	fmt.Printf("binary: %s\n", exe)
	return nil
}

// Update checks GitHub releases and installs a newer gm if available.
func Update(current string, verbose bool) error {
	repo := appversion.Repo
	latestTag, err := fetchLatestTag(repo)
	if err != nil {
		return fmt.Errorf("check update: %w", err)
	}
	latestVer := strings.TrimPrefix(latestTag, "v")
	cur, err := version.NewVersion(current)
	if err != nil {
		return fmt.Errorf("invalid current version %q: %w", current, err)
	}
	latest, err := version.NewVersion(latestVer)
	if err != nil {
		return fmt.Errorf("invalid latest version %q: %w", latestVer, err)
	}
	if !latest.GreaterThan(cur) {
		fmt.Printf("gm is up to date (%s)\n", current)
		return nil
	}
	fmt.Printf("Update available: %s -> %s\n", current, latestVer)

	assetURL, assetName, err := releaseAssetURL(repo, latestTag)
	if err != nil {
		return err
	}
	if verbose {
		fmt.Printf("Downloading %s\n", assetURL)
	}

	tmpArchive, err := downloadFile(assetURL)
	if err != nil {
		return err
	}
	defer func() { _ = os.Remove(tmpArchive) }()

	bin, err := extractBinary(tmpArchive, assetName)
	if err != nil {
		return err
	}
	defer func() { _ = os.Remove(bin) }()

	exe, err := currentExecutable()
	if err != nil {
		return err
	}
	if err := replaceExecutable(exe, bin); err != nil {
		return err
	}
	fmt.Printf("Updated gm to %s\n", latestVer)
	return nil
}

func currentExecutable() (string, error) {
	exe, err := os.Executable()
	if err != nil {
		return "", err
	}
	return filepath.EvalSymlinks(exe)
}

func fetchLatestTag(repo string) (string, error) {
	client := &http.Client{Timeout: 30 * time.Second}
	url := fmt.Sprintf("https://api.github.com/repos/%s/releases/latest", repo)
	req, err := http.NewRequest(http.MethodGet, url, nil)
	if err != nil {
		return "", err
	}
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "gm-self-update")

	resp, err := client.Do(req)
	if err != nil {
		return "", err
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return "", fmt.Errorf("GitHub API HTTP %d", resp.StatusCode)
	}
	var body struct {
		TagName string `json:"tag_name"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		return "", err
	}
	if body.TagName == "" {
		return "", fmt.Errorf("empty tag_name in release")
	}
	return body.TagName, nil
}

func releaseAssetURL(repo, tag string) (url, name string, err error) {
	goos := runtime.GOOS
	goarch := runtime.GOARCH
	name = fmt.Sprintf("gm_%s_%s_%s.tar.gz", tag, goos, goarch)
	if goos == "windows" {
		name = fmt.Sprintf("gm_%s_%s_%s.zip", tag, goos, goarch)
	}
	url = fmt.Sprintf("https://github.com/%s/releases/download/%s/%s", repo, tag, name)
	return url, name, nil
}

func downloadFile(url string) (string, error) {
	client := &http.Client{Timeout: 10 * time.Minute}
	resp, err := client.Get(url)
	if err != nil {
		return "", err
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return "", fmt.Errorf("download: HTTP %d", resp.StatusCode)
	}
	f, err := os.CreateTemp("", "gm-update-*")
	if err != nil {
		return "", err
	}
	path := f.Name()
	if _, err := io.Copy(f, resp.Body); err != nil {
		_ = f.Close()
		_ = os.Remove(path)
		return "", err
	}
	if err := f.Close(); err != nil {
		_ = os.Remove(path)
		return "", err
	}
	return path, nil
}

func replaceExecutable(dest, src string) error {
	if runtime.GOOS == "windows" {
		return replaceExecutableWindows(dest, src)
	}
	info, err := os.Stat(src)
	if err != nil {
		return err
	}
	_ = os.Chmod(src, info.Mode()|0o111)
	if err := os.Rename(src, dest); err != nil {
		if err2 := copyFile(src, dest); err2 != nil {
			return fmt.Errorf("replace binary: %w", err)
		}
	}
	return os.Chmod(dest, 0o755)
}

func replaceExecutableWindows(dest, src string) error {
	backup := dest + ".old"
	_ = os.Remove(backup)
	if err := os.Rename(dest, backup); err != nil {
		return fmt.Errorf("cannot replace running gm on Windows; download manually from GitHub releases: %w", err)
	}
	if err := os.Rename(src, dest); err != nil {
		_ = os.Rename(backup, dest)
		return err
	}
	_ = os.Remove(backup)
	return nil
}

func copyFile(src, dst string) error {
	in, err := os.Open(src)
	if err != nil {
		return err
	}
	defer func() { _ = in.Close() }()
	out, err := os.OpenFile(dst, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o755)
	if err != nil {
		return err
	}
	defer func() { _ = out.Close() }()
	_, err = io.Copy(out, in)
	return err
}

// CheckUpdate returns whether a newer release exists.
func CheckUpdate(current string) (latest string, newer bool, err error) {
	tag, err := fetchLatestTag(appversion.Repo)
	if err != nil {
		return "", false, err
	}
	latest = strings.TrimPrefix(tag, "v")
	cur, err := version.NewVersion(current)
	if err != nil {
		return "", false, err
	}
	lt, err := version.NewVersion(latest)
	if err != nil {
		return "", false, err
	}
	return latest, lt.GreaterThan(cur), nil
}

// ExecutablePath returns resolved path to current gm binary.
func ExecutablePath() (string, error) {
	return currentExecutable()
}

// LookPath returns gm in PATH (for tests/diagnostics).
func LookPath() (string, error) {
	return exec.LookPath("gm")
}
