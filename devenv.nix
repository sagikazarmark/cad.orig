{ pkgs, ... }:
let
  toolchain = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain;
in
{
  scripts.studio-css.exec = "python3 scripts/css.py";
  packages = with pkgs; [
    wasm-bindgen-cli_0_2_130
    pkg-config
    cmake
    curl
    coreutils
    just
    gnutar
    xz
    python313
  ];

  languages = {
    rust = {
      enable = true;
      channel = "stable";
      version = toolchain.channel;
      inherit (toolchain) targets;
      components = [ "rustc" "cargo" ] ++ toolchain.components;
    };
    javascript = {
      enable = true;
      package = pkgs.nodejs_24;
      npm.enable = true;
    };
  };
}
