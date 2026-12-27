{
  description = "President • Bevy desktop and WebAssembly development";
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };
  outputs = { nixpkgs, rust-overlay, ... }: {
    devShells = nixpkgs.lib.genAttrs [ "aarch64-darwin" "x86_64-darwin" "x86_64-linux" "aarch64-linux" ] (system:
      let
        pkgs = import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; };
        rust = pkgs.rust-bin.stable.latest.default.override { targets = [ "wasm32-unknown-unknown" ]; };
        linux = with pkgs; [ alsa-lib libx11 libxcursor libxrandr libxi libxkbcommon libxext wayland vulkan-loader libGL ];
      in {
        voice = let
          release = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0";
        in pkgs.mkShell {
          packages = [ pkgs.uv ];
          UV_PYTHON = "${pkgs.python312}/bin/python3.12";
          KOKORO_MODEL = pkgs.fetchurl {
            url = "${release}/kokoro-v1.0.onnx";
            hash = "sha256-fV347PfUsYeAFaMmhgU/0O6+K8N3I0YIdkzA7zY2psU=";
          };
          KOKORO_VOICES = pkgs.fetchurl {
            url = "${release}/voices-v1.0.bin";
            hash = "sha256-vKYQuDCOjZnzLm/kGX5+wBZ5Jk7+0MrJFA/pwp8fv30=";
          };
        };
        default = pkgs.mkShell {
          # Cargo can find rustup proxies in ~/.cargo/bin before PATH for subcommands.
          RUSTUP_TOOLCHAIN = "${rust}";
          CC_wasm32_unknown_unknown = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
          AR_wasm32_unknown_unknown = "${pkgs.llvmPackages.llvm}/bin/llvm-ar";
          packages = with pkgs; [ rust pkg-config wasm-bindgen-cli python3 ] ++ lib.optionals stdenv.hostPlatform.isLinux linux;
          LD_LIBRARY_PATH = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux (pkgs.lib.makeLibraryPath linux);
        };
      });
  };
}
