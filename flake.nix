{
  description = "Harmony RAW — GPU-first native RAW photo editor";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = {
    self,
    nixpkgs,
    rust-overlay,
    flake-utils,
    ...
  }:
    flake-utils.lib.eachDefaultSystem (
      system: let
        overlays = [(import rust-overlay)];
        pkgs = import nixpkgs {inherit system overlays;};

        # Pin to stable Rust with the components we need
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = ["rust-src" "rust-analyzer" "clippy" "rustfmt"];
        };

        # Native build inputs required by wgpu / winit / Vulkan on Linux
        nativeBuildInputs = with pkgs; [
          rustToolchain
          pkg-config
          clang
          mold # faster linker (optional, speeds up dev builds)
        ];

        buildInputs = with pkgs; [
          # Wayland support (winit feature)
          wayland
          wayland-protocols
          libxkbcommon

          # X11 fallback (winit also supports X11)
          xorg.libX11
          xorg.libXcursor
          xorg.libXi
          xorg.libXrandr

          # Vulkan (wgpu backend on Linux)
          vulkan-loader
          vulkan-tools
          vulkan-validation-layers

          # Used by LibRaw bindings (raw_engine crate, future)
          libraw

          # OpenGL fallback (wgpu GL backend)
          mesa
          libGL

          gtk3
          glib

          xdg-desktop-portal
          xdg-desktop-portal-gtk
        ];

        # Runtime library path so dynamic linkers find Vulkan / Wayland / GL
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath buildInputs;
      in {
        devShells.default = pkgs.mkShell {
          inherit nativeBuildInputs buildInputs;

          # Clang is needed for bindgen (LibRaw C bindings in raw_engine)
          LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";

          # Vulkan ICD so wgpu can enumerate adapters
          VK_LAYER_PATH = "${pkgs.vulkan-validation-layers}/share/vulkan/explicit_layer.d";

          # Point wgpu to the Vulkan loader
          inherit LD_LIBRARY_PATH;

          # Useful env vars for development
          RUST_LOG = "harmony=debug,wgpu=warn,naga=warn";
          RUST_BACKTRACE = "1";

          shellHook = ''
            export GTK_USE_PORTAL=1
            export XDG_CURRENT_DESKTOP=sway
            export XDG_SESSION_TYPE=wayland

            echo "🎞  Harmony RAW dev shell ready"
            echo "   Rust: $(rustc --version)"
            echo "   Run:  cargo run -p app"
          '';
        };

        # Build the app binary for `nix build`
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "harmony-raw";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          inherit nativeBuildInputs buildInputs;
          inherit LD_LIBRARY_PATH;
        };
      }
    );
}
