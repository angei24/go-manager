package build

import (
	"fmt"
	"os"
	"path/filepath"

	"github.com/angei24/go-manager/internal/runtime"
)

// Run executes go build with project-resolved Go version.
func Run(args []string, verbose bool) error {
	dir, err := os.Getwd()
	if err != nil {
		return err
	}
	if _, err := os.Stat(filepath.Join(dir, "go.mod")); err != nil {
		return fmt.Errorf("no go.mod in %s; run: gm init", dir)
	}
	ver, err := runtime.ResolveVersion(dir)
	if err != nil {
		return err
	}
	goArgs := append([]string{"build"}, args...)
	if verbose {
		fmt.Printf("go %v\n", goArgs)
	}
	if err := runtime.ExecGo(dir, ver, nil, goArgs...); err != nil {
		return fmt.Errorf("go build: %w", err)
	}
	return nil
}
