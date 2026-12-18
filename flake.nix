{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = {
    self,
    nixpkgs,
  }: let
    system = "x86_64-linux";
    pkgs = nixpkgs.legacyPackages.${system};
  in {
    devShells.${system}.default = with pkgs;
      mkShell {
        buildInputs = [
          pkg-config
          alsa-lib
          libudev-zero
        ];
        LD_LIBRARY_PATH = lib.makeLibraryPath [
          vulkan-loader
          libxi
          libxkbcommon
          wayland
        ];
      };
  };
}
