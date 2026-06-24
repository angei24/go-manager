package self

import (
	"testing"

	"github.com/hashicorp/go-version"
)

func TestVersionCompare(t *testing.T) {
	cur, _ := version.NewVersion("0.1.0")
	latest, _ := version.NewVersion("0.1.1")
	if !latest.GreaterThan(cur) {
		t.Error("expected 0.1.1 > 0.1.0")
	}
	cur2, _ := version.NewVersion("0.1.0")
	latest2, _ := version.NewVersion("0.1.0")
	if latest2.GreaterThan(cur2) {
		t.Error("same version should not be greater")
	}
}
