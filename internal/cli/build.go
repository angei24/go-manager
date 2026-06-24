package cli

import (
	"github.com/angei24/go-manager/internal/build"
	"github.com/spf13/cobra"
)

var buildCmd = &cobra.Command{
	Use:                "build [flags] [packages]",
	Short:              "Build packages (wraps go build)",
	DisableFlagParsing: true,
	RunE: func(cmd *cobra.Command, args []string) error {
		return exitErr(build.Run(args, verbose))
	},
}

func init() {
	rootCmd.AddCommand(buildCmd)
}
