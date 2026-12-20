{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

{
  languages = {
    rust = {
      enable = true;
    };
    javascript = {
      enable = true;
      npm.enable = true;
    };
  };
}
