{
  inputs,
  lib,
  pkgs,
  ...
}:

let
  inherit (pkgs.stdenv) hostPlatform;
  webTools = import inputs.web-tools { inherit (hostPlatform) system; };
  vulkanLib = lib.makeLibraryPath [ pkgs.vulkan-loader ];
in
{
  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };
  # `just browser` installs Playwright and pngjs from package-lock.json.
  languages.javascript = {
    enable = true;
    package = pkgs.nodejs_24;
    npm.enable = true;
  };

  packages =
    with pkgs;
    [
      just
      git
      coreutils
      gnugrep
      python313
      actionlint

      # Web bundle and bindings. Keep the CLIs in sync with both Cargo locks.
      dioxus-cli
      wasm-bindgen-cli_0_2_130
      binaryen
      webTools.wrangler
    ]
    ++ lib.optionals hostPlatform.isLinux [
      webTools.chromium
      vulkan-loader
    ];

  # Playwright uses the packaged browser; the host supplies the Vulkan driver.
  enterShell = lib.optionalString hostPlatform.isLinux ''
    export CHROME="''${CHROME:-${webTools.chromium}/bin/chromium}"
    export LD_LIBRARY_PATH="${vulkanLib}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  '';
}
