{
  description = "Minimalistyczny TUI game launcher (Steam, Lutris, Heroic)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in
    {
      packages.${system} = {
        game-tui = pkgs.rustPlatform.buildRustPackage {
          pname = "game-tui";
          version = "0.1.0";
          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = with pkgs; [
            pkg-config
            makeWrapper
          ];

          buildInputs = with pkgs; [
            sqlite
          ];

          postInstall = ''
            wrapProgram $out/bin/game-tui \
              --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.xdg-utils ]}
          '';

          meta = {
            description = "Minimalist TUI game launcher for Linux";
            mainProgram = "game-tui";
          };
        };

        default = self.packages.${system}.game-tui;
      };

      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rust-analyzer
          clippy
          rustfmt
          pkg-config
          sqlite
        ];
      };
    };
}
