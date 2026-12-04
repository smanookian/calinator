{
  description = "Calinator, a terminal calendar with two-way sync";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      inherit (nixpkgs) lib;
      forLinuxSystems = lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
      ];
      manifest = (lib.importTOML ./Cargo.toml).package;
      packages = forLinuxSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          calinator = pkgs.rustPlatform.buildRustPackage {
            pname = manifest.name;
            inherit (manifest) version;

            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./LICENSE
                ./README.md
                ./crates
                ./docs/logo/calinator.svg
                ./examples
                ./packaging/calinator.desktop
                ./src
                ./tests
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "calinator"
            ];
            cargoTestFlags = [ "--workspace" ];

            # Cargo.toml enables rusqlite's bundled SQLite.
            dontCargoUseSystemLibs = true;
            nativeBuildInputs = [ pkgs.makeWrapper ];

            postInstall = ''
              install -Dm644 packaging/calinator.desktop "$out/share/applications/calinator.desktop"
              install -Dm644 docs/logo/calinator.svg "$out/share/icons/hicolor/scalable/apps/calinator.svg"
              install -Dm644 LICENSE "$out/share/licenses/calinator/LICENSE"
              install -Dm644 README.md "$out/share/doc/calinator/README.md"
              wrapProgram "$out/bin/calinator" --prefix PATH : ${lib.makeBinPath [ pkgs.xdg-utils ]}
            '';

            meta = {
              inherit (manifest) description;
              homepage = "https://github.com/smanookian/calinator";
              license = lib.licenses.mit;
              mainProgram = "calinator";
              platforms = lib.platforms.linux;
            };
          };
        in
        {
          inherit calinator;
          default = calinator;
        }
      );
    in
    {
      inherit packages;
      checks = forLinuxSystems (system: {
        inherit (packages.${system}) calinator;
      });
      devShells = forLinuxSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              clippy
              rustc
              rustfmt
              xdg-utils
            ];
          };
        }
      );
    };
}
