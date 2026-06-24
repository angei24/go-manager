package cli

import (
	"github.com/angei24/go-manager/internal/self"
	"github.com/angei24/go-manager/internal/version"
	"github.com/spf13/cobra"
)

var selfCmd = &cobra.Command{
	Use:   "self",
	Short: "Manage the gm CLI itself",
}

var selfVersionCmd = &cobra.Command{
	Use:   "version",
	Short: "Show gm version and binary path",
	RunE: func(cmd *cobra.Command, args []string) error {
		return exitErr(self.VersionInfo(version.Version))
	},
}

var selfUpdateCmd = &cobra.Command{
	Use:   "update",
	Short: "Check for updates and install the latest gm release",
	RunE: func(cmd *cobra.Command, args []string) error {
		return exitErr(self.Update(version.Version, verbose))
	},
}

func init() {
	selfCmd.AddCommand(selfVersionCmd, selfUpdateCmd)
	rootCmd.AddCommand(selfCmd)
}
