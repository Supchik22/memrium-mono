# What the build.sh of an extension runs in (it adds the linker for WebAssembly and wasm-tools itself).
{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [ cargo rustc pkg-config ];
}
